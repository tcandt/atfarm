//! Physical KSkillList slots only. Native getters may insert lookup-tree nodes.
use atfarm_contracts::LearnedSkillSnapshot;
use super::{i32_at, ptr_at, u32_at, RamReader};

pub const SKILL_LIST_OFFSET: u64 = 0x6FFC;
pub const SLOT_COUNT: usize = 63;

pub fn parse(bytes: &[u8]) -> Option<Vec<LearnedSkillSnapshot>> {
    if bytes.len() != SLOT_COUNT * 12 { return None; }
    Some(bytes.chunks_exact(12).filter_map(|slot| {
        let skill_id = i32_at(slot, 0)?;
        let level = *slot.get(4)?;
        (skill_id > 0 && level > 0).then_some(LearnedSkillSnapshot { skill_id: skill_id as u32, level: u16::from(level) })
    }).collect())
}

pub async fn read(reader: &RamReader<'_>, npc: u64) -> Option<Vec<LearnedSkillSnapshot>> {
    parse(&reader.read(npc + SKILL_LIST_OFFSET + 0x34 + 12, SLOT_COUNT * 12).await?)
}
/// Active KPlayer bindings consumed by SkillOperation, distinct from UI shortcuts.
/// Layout at +0x4310: right ID, left ID, left level, right level (signed dwords).
pub fn parse_active_bindings(bytes: &[u8]) -> (Option<u16>, Option<u16>) {
    let binding = |id_offset, level_offset| -> Option<u16> {
        let id = super::i32_at(bytes, id_offset)?;
        let level = super::i32_at(bytes, level_offset)?;
        (id > 0 && level > 0).then(|| u16::try_from(id).ok()).flatten()
    };
    (binding(4, 8), binding(0, 12))
}

/// Traverse physical lookup nodes, never native getters (which insert nodes).
pub async fn read_combat(
    reader: &RamReader<'_>, roots: &super::roots::Roots,
    learned: &[LearnedSkillSnapshot],
    cached: &[atfarm_contracts::game_state::CombatSkillSnapshot],
) -> Option<atfarm_contracts::game_state::CombatRamSnapshot> {
    use atfarm_contracts::game_state::{CombatRamSnapshot, CombatSkillSnapshot};
    let rows = reader.batch(&[(roots.player+0x430C,20), (roots.self_npc+0xC4,4),
        (roots.self_npc+0x6E20,2), (roots.self_npc+0xA88,8),
        (roots.self_npc+0x6F6C,4)]).await.ok()?;
    let normal = u16::try_from(u32_at(rows.first()?.as_ref()?,0)?).ok().filter(|id| *id > 0);
    let active = u32_at(rows.first()?.as_ref()?,4)?;
    let needed: Vec<_> = learned.iter().filter(|s| Some(s.skill_id)==normal.map(u32::from)
        || s.skill_id==active).collect();
    let context = rows.get(3)?.as_ref()?;
    let target_id = Some(u32_at(context,0)?).filter(|id| *id > 0);
    let mut result = CombatRamSnapshot {
        right_target_moves_only: rows.get(4)?.as_ref().and_then(|b|u32_at(b,0)).map(|v|v&8!=0),
        normal_skill_id:normal, doing:i32_at(rows.get(1)?.as_ref()?,0),
        current_skill_id:Some(u16::from_le_bytes(rows.get(2)?.as_ref()?.as_slice().try_into().ok()?)),
        skills:Vec::new(), target_id, target_mps:None,cast_state:None,targets:Vec::new(),coherent:false,
    };
    result.skills = cached.iter().filter(|c| needed.iter().any(|s|
        u32::from(c.skill_id)==s.skill_id && c.level==s.level)).cloned().collect();
    if needed.iter().all(|s| result.skills.iter().any(|c| u32::from(c.skill_id)==s.skill_id && c.level==s.level)) {
        return Some(result);
    }
    let Some(manager) = reader.read(reader.base+0x014C43A0-0x258C,4).await.and_then(|b|ptr_at(&b,0)) else { return Some(result); };
    let Ok(fields) = reader.batch(&[(manager+0x28C,4),(manager+0x58,8)]).await else { return Some(result); };
    let (Some(root),Some(table),Some(objects)) = (
        fields.first()?.as_ref().and_then(|b|ptr_at(b,0)),
        fields.get(1)?.as_ref().and_then(|b|ptr_at(b,0)),
        fields.get(1)?.as_ref().and_then(|b|ptr_at(b,4))) else { return Some(result); };
    for skill in needed {
        let Some(id) = u16::try_from(skill.skill_id).ok() else {continue;};
        if result.skills.iter().any(|c| c.skill_id==id && c.level==skill.level) {
            continue;
        }
        let mut node = root;
        for _ in 0..32 {
            let Some(bytes) = reader.read(node,24).await else { break; };
            let key = u32_at(&bytes,16)?;
            if key == skill.skill_id {
                let row = u32_at(&bytes,20)?;
                if row == 0 || row > 65535 {break;}
                let value = reader.batch(&[(table+u64::from(row)*68,68),(objects+u64::from(row)*4,4)]).await.ok()?;
                let descriptor = value.first()?.as_ref()?;
                let object = value.get(1)?.as_ref().and_then(|b| ptr_at(b,0));
                let style = i32_at(descriptor,36)?;
                let radius = if let Some(object) = object {
                    if skill.level > 99 {None} else {
                        reader.read(object+u64::from(skill.level)*0x170+0x98,4).await.and_then(|b| i32_at(&b,0))
                    }
                } else {None};
                if let Some(radius_mps) = radius {
                    result.skills.push(CombatSkillSnapshot {skill_id:id,level:skill.level,style,radius_mps});
                }
                break;
            }
            let Some(next) = ptr_at(&bytes,if skill.skill_id < key {0} else {4}) else {break;};
            node = next;
        }
    }
    Some(result)
}

/// A bounded optimistic RAM transaction, not a claim that the game is paused.
/// Identity/map/binding guards bracket the dependent payload. Missing/recycled
/// slots retry the entire frame; no target position is reconstructed from map cells.
pub struct CombatFrame {
    pub ram: atfarm_contracts::game_state::CombatRamSnapshot,
    pub map_id: u32,
    pub player_mps: atfarm_contracts::MpsCoord,
    pub context: atfarm_contracts::ClientContextTarget,
    pub learned: Vec<LearnedSkillSnapshot>,
    pub left_skill: Option<u16>,
    pub right_skill: Option<u16>,
}

impl CombatFrame {
    /// Discovery is only a candidate list. Publish identities and values from
    /// this transaction, including verified HP=0, without retaining stale rows.
    pub fn reconcile_monsters(&self, monsters: &mut Vec<atfarm_contracts::MonsterSnapshot>) {
        monsters.retain_mut(|mob| {
            let Some(target) = self.ram.targets.iter().find(|target|
                target.dw_id == mob.npc_id && target.npc_index == mob.npc_index) else {
                return false;
            };
            mob.map_id = target.map_id;
            mob.hp = target.hp;
            mob.hp_max = target.hp_max;
            mob.pos_x = target.mps.map_cell().x_map;
            mob.pos_y = target.mps.map_cell().y_map;
            true
        });
    }
}

pub async fn read_frame(
    reader: &RamReader<'_>, roots: &super::roots::Roots,
    candidates: &[(u32, i32)],
    cached: &[atfarm_contracts::game_state::CombatSkillSnapshot],
) -> Option<CombatFrame> {
    for attempt in 0..2 {
        if let Some(frame) = read_frame_once(reader, roots, candidates, cached).await {
            let normal_ready = frame.ram.skills.iter().any(|s|Some(s.skill_id)==frame.ram.normal_skill_id
                && s.level>0 && s.style==0 && s.radius_mps>0);
            if (frame.ram.targets.len() == candidates.len() && normal_ready) || attempt == 1 {
                return Some(frame);
            }
        }
        if reader.lost_pid().is_some() { break; }
    }
    None
}

async fn read_frame_once(
    reader: &RamReader<'_>, roots: &super::roots::Roots,
    candidates: &[(u32, i32)],
    cached: &[atfarm_contracts::game_state::CombatSkillSnapshot],
) -> Option<CombatFrame> {
    use atfarm_contracts::{MpsCoord, game_state::CombatTargetSnapshot};
    if candidates.len() > roots.npc_capacity { return None; }
    let mut guards = vec![(roots.self_npc + 4, 16), (roots.player + 0x430C, 20)];
    for &(_, index) in candidates {
        if index < 0 || index as usize >= roots.npc_capacity { return None; }
        guards.push((roots.npc_table + index as u64 * 4, 4));
    }
    let before = reader.batch(&guards).await.ok()?;
    let identity = before.first()?.as_ref()?;
    let map_id = u32_at(identity, 8).filter(|id| *id > 0)?;
    let subworld = i32_at(identity, 12)?;
    let mut payload = vec![
        (roots.self_npc + 0x323C, 8),
        (roots.self_npc + SKILL_LIST_OFFSET + 0x34 + 12, SLOT_COUNT * 12),
        (roots.self_npc + 0xA88, 8),
        (roots.self_npc + 0xC4, 4),
        (roots.self_npc + 0x6E20, 2),
    ];
    // State is bracketed with identity/bindings so map entry cannot publish an
    // old combat permission alongside fresh target positions.
    let state_guard_index = guards.len();
    guards.push((roots.self_npc + 0x6F6C, 4));
    let state_before = reader.read(roots.self_npc + 0x6F6C,4).await?;
    let mut slots = Vec::new();
    for (i, &identity) in candidates.iter().enumerate() {
        let pointer = before.get(i+2)?.as_ref()?;
        if u32_at(pointer, 0)? == 0 { continue; }
        slots.push((identity, ptr_at(pointer, 0)?));
    }
    for &(_,npc) in &slots {
        payload.extend([(npc + 4, 0xD4), (npc + 0x290, 8), (npc + 0x323C, 8)]);
        guards.extend([(npc + 4, 16), (npc + 0xD4, 4)]);
    }
    let rows = reader.batch(&payload).await.ok()?;
    let learned = parse(rows.get(1)?.as_ref()?)?;
    let mut ram = read_combat(reader, roots, &learned, cached).await?;
    let after = reader.batch(&guards).await.ok()?;
    if before != after[..before.len()] || before.iter().any(Option::is_none)
        || after.get(state_guard_index)?.as_ref()? != &state_before { return None; }
    ram.right_target_moves_only = u32_at(&state_before,0).map(|v|v&8!=0);
    let xy = rows.first()?.as_ref()?;
    let player_mps = MpsCoord { x: i32_at(xy, 0)?, y: i32_at(xy, 4)? };
    let context = rows.get(2)?.as_ref()?;
    for (i, &((id, index),_)) in slots.iter().enumerate() {
        let header = rows.get(5 + i*3)?.as_ref()?;
        let identity_after = after.get(state_guard_index + 1 + i*2)?.as_ref()?;
        let kind_after = after.get(state_guard_index + 2 + i*2)?.as_ref()?;
        if header.get(..16)? != identity_after || header.get(0xD0..0xD4)? != kind_after {
            return None;
        }
        // Omit positively invalid identities. Unreadable payload instead retries
        // the frame, so it cannot masquerade as despawn/death in the planner.
        if u32_at(header, 0) != Some(id) || u32_at(header, 8) != Some(map_id)
            || i32_at(header, 12) != Some(subworld)
            || i32_at(header, 0xD0) != Some(0) { continue; }
        let hp = rows.get(6 + i*3)?.as_ref()?;
        let xy = rows.get(7 + i*3)?.as_ref()?;
        let (hp, hp_max) = (i32_at(hp,4)?, i32_at(hp,0)?);
        if hp < 0 || hp_max <= 0 || hp > hp_max { return None; }
        ram.targets.push(CombatTargetSnapshot { dw_id:id, npc_index:index, map_id,
            mps:MpsCoord { x:i32_at(xy,0)?, y:i32_at(xy,4)? },
            hp, hp_max });
    }
    let (left_skill, right_skill) = parse_active_bindings(&before.get(1)?.as_ref()?[4..]);
    ram.doing = rows.get(3)?.as_ref().and_then(|b| i32_at(b,0));
    ram.current_skill_id = rows.get(4)?.as_ref().and_then(|b|
        Some(u16::from_le_bytes(b.as_slice().try_into().ok()?)));
    ram.coherent = true;
    ram.target_id = u32_at(context,0).filter(|id|*id>0);
    ram.target_mps = ram.targets.iter().find(|t|Some(t.dw_id)==ram.target_id).map(|t|t.mps);
    Some(CombatFrame { ram, map_id, player_mps, learned, left_skill, right_skill,
        context:atfarm_contracts::ClientContextTarget { dw_id:u32_at(context,0)?,
            npc_index:i32_at(context,4)?, server_ack_verified:false } })
}

