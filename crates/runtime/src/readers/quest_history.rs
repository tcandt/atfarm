//! Read-only display history, verified at ba8900/9de1c0 and 9e12e0.
//! The records do not establish task identity, acceptance epoch or receive time.
use super::{i32_at, ptr_at, u32_at, RamReader};
use atfarm_contracts::quest_safety::QuestProgressObservation;
use crate::memory_provider::decode_tcvn3_to_utf8;

const ROOT_RVA: u64 = 0x1b1d5b4;
const STORE_OFFSET: u64 = 0x658;
const VPTR_RVA: u64 = 0x147c5a0;
const PREFIX: &[u8] = b"Ti\xd5n \xae\xe9 nhi\xd6m v\xf4:";
const MAX_RECORDS: usize = 128;
const MAX_TEXT_BYTES: usize = 10_240;
const MAX_TOTAL_TEXT_BYTES: usize = 128 * 1024;

pub fn parse_kill_message(text: &str) -> Option<(String, u32, u32)> {
    let body = text.strip_prefix("Tiến độ nhiệm vụ: Đã diệt ")?;
    let (target, fraction) = body.rsplit_once(' ')?;
    let (current, required) = fraction.split_once('/')?;
    if target.trim().is_empty() || current.is_empty() || required.is_empty()
        || !current.bytes().all(|b| b.is_ascii_digit())
        || !required.bytes().all(|b| b.is_ascii_digit())
    { return None; }
    let current = current.parse::<u32>().ok()?;
    let required = required.parse::<u32>().ok()?;
    (required > 0 && current <= required).then(|| (target.into(), current, required))
}

fn complete(rows: Vec<Option<Vec<u8>>>) -> Option<Vec<Vec<u8>>> {
    rows.into_iter().collect()
}

pub async fn read(reader: &RamReader<'_>, capture_id: &str, at_ms: u64)
    -> Result<Vec<QuestProgressObservation>, String>
{
    let root = reader.read(reader.base + ROOT_RVA, 4).await.ok_or("HISTORY_ROOT_UNREADABLE")?;
    let chat = ptr_at(&root, 0).ok_or("HISTORY_ROOT_INVALID")?;
    let store = chat + STORE_OFFSET;
    let header = reader.read(store, 0x84).await.ok_or("HISTORY_HEADER_UNREADABLE")?;
    if u32_at(&header, 0).map(u64::from) != Some(reader.base + VPTR_RVA) {
        return Err("HISTORY_VPTR_MISMATCH".into());
    }
    let count = i32_at(&header, 0x7c).ok_or("HISTORY_COUNT_MISSING")?;
    let capacity = i32_at(&header, 0x80).ok_or("HISTORY_CAPACITY_MISSING")?;
    if !(0..=MAX_RECORDS as i32).contains(&count)
        || !(count..=MAX_RECORDS as i32).contains(&capacity)
    { return Err("HISTORY_BUDGET_EXCEEDED".into()); }
    let array = if count == 0 { None } else { Some(ptr_at(&header, 0x78).ok_or("HISTORY_ARRAY_INVALID")?) };
    let pointers = match array {
        Some(array) => reader.read(array, count as usize * 4).await.ok_or("HISTORY_ARRAY_UNREADABLE")?,
        None => Vec::new(),
    };
    let addresses: Vec<_> = (0..count as usize).map(|i|
        ptr_at(&pointers, i * 4).ok_or("HISTORY_ENTRY_INVALID")).collect::<Result<_, _>>()?;
    let headers = complete(reader.batch(&addresses.iter().map(|p| (*p, 0x58)).collect::<Vec<_>>())
        .await.map_err(|_| "HISTORY_RECORD_READ_FAILED")?).ok_or("HISTORY_RECORD_UNREADABLE")?;
    let lengths: Vec<_> = headers.iter().map(|h| u32_at(h, 0x54)
        .filter(|n| *n as usize <= MAX_TEXT_BYTES).map(|n| n as usize)
        .ok_or("HISTORY_TEXT_BUDGET_EXCEEDED")).collect::<Result<_, _>>()?;
    if lengths.iter().sum::<usize>() > MAX_TOTAL_TEXT_BYTES {
        return Err("HISTORY_TOTAL_BUDGET_EXCEEDED".into());
    }
    let text_requests: Vec<_> = addresses.iter().zip(&lengths).map(|(p, n)| (*p + 0x264, n + 1)).collect();
    let texts = complete(reader.batch(&text_requests).await.map_err(|_| "HISTORY_TEXT_READ_FAILED")?)
        .ok_or("HISTORY_TEXT_UNREADABLE")?;
    let mut observations = Vec::new();
    let mut verify = Vec::new();
    for (i, text) in texts.iter().enumerate() {
        if text.last() != Some(&0) { return Err("HISTORY_TEXT_TERMINATOR_MISMATCH".into()); }
        let Some(offset) = text.windows(PREFIX.len()).position(|p| p == PREFIX) else { continue; };
        let tail = &text[offset..];
        let end = tail.iter().position(|b| matches!(*b, 0 | b'\r' | b'\n')).unwrap_or(tail.len());
        let Some((target, current, required)) = parse_kill_message(&decode_tcvn3_to_utf8(&tail[..end]))
            else { continue; };
        // Raw text, sender names, addresses and unrelated chat never leave this reader.
        observations.push(QuestProgressObservation {
            // Position identifies this retained record observation, not a receive sequence.
            evidence_id: format!("{capture_id}:{i}:{current}:{required}:{target}"),
            source: "PINNED_GAME_HISTORY".into(), target,
            reported_current: current, reported_required: required,
            captured_at_ms: at_ms, received_at_ms: None, quest_id: None,
            objective_id: None, target_template_key: None, quest_epoch: None,
        });
        verify.push(i);
    }
    // Revalidate matching text as well as headers and the complete pointer array:
    // a reused record can change without a change to count/capacity.
    let mut requests: Vec<_> = verify.iter().flat_map(|&i|
        [(addresses[i], 0x58), text_requests[i]]).collect();
    if let Some(array) = array { requests.push((array, pointers.len())); }
    requests.extend([(store, 0x84), (reader.base + ROOT_RVA, 4)]);
    let after = complete(reader.batch(&requests).await.map_err(|_| "HISTORY_READBACK_FAILED")?)
        .ok_or("HISTORY_READBACK_UNREADABLE")?;
    for (pair, &i) in after.chunks_exact(2).zip(&verify) {
        if pair[0] != headers[i] || pair[1] != texts[i] { return Err("HISTORY_ENTRY_CHANGED".into()); }
    }
    let start = verify.len() * 2;
    let header_index = start + usize::from(array.is_some());
    if array.is_some() && after[start] != pointers
        || after[header_index].get(0x78..0x84) != header.get(0x78..0x84)
        || u32_at(&after[header_index], 0) != u32_at(&header, 0)
        || after[header_index + 1] != root
    { return Err("HISTORY_IDENTITY_CHANGED".into()); }
    Ok(observations)
}
