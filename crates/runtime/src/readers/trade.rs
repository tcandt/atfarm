//! Read-only KUiTrade/KTrade. Local flags do not establish partner identity or ACK.
use super::{i32_at, ptr_at, u32_at, RamReader};
use super::roots::Roots;
use atfarm_contracts::{TradeOfferSnapshot, TradeSnapshot};
use crate::memory_provider::decode_tcvn3_to_utf8 as text;

pub const TRADE_UI_RVA: u64 = 0x01B193C8;

pub fn parse_offers(bytes: &[u8]) -> Option<Vec<TradeOfferSnapshot>> {
    if !bytes.len().is_multiple_of(0x1C) { return None; }
    bytes.chunks_exact(0x1C).map(|b| Some(TradeOfferSnapshot {
        genre: i32_at(b, 0)?, object: i32_at(b, 4)?, x: i32_at(b, 8)?, y: i32_at(b, 12)?,
        width: i32_at(b, 16)?, height: i32_at(b, 20)?, unknown_18: i32_at(b, 24)?,
    })).collect()
}

fn flag(bytes: &[u8], at: usize) -> Option<bool> {
    match i32_at(bytes, at)? { 0 => Some(false), 1 => Some(true), _ => None }
}

pub async fn read(reader: &RamReader<'_>, roots: &Roots) -> Option<TradeSnapshot> {
    let initial = reader.batch(&[(reader.base + TRADE_UI_RVA, 4), (roots.player + 0x2E04, 0x34)]).await.ok()?;
    let slot = initial.first()?.as_ref()?;
    let raw_ptr = u32_at(slot, 0)?;
    let flags = initial.get(1)?.as_ref()?;
    let mut trade = TradeSnapshot { trade_window_open: raw_ptr != 0,
        self_confirmed: flag(flags, 4), self_locked: flag(flags, 8),
        partner_confirmed: flag(flags, 12), partner_locked: flag(flags, 16),
        partner_name: Some(text(&flags[0x14..])), ..TradeSnapshot::default() };
    if raw_ptr == 0 { return Some(trade); }
    let ui = ptr_at(slot, 0)?;
    let heads = reader.batch(&[(ui + 0x2470, 4), (ui + 0x4B5C, 4),
        (ui + 0xB00 + 0x88, 8), (ui + 0x275C + 0x88, 8)]).await.ok()?;
    trade.self_money = heads[0].as_ref().and_then(|b| i32_at(b, 0));
    trade.partner_money = heads[1].as_ref().and_then(|b| i32_at(b, 0));
    let mut offers = Vec::new();
    for bytes in [&heads[2], &heads[3]] {
        let head = bytes.as_ref()?;
        let count = i32_at(head, 0)?;
        if !(0..=128).contains(&count) { return None; }
        offers.push(if count == 0 { vec![] } else {
            parse_offers(&reader.read(ptr_at(head, 4)?, count as usize * 0x1C).await?)?
        });
    }
    let after = reader.batch(&[(reader.base + TRADE_UI_RVA, 4),
        (ui + 0xB88, 8), (ui + 0x27E4, 8)]).await.ok()?;
    if after != vec![Some(slot.clone()), heads[2].clone(), heads[3].clone()] { return None; }
    trade.partner_offers = offers.pop();
    trade.self_offers = offers.pop();
    Some(trade)
}
