//! KNpc kind is +0xD4:i32. The historical raw_kind byte at +0x71 stays diagnostic.
use super::{i32_at, ptr_at, u32_at, RamReader};
use super::roots::Roots;
use atfarm_contracts::{DialogNpcSnapshot, MpsCoord};
use crate::memory_provider::decode_tcvn3_to_utf8 as text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcDomain { Combat, Dialog, Player, Other }

pub fn classify(runtime_kind: i32) -> NpcDomain {
    match runtime_kind { 0 => NpcDomain::Combat, atfarm_contracts::DIALOG_NPC_RUNTIME_KIND => NpcDomain::Dialog, 5 => NpcDomain::Player, _ => NpcDomain::Other }
}

pub fn parse_dialog(index: i32, header: &[u8], xy: &[u8], template_state: &[u8]) -> Option<DialogNpcSnapshot> {
    let raw_kind = *header.get(0x71)? as i8;
    let runtime_kind = i32_at(header,0xD4)?;
    if classify(runtime_kind) != NpcDomain::Dialog { return None; }
    let dw_id = u32_at(header, 4)?;
    if dw_id == 0 { return None; }
    let mps = MpsCoord { x: i32_at(xy, 0)?, y: i32_at(xy, 4)? };
    let map = mps.map_cell();
    let name = text(header.get(0x44..0x68)?);
    if name.is_empty() { return None; }
    Some(DialogNpcSnapshot { npc_index: index, dw_id, raw_kind, runtime_kind:Some(runtime_kind), name,
        template_key: u32_at(template_state, 0)?, state: u32_at(template_state, 0x154)?,
        subworld_idx: i32_at(header, 0x10)?, map_id: u32_at(header, 0x0C)?,
        pos_x: map.x_map, pos_y: map.y_map, mps })
}

pub async fn read_dialogs(reader: &RamReader<'_>, roots: &Roots, map: u32) -> Option<Vec<DialogNpcSnapshot>> {
    let table = reader.read(roots.npc_table, roots.npc_capacity * 4).await?;
    let slots: Vec<_> = table.chunks_exact(4).enumerate()
        .filter_map(|(index, bytes)| Some((index as i32, ptr_at(bytes, 0)?))).collect();
    let headers = reader.batch(&slots.iter().map(|&(_, ptr)| (ptr, 0xD8)).collect::<Vec<_>>()).await.ok()?;
    if headers.iter().any(Option::is_none) { return None; }
    let dialogs: Vec<_> = slots.iter().zip(&headers).filter_map(|(&(index, ptr), bytes)| {
        let header = bytes.as_ref()?;
        (classify(i32_at(header,0xD4)?) == NpcDomain::Dialog && u32_at(header, 0x0C)? == map
            && u32_at(header, 4)? != 0 && !text(header.get(0x44..0x68)?).is_empty())
            .then_some((index, ptr, header))
    }).collect();
    let requests: Vec<_> = dialogs.iter().flat_map(|(_, ptr, _)| [(*ptr + 0x323C, 8), (*ptr + 0x6E18, 0x158)]).collect();
    let details = reader.batch(&requests).await.ok()?;
    let mut guards = vec![(roots.npc_table, roots.npc_capacity * 4)];
    guards.extend(dialogs.iter().map(|(_, ptr, _)| (*ptr, 0xD8)));
    let after = reader.batch(&guards).await.ok()?;
    if after.first()?.as_ref() != Some(&table)
        || dialogs.iter().enumerate().any(|(i, (_, _, header))| after[i+1].as_ref() != Some(*header)) { return None; }
    dialogs.iter().enumerate().map(|(i, (index, _, header))| {
        parse_dialog(*index, header, details.get(i*2)?.as_ref()?, details.get(i*2+1)?.as_ref()?)
    }).collect()
}

pub async fn read_city_players(
    reader: &RamReader<'_>, roots: &Roots, map: u32, own_position: (i32, i32),
) -> Option<Vec<atfarm_contracts::NearbyPlayerSnapshot>> {
    let table = reader.read(roots.npc_table, roots.npc_capacity*4).await?;
    let slots: Vec<_> = table.chunks_exact(4).enumerate().filter_map(|(i, bytes)|
        Some((i as i32, ptr_at(bytes, 0)?))).collect();
    let headers = reader.batch(&slots.iter().map(|&(_, ptr)| (ptr, 0xD8)).collect::<Vec<_>>()).await.ok()?;
    if headers.iter().any(Option::is_none) { return None; }
    let candidates: Vec<_> = slots.iter().zip(&headers).filter_map(|(&(index, ptr), bytes)| {
        let header = bytes.as_ref()?;
        (index != roots.self_index && i32_at(header,0xD4)? == 5 && u32_at(header, 0x0C)? == map
            && u32_at(header, 4)? != 0).then_some((index, ptr, header))
    }).collect();
    // Position is needed to select the actual nearest 12; read full player state only for those.
    let positions = reader.batch(&candidates.iter().map(|(_, ptr, _)| (*ptr+0x323C, 8)).collect::<Vec<_>>()).await.ok()?;
    let mut ranked = Vec::new();
    for ((index, ptr, header), xy) in candidates.into_iter().zip(positions) {
        let xy = xy?;
        let dx = i64::from(i32_at(&xy, 0)? / 256) - i64::from(own_position.0);
        let dy = i64::from(i32_at(&xy, 4)? / 512) - i64::from(own_position.1);
        ranked.push((dx*dx+dy*dy, index, ptr, header, xy));
    }
    ranked.sort_by_key(|(distance, index, _, _, _)| (*distance, *index));
    ranked.truncate(12);
    let mut requests = vec![(roots.npc_table, roots.npc_capacity*4)];
    requests.extend(ranked.iter().flat_map(|(_, _, ptr, _, _)| [(*ptr, 0xD8), (*ptr+0x6F6C, 4)]));
    let after = reader.batch(&requests).await.ok()?;
    if after.first()?.as_ref() != Some(&table) { return None; }
    ranked.iter().enumerate().map(|(i, (_, index, _, header, xy))| {
        if after.get(1+i*2)?.as_ref() != Some(*header) { return None; }
        LiveMemoryStateProvider::player_from_pool_sample(*index, &header[4..], xy, after.get(2+i*2)?.as_ref()?, map)
    }).collect()
}

use crate::memory_provider::{LiveMemoryStateProvider, is_valid_userspace_addr, decode_tcvn3_to_utf8, CachedMonsterSlot};
use atfarm_contracts::{NearbyPlayerSnapshot, MonsterSnapshot};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use std::sync::atomic::Ordering;

impl LiveMemoryStateProvider {
    /// Scans active players (`m_Kind == 5`) from read-only `NpcPool` (`g_pCoreShell+0x273684->[0]`).
    pub(crate) async fn scan_nearby_players_from_npc_pool(
        &self,
        npc_tbl_va: u64,
    ) -> Vec<NearbyPlayerSnapshot> {
        let Ok(tbl_batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &[(npc_tbl_va, 256 * 4)])
            .await
        else {
            return Vec::new();
        };
        let Some(Some(tbl_bytes)) = tbl_batch.first() else {
            return Vec::new();
        };
        let mut active_slots: Vec<(i32, u64)> = Vec::new();
        for (idx, chunk) in tbl_bytes.chunks_exact(4).enumerate() {
            let ptr = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as u64;
            if is_valid_userspace_addr(ptr) {
                active_slots.push((idx as i32, ptr));
            }
        }
        if active_slots.is_empty() {
            return Vec::new();
        }
        // Pass 1: Read 0x76-byte headers for every active slot in 1 batched call
        let hdr_reqs: Vec<(u64, usize)> = active_slots.iter().map(|&(_, va)| (va, 0xD8)).collect();
        let Ok(hdr_batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &hdr_reqs)
            .await
        else {
            return Vec::new();
        };

        struct PlayerHeader {
            npc_index: i32,
            npc_va: u64,
            npc_id: u32,
            map_id: u32,
            level: u32,
            name: String,
        }
        let mut player_hdrs: Vec<PlayerHeader> = Vec::new();
        for (i, &(slot_idx, va)) in active_slots.iter().enumerate() {
            let Some(Some(hdr)) = hdr_batch.get(i) else {
                continue;
            };
            if hdr.len() < 0xD8 {
                continue;
            }
            if i32_at(hdr,0xD4) != Some(5) {
                continue; // m_Kind == 5 (other players only)
            }
            let npc_id = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
            let map_id = u32::from_le_bytes([hdr[12], hdr[13], hdr[14], hdr[15]]);
            let lv_raw = i16::from_le_bytes([hdr[0x72], hdr[0x73]]);
            let level = lv_raw.max(0) as u32;
            let name = decode_tcvn3_to_utf8(&hdr[0x44..0x68]);
            if npc_id == 0 || name.is_empty() {
                continue;
            }
            player_hdrs.push(PlayerHeader {
                npc_index: slot_idx,
                npc_va: va,
                npc_id,
                map_id,
                level,
                name,
            });
        }
        if player_hdrs.is_empty() {
            return Vec::new();
        }

        // Pass 2: Read (pos_x, pos_y) at +0x323C (8B) and m_dwState at +0x6F6C (4B) in 1 batch
        let mut detail_reqs: Vec<(u64, usize)> = Vec::with_capacity(player_hdrs.len() * 2);
        for ph in &player_hdrs {
            detail_reqs.push((ph.npc_va + 0x323C, 8));
            detail_reqs.push((ph.npc_va + 0x6F6C, 4));
        }
        let Ok(detail_batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &detail_reqs)
            .await
        else {
            return Vec::new();
        };

        let mut players = Vec::with_capacity(player_hdrs.len());
        for (i, ph) in player_hdrs.into_iter().enumerate() {
            let Some(Some(xy)) = detail_batch.get(i * 2) else {
                continue;
            };
            let Some(Some(st)) = detail_batch.get(i * 2 + 1) else {
                continue;
            };
            if xy.len() < 8 || st.len() < 4 {
                continue;
            }
            let raw_x = i32::from_le_bytes([xy[0], xy[1], xy[2], xy[3]]);
            let raw_y = i32::from_le_bytes([xy[4], xy[5], xy[6], xy[7]]);
            let state = u32::from_le_bytes([st[0], st[1], st[2], st[3]]);
            players.push(NearbyPlayerSnapshot {
                npc_id: ph.npc_id,
                npc_index: ph.npc_index,
                name: ph.name,
                map_id: ph.map_id,
                level: ph.level,
                pos_x: if raw_x > 4096 { raw_x / 256 } else { raw_x },
                pos_y: if raw_y > 4096 { raw_y / 512 } else { raw_y },
                in_team: (state & 0x2000) != 0,
                refuse_team: (state & 0x20) != 0,
                pk_mode: None, // Remote normal-PK offset is not verified for this binary.
            });
        }
        players
    }

    fn player_from_pool_sample(slot: i32, hdr: &[u8], xy: &[u8], state: &[u8], map: u32) -> Option<NearbyPlayerSnapshot> {
        if hdr.len() < 0xD4 || xy.len() < 8 || state.len() < 4 || i32_at(hdr,0xD0) != Some(5) { return None; }
        let npc_id = u32::from_le_bytes(hdr[0..4].try_into().ok()?);
        let map_id = u32::from_le_bytes(hdr[8..12].try_into().ok()?);
        let name = decode_tcvn3_to_utf8(&hdr[0x40..0x64]);
        if npc_id == 0 || name.is_empty() || map_id != map { return None; }
        let raw_x = i32::from_le_bytes(xy[0..4].try_into().ok()?);
        let raw_y = i32::from_le_bytes(xy[4..8].try_into().ok()?);
        let pos_x = if raw_x > 4096 { raw_x / 256 } else { raw_x };
        let pos_y = if raw_y > 4096 { raw_y / 512 } else { raw_y };
        if !(1..=1000).contains(&pos_x) || !(1..=1000).contains(&pos_y) { return None; }
        let flags = u32::from_le_bytes(state[0..4].try_into().ok()?);
        Some(NearbyPlayerSnapshot { npc_id, npc_index: slot, name, map_id,
            level: i16::from_le_bytes([hdr[0x6E], hdr[0x6F]]).max(0) as u32,
            pos_x, pos_y, in_team: flags & 0x2000 != 0, refuse_team: flags & 0x20 != 0,
            pk_mode: None })
    }

    /// Fast incremental `NpcPool` monster scanner (`SPEC_12`):
    /// - Refreshes the `NpcPool` pointer table & dynamic `high_water_slot` every 5 seconds (chunked <= 4096B).
    /// - On every tick, updates live HP/XY/`m_dwID` ONLY for tracked `known_monsters` in 1 coalesced batch
    ///   while probing a bounded rotating discovery slice (`32` slots steady-state, `64` when empty) so
    ///   there are ZERO 500ms+ full-pool latency spikes (`median <= 130ms`, `p95 <= 220ms`).
    pub(crate) async fn scan_nearby_monsters_from_npc_pool(
        &self,
        npc_tbl_va: u64,
        npc_pool_cap: u32,
        fallback_map_id: u32,
        own_position: Option<(i32, i32)>,
    ) -> Vec<MonsterSnapshot> {
        self.npc_pool_read_ok.store(false, Ordering::Relaxed);
        if npc_pool_cap == 0 || npc_pool_cap > 4096 { return Vec::new(); }
        let cap = npc_pool_cap as usize;
        let need_table_refresh = {
            let cache = self.npc_pool_scan_cache.lock().unwrap();
            cache.last_map_id != fallback_map_id
                || cache.cached_tbl_va != npc_tbl_va
                || cache.cached_tbl_ptrs.is_empty()
                || cache
                    .last_table_refresh
                    .map(|ts| ts.elapsed() >= Duration::from_secs(5))
                    .unwrap_or(true)
        };

        if need_table_refresh {
            let total_bytes = cap * 4;
            let mut tbl_reqs: Vec<(u64, usize)> = Vec::new();
            let mut off = 0usize;
            while off < total_bytes {
                let chunk = (total_bytes - off).min(4096);
                tbl_reqs.push((npc_tbl_va + off as u64, chunk));
                off += chunk;
            }
            let Ok(tbl_batch) = self
                .mem_client
                .read_memory_batch(&self.adb_serial, self.pid, &tbl_reqs)
                .await
            else {
                return Vec::new();
            };
            let mut active_slots: Vec<(i32, u64)> = Vec::new();
            let mut base_slot = 0usize;
            for (chunk_idx, maybe_bytes) in tbl_batch.into_iter().enumerate() {
                let chunk_len = tbl_reqs[chunk_idx].1;
                if let Some(bytes) = maybe_bytes {
                    for local_i in 0..(bytes.len() / 4) {
                        let slot_idx = base_slot + local_i;
                        if slot_idx < 2 || slot_idx >= cap {
                            continue;
                        }
                        let b_off = local_i * 4;
                        let va = u32::from_le_bytes([
                            bytes[b_off],
                            bytes[b_off + 1],
                            bytes[b_off + 2],
                            bytes[b_off + 3],
                        ]) as u64;
                        if is_valid_userspace_addr(va) {
                            active_slots.push((slot_idx as i32, va));
                        }
                    }
                }
                base_slot += chunk_len / 4;
            }
            let mut cache = self.npc_pool_scan_cache.lock().unwrap();
            if cache.last_map_id != fallback_map_id || cache.cached_tbl_va != npc_tbl_va {
                cache.known_monsters.clear();
                cache.hot_monster_slots.clear();
                cache.scan_cursor = 0;
                cache.high_water_slot = 0;
            }
            cache.last_map_id = fallback_map_id;
            cache.cached_tbl_va = npc_tbl_va;
            cache.cached_tbl_ptrs = active_slots;
            cache.last_table_refresh = Some(Instant::now());
        }

        let pinned_npc_id = *self.pinned_combat_npc_id.lock().unwrap();
        let (known_list, probe_list): (Vec<CachedMonsterSlot>, Vec<(i32, u64)>) = {
            let mut cache = self.npc_pool_scan_cache.lock().unwrap();
            if cache.cached_tbl_ptrs.is_empty() {
                return Vec::new();
            }
            cache
                .hot_monster_slots
                .retain(|_, ts| ts.elapsed() < Duration::from_secs(45));
            let mut known_list: Vec<CachedMonsterSlot> = cache
                .known_monsters
                .values()
                .filter(|km| fallback_map_id == 0 || km.map_id == fallback_map_id)
                .cloned()
                .collect();
            known_list.sort_by_key(|mob| {
                let distance = own_position.map(|(x,y)| {
                    let dx = i64::from(mob.last_mps.x) - i64::from(x)*256;
                    let dy = i64::from(mob.last_mps.y) - i64::from(y)*512;
                    dx*dx + dy*dy
                }).unwrap_or(i64::MAX);
                (distance,mob.npc_id)
            });
            // SPEC_20: Always place the pinned combat target first in `known_list` so it is read every tick.
            if let Some(pin_id) = pinned_npc_id {
                if let Some(pos) = known_list.iter().position(|km| km.npc_id == pin_id) {
                    if pos > 0 {
                        known_list.swap(0, pos);
                    }
                    let slot = known_list[0].slot_idx;
                    cache.hot_monster_slots.insert(slot, Instant::now());
                }
            }
            let total = cache.cached_tbl_ptrs.len();
            // SPEC_15: Never clip slots on normal pools (<= 512 slots like Nga My 303 cap=256);
            // only apply high-water bound on huge pools (> 512).
            let window_len = if cache.high_water_slot > 0 && total > 512 {
                let target_slot = (cache.high_water_slot + 128) as i32;
                let idx_bound = cache
                    .cached_tbl_ptrs
                    .partition_point(|&(slot_idx, _)| slot_idx <= target_slot);
                idx_bound.clamp(256.min(total), total)
            } else {
                total
            };
            // SPEC_20 / SPEC_24: Khi đang khóa cứng 1 mục tiêu sống (`pinned_npc_id.is_some()`), giữ mục tiêu
            // ở index 0, giới hạn lát quét mới xuống 12 slot (hoặc 32 khi chưa khóa) và tối đa 16 quái known
            // khi đang khóa mục tiêu để giữ độ trễ đọc Core RAM ổn định <= 100 ms median.
            if pinned_npc_id.is_some() && known_list.len() > 16 {
                known_list.truncate(16);
            }
            let slice_size = if known_list.is_empty() {
                96.min(window_len)
            } else if pinned_npc_id.is_some() {
                12.min(window_len)
            } else {
                32.min(window_len)
            };
            let mut probes = Vec::with_capacity(slice_size + cache.hot_monster_slots.len());
            let mut queued_slots: std::collections::HashSet<i32> =
                std::collections::HashSet::with_capacity(slice_size + 32);
            // 1. Prioritize recently-active monster slots so respawns are spotted on tick 0
            for &(slot_idx, va) in &cache.cached_tbl_ptrs {
                if cache.hot_monster_slots.contains_key(&slot_idx)
                    && !cache.known_monsters.contains_key(&slot_idx)
                    && queued_slots.insert(slot_idx)
                {
                    probes.push((slot_idx, va));
                }
            }
            // 2. Sweep full sliding window so no slot in 2..cap is ever missed
            let mut cursor = cache.scan_cursor % window_len;
            for _ in 0..slice_size {
                let (slot_idx, va) = cache.cached_tbl_ptrs[cursor];
                cursor = (cursor + 1) % window_len;
                if !cache.known_monsters.contains_key(&slot_idx) && queued_slots.insert(slot_idx) {
                    probes.push((slot_idx, va));
                }
            }
            cache.scan_cursor = cursor;
            (known_list, probes)
        };

        if known_list.is_empty() && probe_list.is_empty() {
            return Vec::new();
        }

        // Unified single-batch read:
        // - Known monsters: (va+0x04, 4) + (va+0x290, 8) [coalesced to 1 span!] + (va+0x323C, 8)
        // - Probe slice:    (va+0x04, 0x70) + (va+0x290, 8) [coalesced to 1 span!]
        let mut reqs: Vec<(u64, usize)> =
            Vec::with_capacity(known_list.len() * 3 + probe_list.len() * 2);
        for km in &known_list {
            reqs.push((km.va + 0x04, 4));
            reqs.push((km.va + 0x290, 8));
            reqs.push((km.va + 0x323C, 8));
        }
        let probe_req_start = reqs.len();
        // Players share the existing discovery batch; no extra ADB round trip for party telemetry.
        for &(_, va) in &probe_list {
            reqs.push((va + 0x04, 0xD4));
            reqs.push((va + 0x290, 8));
            reqs.push((va + 0x323C, 8));
            reqs.push((va + 0x6F6C, 4));
            reqs.push((va + 0x6E18, 4));
        }
        let cached_players = self.nearby_players_cache.lock().unwrap().1.clone();
        let known_players: Vec<(i32, u64)> = {
            let cache = self.npc_pool_scan_cache.lock().unwrap();
            cached_players.iter().filter(|p| p.map_id == fallback_map_id).take(if matches!(fallback_map_id, 100 | 150 | 200 | 300 | 350 | 400 | 500 | 501) { 12 } else { 64 })
                .filter_map(|p| cache.cached_tbl_ptrs.iter().find(|(slot, _)| *slot == p.npc_index).copied()).collect()
        };
        let player_req_start = reqs.len();
        for &(_, va) in &known_players {
            reqs.push((va + 0x04, 0xD4));
            reqs.push((va + 0x323C, 8));
            reqs.push((va + 0x6F6C, 4));
        }

        let Ok(batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &reqs)
            .await
        else {
            return Vec::new();
        };

        self.npc_pool_read_ok.store(
            batch.len() == reqs.len() && batch.iter().zip(&reqs).take(known_list.len() * 3).all(|(b, (_, len))|
                b.as_ref().is_some_and(|b| b.len() >= *len)),
            Ordering::Relaxed,
        );
        let mut monsters: Vec<MonsterSnapshot> = Vec::with_capacity(known_list.len() + 8);
        let mut stale_slots: Vec<i32> = Vec::new();

        for (i, km) in known_list.iter().enumerate() {
            let base_i = i * 3;
            let (Some(Some(id_b)), Some(Some(hp_b)), Some(Some(xy_b))) =
                (batch.get(base_i), batch.get(base_i + 1), batch.get(base_i + 2))
            else {
                continue;
            };
            if id_b.len() < 4 || hp_b.len() < 8 || xy_b.len() < 8 {
                continue;
            }
            let cur_id = u32::from_le_bytes([id_b[0], id_b[1], id_b[2], id_b[3]]);
            let hp_max = i32::from_le_bytes([hp_b[0], hp_b[1], hp_b[2], hp_b[3]]);
            let hp = i32::from_le_bytes([hp_b[4], hp_b[5], hp_b[6], hp_b[7]]);
            if cur_id == 0 || cur_id != km.npc_id || hp_max <= 0 || hp <= 0 {
                stale_slots.push(km.slot_idx);
                // SPEC_20: If the pinned combat target itself is confirmed dead (`hp <= 0` with same `npc_id`),
                // emit a single `hp = 0` marker snapshot so `Strict Sticky Target Lock` releases cleanly on tick 0.
                if pinned_npc_id == Some(km.npc_id) && cur_id == km.npc_id && hp <= 0 {
                    let raw_x = i32::from_le_bytes([xy_b[0], xy_b[1], xy_b[2], xy_b[3]]);
                    let raw_y = i32::from_le_bytes([xy_b[4], xy_b[5], xy_b[6], xy_b[7]]);
                    let pos_x = if raw_x > 4096 { raw_x / 256 } else { raw_x };
                    let pos_y = if raw_y > 4096 { raw_y / 512 } else { raw_y };
                    monsters.push(MonsterSnapshot { template_key: km.template_key, raw_kind: km.raw_kind,
                        npc_id: km.npc_id,
                        npc_index: km.slot_idx,
                        kind: km.kind,
                        name: km.name.clone(),
                        map_id: km.map_id,
                        pos_x: pos_x.max(1),
                        pos_y: pos_y.max(1),
                        hp: 0,
                        hp_max: hp_max.max(1),
                    });
                }
                continue;
            }
            let raw_x = i32::from_le_bytes([xy_b[0], xy_b[1], xy_b[2], xy_b[3]]);
            let raw_y = i32::from_le_bytes([xy_b[4], xy_b[5], xy_b[6], xy_b[7]]);
            if let Some(cached) = self.npc_pool_scan_cache.lock().unwrap().known_monsters.get_mut(&km.slot_idx) {
                cached.last_mps = atfarm_contracts::MpsCoord { x:raw_x,y:raw_y };
            }
            let pos_x = if raw_x > 4096 { raw_x / 256 } else { raw_x };
            let pos_y = if raw_y > 4096 { raw_y / 512 } else { raw_y };
            if pos_x <= 0 || pos_x > 1000 || pos_y <= 0 || pos_y > 1000 {
                continue;
            }
            monsters.push(MonsterSnapshot { template_key: km.template_key, raw_kind: km.raw_kind,
                npc_id: km.npc_id,
                npc_index: km.slot_idx,
                kind: km.kind,
                name: km.name.clone(),
                map_id: km.map_id,
                pos_x,
                pos_y,
                hp,
                hp_max,
            });
        }

        let now = Instant::now();
        let mut newly_found: Vec<(CachedMonsterSlot, i32, i32, Vec<u8>)> = Vec::new();
        let mut players_by_id: HashMap<u32, NearbyPlayerSnapshot> = HashMap::new();
        for (i, &(slot, _)) in known_players.iter().enumerate() {
            let offset = player_req_start + i * 3;
            if let (Some(Some(hdr)), Some(Some(xy)), Some(Some(state))) = (batch.get(offset), batch.get(offset+1), batch.get(offset+2)) {
                if let Some(player) = Self::player_from_pool_sample(slot, hdr, xy, state, fallback_map_id) {
                    players_by_id.insert(player.npc_id, player);
                }
            }
        }
        let mut max_active_slot = 0usize;
        {
            let mut meta_cache = self.npc_meta_cache.lock().unwrap();
            if meta_cache.len() > 512 {
                meta_cache.retain(|_, (_, _, ts)| ts.elapsed() < Duration::from_secs(15));
            }
            for (i, &(slot_idx, va)) in probe_list.iter().enumerate() {
                let base_i = probe_req_start + i * 5;
                let (Some(Some(hdr)), Some(Some(hp_b))) = (batch.get(base_i), batch.get(base_i + 1))
                else {
                    continue;
                };
                if hdr.len() < 0xD4 || hp_b.len() < 8 {
                    continue;
                }
                if i32_at(hdr,0xD0) == Some(5) {
                    if let (Some(Some(xy)), Some(Some(state))) = (batch.get(base_i+2), batch.get(base_i+3)) {
                        if let Some(player) = Self::player_from_pool_sample(slot_idx, hdr, xy, state, fallback_map_id) {
                            players_by_id.insert(player.npc_id, player);
                        }
                    }
                    continue;
                }
                let npc_id = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
                if npc_id == 0 {
                    continue;
                }
                max_active_slot = max_active_slot.max(slot_idx as usize);
                let hp_max = i32::from_le_bytes([hp_b[0], hp_b[1], hp_b[2], hp_b[3]]);
                let hp = i32::from_le_bytes([hp_b[4], hp_b[5], hp_b[6], hp_b[7]]);
                if hp_max <= 0 || hp <= 0 {
                    continue;
                }
                let (kind, name) = match meta_cache.get(&npc_id) {
                    Some((cached_kind, cached_name, ts))
                        if ts.elapsed() < Duration::from_secs(15) =>
                    {
                        (*cached_kind, cached_name.clone())
                    }
                    _ => {
                        let Some(k) = i32_at(hdr,0xD0).and_then(|kind| u8::try_from(kind).ok()) else { continue; };
                        if k != 0 {
                            continue;
                        }
                        let decoded = decode_tcvn3_to_utf8(&hdr[0x40..0x64]); // 0x44..0x68 - 0x04
                        if decoded.is_empty() {
                            continue;
                        }
                        meta_cache.insert(npc_id, (k, decoded.clone(), now));
                        (k, decoded)
                    }
                };
                if kind != 0 {
                    continue;
                }
                let Some(xy) = batch.get(base_i + 2).and_then(|b| b.as_ref()) else { continue; };
                let (Some(x), Some(y)) = (i32_at(xy, 0), i32_at(xy, 4)) else { continue; };
                let raw_map = u32::from_le_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]); // 0x0C - 0x04
                newly_found.push((
                    CachedMonsterSlot {
                        slot_idx,
                        va,
                        template_key: batch.get(base_i+4).and_then(|b| b.as_ref()).and_then(|b| u32_at(b, 0)),
                        last_mps: atfarm_contracts::MpsCoord { x, y },
                        npc_id,
                        kind,
                        raw_kind:hdr[0x6D] as i8,
                        map_id: if raw_map > 0 {
                            raw_map
                        } else {
                            fallback_map_id
                        },
                        name,
                    },
                    hp,
                    hp_max,
                    batch.get(base_i + 2).and_then(|b| b.clone()).unwrap_or_default(),
                ));
            }
        }

        // XY of newly discovered monsters is already in the unified batch.
        {
            let mut cache = self.npc_pool_scan_cache.lock().unwrap();
            for (mut km, hp, hp_max, xy_b) in newly_found {
                if xy_b.len() < 8 { continue; }
                let raw_x = i32::from_le_bytes(xy_b[0..4].try_into().unwrap());
                let raw_y = i32::from_le_bytes(xy_b[4..8].try_into().unwrap());
                km.last_mps = atfarm_contracts::MpsCoord { x:raw_x,y:raw_y };
                let pos_x = if raw_x > 4096 { raw_x / 256 } else { raw_x };
                let pos_y = if raw_y > 4096 { raw_y / 512 } else { raw_y };
                if !(1..=1000).contains(&pos_x) || !(1..=1000).contains(&pos_y) { continue; }
                monsters.push(MonsterSnapshot { template_key: km.template_key, raw_kind: km.raw_kind, npc_id: km.npc_id, npc_index: km.slot_idx,
                    kind: km.kind, name: km.name.clone(), map_id: km.map_id, pos_x, pos_y, hp, hp_max });
                cache.hot_monster_slots.insert(km.slot_idx, Instant::now());
                cache.known_monsters.insert(km.slot_idx, km);
            }
        }
        *self.nearby_players_cache.lock().unwrap() = (Some(Instant::now()), {
            let mut players: Vec<_> = players_by_id.into_values().collect();
            players.sort_by_key(|p| {
                let distance = own_position.map(|(x, y)| {
                    let dx = i64::from(p.pos_x) - i64::from(x);
                    let dy = i64::from(p.pos_y) - i64::from(y);
                    dx*dx + dy*dy
                }).unwrap_or(i64::MAX);
                (distance, p.npc_id)
            });
            if matches!(fallback_map_id, 100 | 150 | 200 | 300 | 350 | 400 | 500 | 501) { players.truncate(12); }
            players
        });

        {
            let mut cache = self.npc_pool_scan_cache.lock().unwrap();
            for slot_idx in stale_slots {
                cache.known_monsters.remove(&slot_idx);
            }
            if max_active_slot > cache.high_water_slot {
                cache.high_water_slot = max_active_slot;
            }
        }

        monsters
    }

}
