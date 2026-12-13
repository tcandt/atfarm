//! Tracker display grains and typed task source conditions have separate meanings.
use super::{capacity, i32_at, ptr_at, u32_at, RamReader};
use super::roots::Roots;
use crate::memory_provider::decode_tcvn3_to_utf8 as text;
use atfarm_contracts::{KillerCondition, TaskSourceSnapshot, TrackerGrain};
use std::collections::BTreeMap;

pub const TRACKER_COUNT: usize = 10;
pub const TRACKER_STRIDE: usize = 0x160C;
pub const SOURCE_OFFSET: u64 = 0x97B4;
pub const KILLER_VPTR_RVA: u64 = 0x0147A1E0;

pub fn parse_killer(bytes: &[u8], base: u64, expected_task: i32) -> Option<KillerCondition> {
    if u64::from(u32_at(bytes, 0)?) != base.checked_add(KILLER_VPTR_RVA)? { return None; }
    let task_id = i32_at(bytes, 4)?;
    let condition_index = i32_at(bytes, 8)?;
    if task_id != expected_task || !(0..10).contains(&condition_index) { return None; }
    let required = i32_at(bytes, 0x120)?;
    let current = i32_at(bytes, 0x124)?;
    Some(KillerCondition { task_id, condition_index, event_key: u32_at(bytes, 0x11C)?,
        required, current, completed: current >= required })
}

fn grains(record: &[u8], offset: usize, count: usize) -> Option<Vec<TrackerGrain>> {
    if count > 10 { return None; }
    (0..count).map(|i| {
        let grain = record.get(offset + i * 0x108..offset + (i + 1) * 0x108)?;
        Some(TrackerGrain { completed: i32_at(grain, 0)?, index: grain[4], text: text(&grain[5..261]) })
    }).collect()
}

fn empty_task(task_id: i32) -> TaskSourceSnapshot {
    TaskSourceSnapshot { task_id, title: None, description: None, primary_grains: vec![],
        secondary_grains: vec![], killer_conditions: vec![], step_id: None, category: None, target: None }
}

pub fn parse_tracker(bytes: &[u8]) -> Option<BTreeMap<i32, TaskSourceSnapshot>> {
    if bytes.len() != TRACKER_COUNT * TRACKER_STRIDE { return None; }
    let mut tasks = BTreeMap::new();
    for record in bytes.chunks_exact(TRACKER_STRIDE) {
        let task_id = i32_at(record, 0)?;
        if task_id <= 0 { continue; }
        let main = i32_at(record, 0x1604)?;
        let secondary = i32_at(record, 0x1608)?;
        if !(0..=10).contains(&main) || !(0..=10).contains(&secondary) { return None; }
        let mut task = empty_task(task_id);
        task.title = Some(text(&record[4..36]));
        task.description = Some(text(&record[0x64..0x164]));
        task.primary_grains = grains(record, 0x164, main as usize)?;
        task.secondary_grains = grains(record, 0xBB4, secondary as usize)?;
        tasks.insert(task_id, task);
    }
    Some(tasks)
}

pub fn source_condition_pointers(bytes: &[u8]) -> Option<Vec<(i32, u64)>> {
    if !bytes.len().is_multiple_of(0x24C) { return None; }
    let mut pointers = Vec::new();
    for record in bytes.chunks_exact(0x24C) {
        let task_id = i32_at(record, 0x58)?;
        if task_id <= 0 { return None; }
        for (count_at, ptr_at_offset) in [(0, 4), (0x2C, 0x30)] {
            let count = i32_at(record, count_at)?;
            if !(0..=10).contains(&count) { return None; }
            for i in 0..count as usize {
                pointers.push((task_id, ptr_at(record, ptr_at_offset + i * 4)?));
            }
        }
    }
    Some(pointers)
}

pub fn ktask_address(core: u64, index: u32) -> Option<u64> {
    (index < 5000).then(|| core.checked_add(0x202584 + u64::from(index) * 4)).flatten()
}

pub async fn read(reader: &RamReader<'_>, roots: &Roots) -> Option<Vec<TaskSourceSnapshot>> {
    let source = roots.player + SOURCE_OFFSET;
    let mut requests = vec![(source, 8)];
    if let Some(tracker) = roots.tracker { requests.push((tracker + 0xDC8, TRACKER_COUNT * TRACKER_STRIDE)); }
    let batch = reader.batch(&requests).await.ok()?;
    let header = batch.first()?.as_ref()?;
    let count = i32_at(header, 0)?;
    // A conservative read budget, never a fabricated source capacity.
    if !(0..=128).contains(&count) { return None; }
    let mut tasks = if roots.tracker.is_some() {
        parse_tracker(batch.get(1)?.as_ref()?)?
    } else { BTreeMap::new() };
    if count > 0 {
        let records = reader.read(source + 8, count as usize * 0x24C).await?;
        for record in records.chunks_exact(0x24C) {
            let id = i32_at(record, 0x58)?;
            tasks.entry(id).or_insert_with(|| empty_task(id));
        }
        let pointers = source_condition_pointers(&records)?;
        let condition_requests: Vec<_> = pointers.iter().map(|&(_, ptr)| (ptr, 0x128)).collect();
        if !condition_requests.is_empty() {
            let conditions = reader.batch(&condition_requests).await.ok()?;
            let identity_requests: Vec<_> = pointers.iter().map(|&(_, ptr)| (ptr, 12)).collect();
            let after = reader.batch(&identity_requests).await.ok()?;
            for (((task_id, _), bytes), identity) in pointers.iter().zip(conditions).zip(after) {
                let bytes = bytes?;
                if identity.as_deref() != bytes.get(..12) { return None; }
                if let Some(condition) = parse_killer(&bytes, reader.base, *task_id) {
                    tasks.get_mut(task_id)?.killer_conditions.push(condition);
                }
            }
        }
        let after = reader.read(source + 8, records.len()).await?;
        if source_condition_pointers(&after)? != pointers
            || after.chunks_exact(0x24C).map(|record| i32_at(record, 0x58)).collect::<Vec<_>>()
                != records.chunks_exact(0x24C).map(|record| i32_at(record, 0x58)).collect::<Vec<_>>() {
            return None;
        }
    }
    if reader.read(source, 8).await.as_ref() != Some(header) { return None; }
    Some(tasks.into_values().collect())
}

/// Root capacities are validated by roots.rs, including player-pool element 1.
pub fn valid_npc_capacity(header: &[u8]) -> Option<usize> { capacity(header, 4, 4096) }
