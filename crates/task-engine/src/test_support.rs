//! Explicit clear-RAM fixtures for legacy route/combat scenarios that predate terrain input.
//! These are synthetic inputs, never live evidence and never used by production.
use atfarm_contracts::*;

pub fn snapshot(pid: u32, base: u64, verified: bool, captured_at_ms: u64) -> WorldSnapshot {
    let mut snapshot = WorldSnapshot::empty(pid, base, verified, captured_at_ms);
    snapshot.entities_read_ok = Some(true);
    snapshot.integrity_ok = verified;
    // Legacy fixtures reuse PIDs; namespace them by test to isolate session-owned trackers.
    snapshot.device_id = std::thread::current().name().unwrap_or("fixture").to_string();
    snapshot
}

/// Explicit synthetic acceptance evidence for legacy scheduler/navigation tests.
pub fn allow_sumon_acceptance(snapshot: &mut WorldSnapshot) {
    snapshot.sumon_daily_completed.get_or_insert(0);
    snapshot.sumon_daily_accepted = snapshot.sumon_daily_completed;
    snapshot.sumon_server_day = Some("fixture-server-day".into());
}

pub fn with_clear_terrain(snapshot: &WorldSnapshot) -> WorldSnapshot {
    let mut snapshot = snapshot.clone();
    let (Some(map_id), Some(x), Some(y)) = (snapshot.map_id, snapshot.pos_x, snapshot.pos_y) else { return snapshot; };
    if snapshot.position_mps.is_none() {
        snapshot.position_mps = MapCellCoord { x_map:x, y_map:y }.mps();
    }
    if snapshot.terrain.is_some() { return snapshot; }
    let rx = x / 2;
    let ry = y / 2;
    let mut regions = Vec::new();
    for dx in -3..=3 {
        for dy in -3..=3 {
            let (rx, ry) = (rx+dx, ry+dy);
            regions.push(TerrainRegion { rx, ry, region_ptr: 0x400000,
                origin_mps: MpsCoord { x: rx*512, y: ry*1024 },
                provenance: TerrainProvenance::RamLive, words: vec![0; 512],
                occupancy_first: Some(vec![0; 512]), occupancy_second: Some(vec![0; 512]) });
        }
    }
    snapshot.terrain = Some(TerrainSnapshot { map_id, center_rx: rx, center_ry: ry, regions, consistent: true });
    snapshot
}

/// Legacy intent tests now verify a bounded, safe step toward their original
/// destination, which can lie beyond the real 7x7 loaded terrain window.
pub fn walk_point(snapshot: &WorldSnapshot, plan: &crate::plugins::StepPlan) -> MpsCoord {
    if let crate::plugins::StepPlan::Execute(QuestAction::NativeNavigateToMps { map_id, x_mps, y_mps }) = plan {
        let point = MpsCoord { x: *x_mps, y: *y_mps };
        crate::game_api::nav::validate_engine_destination(
            &with_clear_terrain(snapshot), *map_id, point).unwrap();
        return point;
    }
    let point = match plan {
        crate::plugins::StepPlan::Execute(QuestAction::NativeWalkTo { x_map,y_map }) =>
            MapCellCoord { x_map:*x_map,y_map:*y_map }.mps().unwrap(),
        crate::plugins::StepPlan::Execute(QuestAction::NativeWalkToMps { x_mps,y_mps }) =>
            MpsCoord { x:*x_mps,y:*y_mps },
        other => panic!("Expected a checked native terrain step, got {other:?}"),
    };
    let s = with_clear_terrain(snapshot);
    let from = s.position_mps.unwrap();
    assert_ne!(point,from);
    assert!(crate::core::terrain::is_navigation_segment_clear(s.terrain.as_ref().unwrap(),from,point));
    let dx = (i64::from(point.x)-i64::from(from.x)).abs();
    let dy = (i64::from(point.y)-i64::from(from.y)).abs();
    assert!(dx.max(dy) <= i64::from(crate::core::terrain::WALK_LOOKAHEAD_MPS));
    point
}

pub fn assert_walk_towards(snapshot: &WorldSnapshot, plan: &crate::plugins::StepPlan, x: i32,y: i32) {
    let point = walk_point(snapshot,plan);
    let from = with_clear_terrain(snapshot).position_mps.unwrap();
    let target = MapCellCoord { x_map:x,y_map:y }.mps().unwrap();
    let distance = |p:MpsCoord| (i128::from(p.x)-i128::from(target.x)).pow(2)
        +(i128::from(p.y)-i128::from(target.y)).pow(2);
    if from != target { assert!(distance(point) < distance(from), "{point:?} must approach {target:?}"); }
}

pub fn assert_nav_walk_towards(
    snapshot: &WorldSnapshot, plan: &crate::missions::kht2::common::world_navigator::NavOutcome, x:i32,y:i32,
) {
    let crate::missions::kht2::common::world_navigator::NavOutcome::Plan(plan) = plan else { panic!("{plan:?}"); };
    assert_walk_towards(snapshot,plan,x,y);
}
