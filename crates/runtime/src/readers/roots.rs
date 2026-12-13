//! Verified roots for the pinned ELF32 i386 SysV build; this is never ECX thiscall.
use super::{capacity, i32_at, ptr_at, RamReader};

pub const PINNED_SHA256: &str = "5707deb382eb6979af03504d5238dc7deb866385b4ae38d7637bf1cc6b219b5c";
pub const CORE_RVA: u64 = 0x01AF6084;
pub const TRACKER_RVA: u64 = 0x01B10BBC;

#[derive(Debug, Clone)]
pub struct Roots {
    pub core: u64,
    pub player: u64,
    pub npc_pool: u64,
    pub npc_table: u64,
    pub npc_capacity: usize,
    pub self_index: i32,
    pub self_npc: u64,
    pub team_pool: Option<u64>,
    pub tracker: Option<u64>,
    pub scene: u64,
    pub subworld_set: Option<u64>,
    pub guards: Vec<(u64, Vec<u8>)>,
}

impl Roots {
    pub async fn resolve(reader: &RamReader<'_>, pin_verified: bool) -> Option<Self> {
        // A failed artifact pin must perform ZERO reads.
        if !pin_verified { return None; }
        let first = reader.batch(&[(reader.base + CORE_RVA, 4), (reader.base + TRACKER_RVA, 4)]).await.ok()?;
        let core_bytes = first.first()?.as_ref()?;
        let core = ptr_at(core_bytes, 0)?;
        let pools = reader.read(core + 0x273680, 0x24).await?;
        let player_pool = ptr_at(&pools, 0)?;
        let npc_pool = ptr_at(&pools, 4)?;
        let heads = reader.batch(&[(player_pool, 8), (npc_pool, 8), (core + 0x2AD558, 4)]).await.ok()?;
        let player_head = heads.first()?.as_ref()?;
        let npc_head = heads.get(1)?.as_ref()?;
        let player_table = ptr_at(player_head, 0)?;
        if capacity(player_head, 4, 4096)? <= 1 { return None; }
        let npc_table = ptr_at(npc_head, 0)?;
        let npc_capacity = capacity(npc_head, 4, 4096)?;
        let player_slot = reader.read(player_table + 4, 4).await?;
        let player = ptr_at(&player_slot, 0)?;
        let index_bytes = reader.read(player + 0x9C, 4).await?;
        let self_index = i32_at(&index_bytes, 0)?;
        if self_index < 0 || self_index as usize >= npc_capacity { return None; }
        let self_slot = reader.read(npc_table + self_index as u64 * 4, 4).await?;
        let self_npc = ptr_at(&self_slot, 0)?;
        let mut guards = vec![
            (reader.base + CORE_RVA, core_bytes.clone()), (core + 0x273680, pools.clone()),
            (player_pool, player_head.clone()), (npc_pool, npc_head.clone()),
            (player_table + 4, player_slot), (player + 0x9C, index_bytes),
            (npc_table + self_index as u64 * 4, self_slot),
        ];
        let tracker = first.get(1)?.as_ref().and_then(|b| ptr_at(b, 0));
        if let Some(bytes) = first.get(1)?.as_ref() {
            guards.push((reader.base + TRACKER_RVA, bytes.clone()));
        }
        let subworld_set = heads.get(2)?.as_ref().and_then(|b| ptr_at(b, 0));
        if let Some(bytes) = heads.get(2)?.as_ref() { guards.push((core + 0x2AD558, bytes.clone())); }
        Some(Self { core, player, npc_pool, npc_table, npc_capacity, self_index, self_npc,
            team_pool: ptr_at(&pools, 0x1C), tracker, scene: core + 0x2736A4, subworld_set, guards })
    }

    pub async fn unchanged(&self, reader: &RamReader<'_>) -> bool {
        let requests: Vec<_> = self.guards.iter().map(|(va, bytes)| (*va, bytes.len())).collect();
        reader.batch(&requests).await.ok().is_some_and(|batch|
            batch.iter().zip(&self.guards).all(|(actual, (_, expected))| actual.as_ref() == Some(expected)))
    }
}
