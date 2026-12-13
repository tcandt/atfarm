//! Cash/weight are signed native fields. Invalid values stay unknown.
use super::{i32_at, RamReader};
use super::roots::Roots;
use atfarm_contracts::{RepairItemFacts, WorldSnapshot};
use std::time::Duration;

/// Stack quantity can change without changing active_item_count. Hunting must
/// expose the inventory receipt inside the post-kill verification window.
pub fn bag_refresh_interval(snapshot: &WorldSnapshot) -> Duration {
    if snapshot.ui_shop_open || snapshot.active_missions.iter().any(|m|
        (1599..=1736).contains(&m.mission_id))
        || (2968..=2975).any(|slot| snapshot.ktask_vars.get(&slot).is_some_and(|id| (1599..=1736).contains(id)))
        || snapshot.map_id.is_some_and(|map|
        !matches!(map, 100 | 150 | 200 | 300 | 350 | 400 | 500 | 501))
    {
        Duration::from_millis(350)
    } else {
        Duration::from_secs(15)
    }
}

pub fn parse_repair(attributes: &[u8], price: &[u8], gdp: &[u8], children: &[u8]) -> Option<RepairItemFacts> {
    Some(RepairItemFacts { max_dur: i32_at(attributes, 0x10)?, cur_dur: i32_at(attributes, 0x20)?,
        base_price: i32_at(price, 0)?, factor: i16::from_le_bytes(attributes.get(0x32..0x34)?.try_into().ok()?),
        genre: *gdp.get(8)?, detail: *gdp.get(9)?,
        children_absent_verified: super::u32_at(children, 0)? == 0 })
}

pub async fn read_balances(reader: &RamReader<'_>, roots: &Roots, snap: &mut WorldSnapshot) {
    let requests = [(roots.player + 0x19C, 4), (roots.self_npc + 0x2E8, 4),
        (roots.player + 0x1F8, 4), (roots.player + 0x42F4, 8), (roots.player + 0x3FB8, 4)];
    let Ok(bytes) = reader.batch(&requests).await else { return; };
    let signed = |index: usize, at| bytes.get(index)?.as_ref().and_then(|b| i32_at(b, at)).filter(|v| *v >= 0);
    snap.bag_weight = signed(0, 0).map(|n| n as u32);
    snap.bag_weight_max = signed(1, 0).filter(|n| *n > 0).map(|n| n as u32);
    snap.cash = signed(2, 0);
    snap.yin_piao = signed(3, 0);
    snap.yin_piao_bound = signed(3, 4);
    snap.gold_coin = signed(4, 0);
}

use crate::memory_provider::{LiveMemoryStateProvider, is_valid_userspace_addr, decode_tcvn3_to_utf8};

impl LiveMemoryStateProvider {
    /// Scans player's `KItemList + 0x2D0` & `ItemPool` cleanly in 2 batched reads (cached across steady ticks).
    pub(crate) async fn scan_bag_items_from_kitemlist(
        &self,
        k_item_list_va: u64,
        item_pool_va: u64,
    ) -> Option<Vec<atfarm_contracts::BagItemSnapshot>> {
        let Ok(pass1) = self
            .mem_client
            .read_memory_batch(
                &self.adb_serial,
                self.pid,
                &[(k_item_list_va + 0x2D0, 128 * 0x14), (item_pool_va, 8)],
            )
            .await
        else {
            return None;
        };
        let (Some(Some(slot_bytes)), Some(Some(pool_hdr))) = (pass1.first(), pass1.get(1)) else {
            return None;
        };
        if pool_hdr.len() < 8 || slot_bytes.len() != 128 * 0x14 {
            return None;
        }
        let item_tbl_va =
            u32::from_le_bytes([pool_hdr[0], pool_hdr[1], pool_hdr[2], pool_hdr[3]]) as u64;
        let item_cap =
            i32::from_le_bytes([pool_hdr[4], pool_hdr[5], pool_hdr[6], pool_hdr[7]]);
        if !is_valid_userspace_addr(item_tbl_va) || item_cap <= 0 || item_cap > 512 {
            return None;
        }
        let mut active_slots: Vec<(u16, i32, i32, i32, i32)> = Vec::new();
        for (slot_idx, chunk) in slot_bytes.chunks_exact(0x14).enumerate() {
            let n_idx = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let n_place = i32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            let n_x = i32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]);
            let n_y = i32::from_le_bytes([chunk[12], chunk[13], chunk[14], chunk[15]]);
            if n_idx > 0 && matches!(n_place, 1..=3) {
                if n_idx >= item_cap { return None; }
                active_slots.push((slot_idx as u16, n_idx, n_place, n_x, n_y));
            }
        }
        if active_slots.is_empty() {
            let guard = self.mem_client.read_memory_batch(&self.adb_serial, self.pid,
                &[(k_item_list_va + 0x2D0, 128 * 0x14), (item_pool_va, 8)]).await.ok()?;
            if guard.first()?.as_ref()? != slot_bytes || guard.get(1)?.as_ref()? != pool_hdr {
                return None;
            }
            return Some(Vec::new());
        }
        let Ok(tbl_batch) = self
            .mem_client
            .read_memory_batch(
                &self.adb_serial,
                self.pid,
                &[(item_tbl_va, (item_cap as usize) * 4)],
            )
            .await
        else {
            return None;
        };
        let Some(Some(tbl_bytes)) = tbl_batch.first() else {
            return None;
        };
        let mut ptr_slots = Vec::with_capacity(active_slots.len());
        let mut item_reqs = Vec::with_capacity(active_slots.len() * 5);
        for (slot, n_idx, place, pos_x, pos_y) in active_slots {
            let off = (n_idx as usize) * 4;
            if off + 4 > tbl_bytes.len() {
                return None;
            }
            let it_va = u32::from_le_bytes([
                tbl_bytes[off],
                tbl_bytes[off + 1],
                tbl_bytes[off + 2],
                tbl_bytes[off + 3],
            ]) as u64;
            if is_valid_userspace_addr(it_va) {
                ptr_slots.push((slot, n_idx, place, pos_x, pos_y));
                item_reqs.push((it_va + 0x04, 4));
                item_reqs.push((it_va + 0x94, 0x48));
                item_reqs.push((it_va + 0x1D0, 4));
                item_reqs.push((it_va + 0xB30, 64));
                item_reqs.push((it_va + 0xB84, 0x10));
                item_reqs.push((it_va + 0x4A4, 4));
                item_reqs.push((it_va + 0xB18, 4));
            } else {
                return None;
            }
        }
        if item_reqs.is_empty() {
            return None;
        }
        let Ok(item_batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &item_reqs)
            .await
        else {
            return None;
        };
        let mut out = Vec::with_capacity(ptr_slots.len());
        for (i, (slot, n_idx, place, pos_x, pos_y)) in ptr_slots.into_iter().enumerate() {
            let Some(Some(b_id)) = item_batch.get(i * 7) else {
                return None;
            };
            let Some(Some(b_attr)) = item_batch.get(i * 7 + 1) else {
                return None;
            };
            let Some(Some(b_mag)) = item_batch.get(i * 7 + 2) else {
                return None;
            };
            let Some(Some(b_name)) = item_batch.get(i * 7 + 3) else {
                return None;
            };
            let Some(Some(b_gdp)) = item_batch.get(i * 7 + 4) else {
                return None;
            };
            if b_id.len() < 4 || b_attr.len() < 0x48 || b_mag.len() < 4 || b_gdp.len() < 16 || b_name.len() != 64 {
                return None;
            }
            let flags_b84 = u32::from_le_bytes([b_gdp[0], b_gdp[1], b_gdp[2], b_gdp[3]]);
            let genre = b_gdp[8];
            let detail = b_gdp[9];
            let particular = u16::from_le_bytes([b_gdp[10], b_gdp[11]]);
            let unid_b90 = u32::from_le_bytes([b_gdp[12], b_gdp[13], b_gdp[14], b_gdp[15]]);
            let is_unidentified = genre == 0 && ((flags_b84 & 0x0001) == 0 || unid_b90 > 0);
            out.push(atfarm_contracts::BagItemSnapshot {
                slot,
                n_idx,
                place,
                dw_id: u32::from_le_bytes([b_id[0], b_id[1], b_id[2], b_id[3]]),
                genre,
                detail,
                particular,
                count: u32::from_le_bytes([b_attr[0x20], b_attr[0x21], b_attr[0x22], b_attr[0x23]]),
                max_count: u32::from_le_bytes([
                    b_attr[0x10],
                    b_attr[0x11],
                    b_attr[0x12],
                    b_attr[0x13],
                ]),
                x: pos_x,
                y: pos_y,
                level_req: u16::from_le_bytes([b_attr[0x14], b_attr[0x15]]),
                magic_type: i32::from_le_bytes([b_mag[0], b_mag[1], b_mag[2], b_mag[3]]),
                quality_tier: u32::from_le_bytes([
                    b_attr[0x44],
                    b_attr[0x45],
                    b_attr[0x46],
                    b_attr[0x47],
                ]),
                sect_flag: u32::from_le_bytes([b_attr[0], b_attr[1], b_attr[2], b_attr[3]]),
                is_unidentified,
                name: decode_tcvn3_to_utf8(b_name),
                repair: item_batch.get(i * 7 + 5).and_then(|b| b.as_deref()).zip(item_batch.get(i * 7 + 6).and_then(|b| b.as_deref()))
                    .and_then(|(price, children)| parse_repair(b_attr, price, b_gdp, children)),
            });
        }
        // A changing slot/table cannot establish a complete inventory receipt.
        let guard = self.mem_client.read_memory_batch(&self.adb_serial, self.pid,
            &[(k_item_list_va + 0x2D0, 128 * 0x14), (item_pool_va, 8),
              (item_tbl_va, (item_cap as usize) * 4)]).await.ok()?;
        if guard.first()?.as_ref()? != slot_bytes || guard.get(1)?.as_ref()? != pool_hdr
            || guard.get(2)?.as_ref()? != tbl_bytes { return None; }
        Some(out)
    }

}
