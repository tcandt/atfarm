//! KTeam membership is read by team_id, never assumed to be table element 1.
use super::{capacity, i32_at, ptr_at, u32_at, RamReader};
use super::roots::Roots;
use atfarm_contracts::{TeamMemberSnapshot, TeamSnapshot};
use crate::memory_provider::decode_tcvn3_to_utf8 as text;

pub fn parse(team_id: i32, bytes: &[u8]) -> Option<TeamSnapshot> {
    // Phase A 0x008B4928 / 0x00936F2D read a BYTE at +0xF0.
    let count = *bytes.get(0xF0)?;
    if !(1..=8).contains(&count) { return None; }
    let captain = u32_at(bytes, 0x0C)?;
    let mut members = Vec::new();
    for i in 0..usize::from(count) {
        let id = u32_at(bytes, 0xB8 + i * 4)?;
        if id == 0 { return None; }
        members.push(TeamMemberSnapshot { dw_id: id, name: text(bytes.get(0x10+i*21..0x10+(i+1)*21)?), position: None });
    }
    if !members.iter().any(|member| member.dw_id == captain) { return None; }
    Some(TeamSnapshot { team_id, in_team: true, captain_dw_id: Some(captain), member_count: Some(count), members })
}

pub async fn read(reader: &RamReader<'_>, roots: &Roots) -> Option<TeamSnapshot> {
    let player_flags = reader.read(roots.player + 0x374C, 5).await?;
    let team_id = i32_at(&player_flags, 0)?;
    if player_flags[4] == 0 {
        return Some(TeamSnapshot { team_id, in_team: false, captain_dw_id: None, member_count: Some(0), members: vec![] });
    }
    let pool = roots.team_pool?;
    let header = reader.read(pool, 8).await?;
    let table = ptr_at(&header, 0)?;
    let cap = capacity(&header, 4, 4096)?;
    if team_id < 0 || team_id as usize >= cap { return None; }
    let slot = table + team_id as u64 * 4;
    let slot_bytes = reader.read(slot, 4).await?;
    let ptr = ptr_at(&slot_bytes, 0)?;
    let bytes = reader.read(ptr, 0xF4).await?;
    let after = reader.batch(&[(roots.player + 0x374C, 5), (pool, 8), (slot, 4)]).await.ok()?;
    if after != vec![Some(player_flags), Some(header), Some(slot_bytes)] { return None; }
    parse(team_id, &bytes)
}
