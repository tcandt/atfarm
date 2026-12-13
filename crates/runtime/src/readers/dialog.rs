//! B10: bounded libc++ string/vector reads; Structures root.27 and Show@B68C80.
use super::{u32_at, valid_range, RamReader};
use atfarm_contracts::game_state::MsgSelIdentity;

pub async fn read_identity(reader: &RamReader<'_>, address: u64) -> Option<MsgSelIdentity> {
    let tail = reader.read(address + 0x33D0, 0x78).await?;
    let begin = u32_at(&tail, 0x28)? as u64;
    let end = u32_at(&tail, 0x2C)? as u64;
    let cap = u32_at(&tail, 0x30)? as u64;
    let page = u32_at(&tail, 0x74)? as i32;
    let length = end.checked_sub(begin)?;
    if length == 0 || length > 9 * 12 || length % 12 != 0 || end > cap
        || !valid_range(begin, length as usize) || page < 0 {
        return None;
    }
    let rows = reader.read(begin, length as usize).await?;
    let mut option_hex = Vec::new();
    for row in rows.chunks_exact(12) {
        let bytes = if row[0] & 1 == 0 {
            let len = (row[0] >> 1) as usize;
            if len > 10 { return None; }
            row.get(1..1 + len)?.to_vec()
        } else {
            let len = u32_at(row, 4)? as usize;
            let pointer = u32_at(row, 8)? as u64;
            if len == 0 || len > 0x1B0 || !valid_range(pointer, len) { return None; }
            reader.read(pointer, len).await?
        };
        if bytes.is_empty() || bytes.contains(&0) { return None; }
        option_hex.push(bytes.iter().map(|b| format!("{b:02x}")).collect());
    }
    // Detect vector relocation, page change, changed long/short string objects and uParam.
    if reader.read(address + 0x33D0, 0x78).await? != tail
        || reader.read(begin, length as usize).await? != rows {
        return None;
    }
    Some(MsgSelIdentity { self_va: address.try_into().ok()?, page,
        uparam: u32_at(&tail, 0)?, option_hex })
}

