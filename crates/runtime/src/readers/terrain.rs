//! Scene terrain is x-major; KSubWorld occupancy is y-major and refreshed each snapshot.
use super::{capacity, i32_at, ptr_at, u32_at, RamReader};
use super::roots::Roots;
use atfarm_contracts::{MpsCoord, TerrainProvenance, TerrainRegion, TerrainSnapshot};
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct TerrainCache {
    blocks: BTreeMap<(u32, i32, i32), TerrainRegion>,
}

pub fn scene_slot(scene: u64, dx: i32, dy: i32) -> Option<u64> {
    if !(-3..=3).contains(&dx) || !(-3..=3).contains(&dy) { return None; }
    scene.checked_add_signed(0x32484 + 4 * i64::from(dx + 7*dy))
}

pub async fn read(reader: &RamReader<'_>, roots: &Roots, cache: &mut TerrainCache) -> Option<TerrainSnapshot> {
    // Region loading may race either identity check. Retry fresh RAM, never
    // return previous occupancy as if it were a coherent new read.
    for _ in 0..3 {
        if let Some(snapshot) = read_once(reader, roots, cache).await { return Some(snapshot); }
        if reader.lost_pid().is_some() { break; }
    }
    None
}

async fn read_once(reader: &RamReader<'_>, roots: &Roots, cache: &mut TerrainCache) -> Option<TerrainSnapshot> {
    let requests = [(roots.self_npc + 0x0C, 8), (roots.scene + 0x1C, 8), (scene_slot(roots.scene, -3, -3)?, 49*4)];
    let before = reader.batch(&requests).await.ok()?;
    let identity = before.first()?.as_ref()?;
    let map_id = u32_at(identity, 0)?;
    let sw_index = i32_at(identity, 4)?;
    let center = before.get(1)?.as_ref()?;
    let center_rx = i32_at(center, 0)?;
    let center_ry = i32_at(center, 4)?;
    let pointers = before.get(2)?.as_ref()?;
    cache.blocks.retain(|&(map, rx, ry), _| map == map_id && (rx - center_rx).abs() <= 3 && (ry - center_ry).abs() <= 3);
    let loaded: Vec<_> = pointers.chunks_exact(4).enumerate().filter_map(|(i, bytes)| {
        Some((center_rx + i as i32 % 7 - 3, center_ry + i as i32 / 7 - 3, ptr_at(bytes, 0)?))
    }).collect();
    let missing: Vec<_> = loaded.iter().copied().filter(|&(rx, ry, ptr)| {
        cache.blocks.get(&(map_id, rx, ry)).is_none_or(|block| block.region_ptr != ptr)
    }).collect();
    let grids = reader.batch(&missing.iter().map(|&(_, _, ptr)| (ptr, 0x868)).collect::<Vec<_>>()).await.ok()?;
    for ((rx, ry, ptr), bytes) in missing.iter().zip(grids) {
        let Some(bytes) = bytes else { cache.blocks.remove(&(map_id, *rx, *ry)); continue; };
        let origin_mps = MpsCoord { x: i32_at(&bytes, 8)?, y: i32_at(&bytes, 12)? };
        if origin_mps.x / 512 != *rx || origin_mps.y / 1024 != *ry { continue; }
        let words = bytes[0x68..0x868].chunks_exact(4).map(|word| u32_at(word, 0)).collect::<Option<Vec<_>>>()?;
        cache.blocks.insert((map_id, *rx, *ry), TerrainRegion { rx: *rx, ry: *ry, region_ptr: *ptr, origin_mps,
            provenance: TerrainProvenance::RamLive, words, occupancy_first: None, occupancy_second: None });
    }
    let mut regions: Vec<_> = loaded.iter().filter_map(|&(rx, ry, ptr)|
        cache.blocks.get(&(map_id, rx, ry)).filter(|b| b.region_ptr == ptr).cloned()).collect();
    // If occupancy is unreadable, static facts remain available but full walkability stays Unknown.
    if let Some(set) = roots.subworld_set {
        if let Some(header) = reader.read(set, 8).await {
            if let (Some(array), Some(cap)) = (ptr_at(&header, 0), capacity(&header, 4, 64)) {
                if sw_index >= 0 && (sw_index as usize) < cap {
                    let sw = array + sw_index as u64 * 0xFC;
                    if let Some(header) = reader.read(sw + 0x14, 16).await {
                        if let (Some(array), Some(count)) = (ptr_at(&header, 0), capacity(&header, 12, 1024)) {
                            let dynamic_requests: Vec<_> = (0..count).map(|i| (array + i as u64 * 0xEF4 + 0xD8, 0x608)).collect();
                            if let Ok(dynamic) = reader.batch(&dynamic_requests).await {
                                for bytes in dynamic.into_iter().flatten() {
                                    let origin = MpsCoord { x: i32_at(&bytes, 0)?, y: i32_at(&bytes, 4)? };
                                    if let Some(region) = regions.iter_mut().find(|b| b.origin_mps == origin) {
                                        region.occupancy_first = Some(bytes[8..0x208].to_vec());
                                        region.occupancy_second = Some(bytes[0x408..0x608].to_vec());
                                    }
                                }
                            }
                            if reader.read(sw + 0x14, 16).await.as_ref() != Some(&header) { return None; }
                        }
                    }
                }
            }
        }
    }
    if reader.batch(&requests).await.ok()? != before { return None; }
    Some(TerrainSnapshot { map_id, center_rx, center_ry, regions, consistent: true })
}
