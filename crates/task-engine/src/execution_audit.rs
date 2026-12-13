//! Runtime observations, scoped to one engine session. A dispatch is not a verified effect.
use atfarm_contracts::{game_state::QuestExecutionAudit, QuestAction, WorldSnapshot};

pub fn observe_dispatch(
    audit: &mut QuestExecutionAudit,
    snapshot: &WorldSnapshot,
    action: &QuestAction,
    success: bool,
) {
    if !success {
        audit.action_failures = audit.action_failures.saturating_add(1);
        return;
    }
    audit.last_action_at_ms = Some(snapshot.captured_at_ms);
    audit.last_action = Some(
        match action {
            QuestAction::NativeInteractNpc { npc_id, .. } => {
                audit.last_interact_npc_id = Some(*npc_id);
                audit.last_interact_map_id = snapshot.map_id;
                audit.last_interact_npc_name = snapshot.nearby_npcs.iter()
                    .find(|npc| npc.dw_id == *npc_id).map(|npc| npc.name.clone());
                "interact_npc"
            }
            QuestAction::NativePickupObj { .. } | QuestAction::NativePickupBurst { .. } => {
                audit.loot_actions_dispatched += 1;
                if crate::missions::kht2::common::loot_collector::snapshot_blocks_loot(snapshot) {
                    audit.premature_loot_before_kill += 1;
                }
                "pickup"
            }
            QuestAction::NativeCreateTeam
            | QuestAction::NativeInviteTeam { .. }
            | QuestAction::NativeApplyJoinTeam { .. }
            | QuestAction::NativeLeaveTeam => {
                audit.party_actions_dispatched += 1;
                "party"
            }
            QuestAction::NativeAttackBurst { .. } | QuestAction::NativeBasicAttack => {
                audit.combat_actions_dispatched += 1;
                "attack"
            }
            QuestAction::NativeSelectNpc { .. } => "select_target",
            QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. }
            | QuestAction::NativeNavigateToMps { .. } => {
                audit.walk_actions_dispatched += 1;
                crate::missions::kht2::common::world_navigator::observe_walk_dispatch(snapshot, action);
                "walk"
            }
            _ => "other",
        }
        .to_string(),
    );
}
