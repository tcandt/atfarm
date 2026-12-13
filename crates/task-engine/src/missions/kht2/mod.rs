//! ============================================================================
//! MODULE NHIỆM VỤ : Bộ nạp chung cho profile Kiếm Hiệp Tình 2 Mobile (KHT2M)
//! FILE            : crates/task-engine/src/missions/kht2/mod.rs
//! MỐC CẤP ĐỘ      : Lv 1 .. Lv 73+ (Chính tuyến, 10 Môn phái, Nhiệm vụ phụ)
//! MISSION IDS     : Hợp nhất từ `main_quest`, `sect_join`, `side_quest`
//! RAM ANCHORS     : libMyGame.so (SHA-256 verified) + pointer_chains động
//! ĐIỀU KIỆN VÀO   : Profile `kht2` đã attach thành công
//! ĐIỀU KIỆN XONG  : Hoàn tất các chặng đã chọn theo `InstanceProfile`
//! ĐIỂM LƯU Ý / FIX:
//!   - [2026-12-03] Khung Stage 4A + định tuyến sẵn 10 môn phái (Stage 4B) & NV phụ (Stage 4C).
//!
//! ============================================================================

pub mod auth;
pub mod common;
pub mod main_quest;
pub mod sect_join;
pub mod sect_quest;
pub mod side_quest;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::StepPlan;
    use atfarm_contracts::{
        ActiveMission, InstanceProfile, InstanceUtilityConfig, QuestAction, ScreenState,
        DIALOG_ID_MSGSEL_BASE,
    };
    use std::collections::HashSet;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
    }

    fn mk_profile(device_id: &str, ld_index: u32, display_name: &str) -> InstanceProfile {
        InstanceProfile {
            schema_version: InstanceProfile::CURRENT_SCHEMA_VERSION,
            app_id: "kht2".to_string(),
            device_id: device_id.to_string(),
            ld_index,
            display_name: display_name.to_string(),
            enabled: true,
            tasks: vec![],
            extensions: serde_json::json!({}),
        }
    }

    #[test]
    fn u31_modular_main_quest_stages_load_cleanly_without_duplicate_mission_ids() {
        let s1 = main_quest::stage_01_lv01_to_lv05::mission_ids();
        let s2 = main_quest::stage_02_lv05_to_lv10::mission_ids();
        assert!(!s1.is_empty());
        assert!(!s2.is_empty());

        let all = main_quest::all_stage4a_mission_ids();
        let unique: HashSet<u32> = all.iter().copied().collect();
        assert_eq!(
            all.len(),
            unique.len(),
            "Stage 01 & Stage 02 must never share duplicate mission_ids"
        );

        let root = repo_root();
        for rel in [
            "profiles/kht2/data/main-quest/lv01_to_lv05.json",
            "profiles/kht2/data/main-quest/lv05_to_lv10.json",
        ] {
            let raw = std::fs::read_to_string(root.join(rel)).unwrap();
            let cat: main_quest::MainQuestStageCatalog = serde_json::from_str(&raw).unwrap();
            assert!(!cat.milestones.is_empty(), "{rel} must contain milestones");
            // Ensure zero fake placeholder 1001..1010 milestones remain
            assert!(
                cat.milestones
                    .iter()
                    .all(|m| !(1001..=1010).contains(&m.mission_id) && m.verified),
                "{rel} must contain only verified real KHT2M milestones"
            );
        }

        let profile = mk_profile("ld-1", 1, "LDPlayer-1");
        let mut snap = crate::test_support::snapshot(1000, 0xCA00_0000, true, 1000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(2);
        snap.active_missions.push(ActiveMission {
            mission_id: 577,
            step_id: Some(2),
            progress_current: 0,
            progress_target: 1,
            hyperlink_payload: Some("npc:chu_tiem_nam_phuc".to_string()),
        });
        assert_eq!(
            main_quest::dispatch_main_quest_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
                mission_id: 577,
                payload: "npc:chu_tiem_nam_phuc".to_string(),
            })
        );

        snap.level = Some(7);
        snap.active_missions[0].mission_id = 588;
        snap.active_missions[0].progress_target = 5;
        assert_eq!(
            main_quest::dispatch_main_quest_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
                mission_id: 588,
                payload: "npc:chu_tiem_nam_phuc".to_string(),
            })
        );

        // Fail-Closed check: plan_idle_or_resume must reject unknown dialog_id 9999 (0 blind clicks!)
        let mut idle_snap = crate::test_support::snapshot(1000, 0xCA00_0000, true, 1000);
        idle_snap.screen = ScreenState::InGame;
        idle_snap.level = Some(4);
        idle_snap.active_dialog_id = Some(9999);
        assert!(matches!(
            main_quest::stage_01_lv01_to_lv05::plan_idle_or_resume(&crate::test_support::with_clear_terrain(&idle_snap)),
            StepPlan::EscalateUnknown { .. }
        ));
        idle_snap.level = Some(7);
        assert!(matches!(
            main_quest::stage_02_lv05_to_lv10::plan_idle_or_resume(&crate::test_support::with_clear_terrain(&idle_snap)),
            StepPlan::EscalateUnknown { .. }
        ));
    }

    #[test]
    fn u32_sect_registry_covers_all_10_sects_and_21_branches_with_fail_closed_missing_config() {
        let sects = sect_join::all_sects();
        assert_eq!(sects.len(), 10, "Must register all 10 KHT2M sects");
        // 2 sects with 3 branches (Thieu Lam, Minh Giao) + 8 sects with 2 branches = 22 total branches
        assert_eq!(
            sect_join::total_branch_count(),
            22,
            "Must register all 22 KHT2M branches from registry.json"
        );

        let mut snap = crate::test_support::snapshot(1000, 0xCA00_0000, true, 1000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(10);

        let unconfigured = mk_profile("ld-0", 0, "LDPlayer");
        match sect_join::dispatch_sect_join(&crate::test_support::with_clear_terrain(&snap), &unconfigured) {
            sect_join::SectRouteOutcome::BlockedConfigMissing { message } => {
                assert!(message.contains("sect_id"));
            }
            other => panic!("Expected BlockedConfigMissing, got {other:?}"),
        }

        for spec in &sects {
            for &(branch_key, _, branch_id) in spec.branches {
                let mut prof = mk_profile("ld-1", 1, "LDPlayer-1");
                prof.extensions = serde_json::json!({
                    "character_build": {
                        "faction_side": "tong",
                        "sect_id": spec.sect_key,
                        "branch_id": branch_key
                    }
                });

                snap.sect_id = None;
                snap.branch_id = None;
                match sect_join::dispatch_sect_join(&crate::test_support::with_clear_terrain(&snap), &prof) {
                    sect_join::SectRouteOutcome::Plan(StepPlan::Execute(
                        QuestAction::TriggerQuestHyperlink { payload, .. },
                    )) => {
                        assert!(
                            payload.contains(spec.sect_key) && payload.contains(branch_key),
                            "Payload '{payload}' must match {}/{branch_key}",
                            spec.sect_key
                        );
                    }
                    other => panic!("Expected Plan for {branch_key}, got {other:?}"),
                }

                snap.sect_id = Some(spec.sect_id);
                snap.branch_id = Some(branch_id);
                assert_eq!(
                    sect_join::dispatch_sect_join(&crate::test_support::with_clear_terrain(&snap), &prof),
                    sect_join::SectRouteOutcome::AlreadyJoined
                );
            }
        }
    }

    #[test]
    fn u33_side_quest_runner_loads_catalog_and_isolates_skipped_quests() {
        let catalog_path = repo_root().join("profiles/kht2/data/side-quest/nv-phu-list.json");
        let catalog =
            side_quest::side_quest_runner::load_side_quest_catalog(&catalog_path).unwrap();
        assert_eq!(catalog.len(), 20);

        let mut snap = crate::test_support::snapshot(1000, 0xCA00_0000, true, 1000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(10);
        snap.completed_mission_ids.insert(catalog[0].mission_id);
        let mut skipped = HashSet::new();
        skipped.insert(catalog[1].mission_id);

        match side_quest::side_quest_runner::plan_next_side_quest(&crate::test_support::with_clear_terrain(&snap), &catalog, &skipped) {
            StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
                mission_id,
                payload,
            }) => {
                assert_eq!(mission_id, catalog[2].mission_id);
                assert!(payload.contains(&catalog[2].id));
            }
            other => panic!("Expected Execute for 3rd side quest, got {other:?}"),
        }
    }

    #[test]
    fn u36_static_check_zero_ocr_or_opencv_in_runtime_manifests() {
        let root = repo_root();
        let forbidden = [
            "opencv",
            "tesseract",
            "paddleocr",
            "easyocr",
            "leptess",
            "ocrs",
        ];

        for rel in [
            "Cargo.toml",
            "crates/contracts/Cargo.toml",
            "crates/runtime/Cargo.toml",
            "crates/task-engine/Cargo.toml",
            "apps/desktop/src-tauri/Cargo.toml",
            "apps/desktop/package.json",
        ] {
            let content = std::fs::read_to_string(root.join(rel))
                .unwrap_or_else(|e| panic!("Missing {rel}: {e}"))
                .to_ascii_lowercase();
            for banned in forbidden {
                assert!(
                    !content.contains(banned),
                    "Forbidden OCR/OpenCV dependency '{banned}' detected in {rel}!"
                );
            }
        }
    }

    #[test]
    fn u37_core_ram_ktask_probe_evaluates_not_started_in_progress_done_with_empty_ui_missions() {
        use crate::missions::kht2::common::ktask_probe::{
            evaluate_main_newbie_from_core_ram, KTaskQuestState, QuestsCatalogKb,
            KTASK_MAIN_NEWBIE_VAR_ID,
        };
        use crate::plugins::{MainQuestPlugin, ProbeResult, QuestPlugin};

        let plugin = MainQuestPlugin::new();
        let profile = mk_profile("ld-1", 1, "LDPlayer-1");

        // 1. Verify KB quests_catalog.json resolves KTask[1]=11 -> step 11 (Lv 6 Dã Tẩu)
        let kb = QuestsCatalogKb::load_from_path(
            &repo_root().join("profiles/kht2/kb/quests_catalog.json"),
        );
        let (chain, step) = kb
            .resolve_step(KTASK_MAIN_NEWBIE_VAR_ID, 11)
            .expect("quests_catalog.json must map KTask[1]=11 to step 11");
        assert_eq!(chain.ui_task_id, 1000002);
        assert_eq!(step.step, 11);
        assert_eq!(step.required_level, Some(6));

        // 2. NOT_STARTED with active_missions = [] (Quest UI completely CLOSED)
        let mut snap = crate::test_support::snapshot(3470, 0xCA00_0000, true, 1000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(1);
        snap.active_missions.clear();
        snap.ktask_vars.insert(704, 1); // other system var present, KTask[1] absent (=0)
        assert_eq!(
            evaluate_main_newbie_from_core_ram(&crate::test_support::with_clear_terrain(&snap)),
            KTaskQuestState::NotStarted
        );
        assert_eq!(
            plugin.probe_progress(&crate::test_support::with_clear_terrain(&snap), &profile),
            ProbeResult::ReadyToStart
        );

        // 3. IN_PROGRESS (KTask[1] = 11) with active_missions = [] (Quest UI CLOSED)
        snap.ktask_vars.insert(KTASK_MAIN_NEWBIE_VAR_ID, 11);
        assert_eq!(
            evaluate_main_newbie_from_core_ram(&crate::test_support::with_clear_terrain(&snap)),
            KTaskQuestState::InProgress {
                step: 11,
                ktask_value: 11
            }
        );
        assert_eq!(
            plugin.probe_progress(&crate::test_support::with_clear_terrain(&snap), &profile),
            ProbeResult::InProgress {
                step_label: "KTask[1]=11 (step 11)".to_string()
            }
        );

        // 4. DONE (KTask[1] = 25) with active_missions = [] (Quest UI CLOSED)
        snap.ktask_vars.insert(KTASK_MAIN_NEWBIE_VAR_ID, 25);
        assert_eq!(
            evaluate_main_newbie_from_core_ram(&crate::test_support::with_clear_terrain(&snap)),
            KTaskQuestState::Done { ktask_value: 25 }
        );
        assert_eq!(
            plugin.probe_progress(&crate::test_support::with_clear_terrain(&snap), &profile),
            ProbeResult::AlreadyDone
        );
    }

    #[tokio::test]
    async fn u38_zero_ui_levelup_and_per_account_stat_allocation_zero_status_tab_actions() {
        use crate::action_driver::{AdbActionDriver, DeviceActionDriver};
        use crate::missions::kht2::common::native_bridge::{
            verify_native_op_effect, MockNativeGameApiBridge, NativeOpRequest, UOPER_ALLOCATE_STAT,
            UOPER_LEVEL_UP,
        };
        use crate::missions::kht2::common::stat_levelup::{
            format_zero_ui_levelup_log, match_levelup_confirm_dialog, plan_levelup_if_ready,
            plan_stat_allocation_if_needed, CONFIRM_LEVELUP_OPTION_TEXT,
        };
        use atfarm_contracts::DIALOG_ID_MSGSEL_BASE;
        use std::sync::Arc;

        // Independent per-account settings: ld-0 vs ld-1
        let mut prof_ld0 = mk_profile("ld-0", 0, "LDPlayer");
        prof_ld0.extensions = serde_json::json!({
            "auto_level_up": false,
            "auto_allocate_stats": true,
            "stat_allocation_plan": { "strength": 0, "agility": 0, "energy": 4, "vitality": 1, "dexterity": 0 }
        });
        let mut prof_ld1 = mk_profile("ld-1", 1, "LDPlayer-1");
        prof_ld1.extensions = serde_json::json!({
            "auto_level_up": true,
            "auto_allocate_stats": true,
            "stat_allocation_plan": { "strength": 3, "agility": 0, "energy": 0, "vitality": 2, "dexterity": 0 }
        });

        let mut snap = crate::test_support::snapshot(3470, 0xCADD_6000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(7);
        snap.exp = Some(520);
        snap.exp_next_level = Some(500);
        snap.stat_points_free = Some(10);

        // 1. ld-0 has auto_level_up=false -> must NOT emit level-up
        assert!(plan_levelup_if_ready(&crate::test_support::with_clear_terrain(&snap), &prof_ld0, 10).is_none());

        // 2. ld-1 has auto_level_up=true -> emits NativeLevelUp directly (0 Character tab actions!)
        let lv_step = plan_levelup_if_ready(&crate::test_support::with_clear_terrain(&snap), &prof_ld1, 10).expect("ld-1 must level up");
        assert_eq!(lv_step, StepPlan::Execute(QuestAction::NativeLevelUp));

        // 3. Exact KUiMsgSel+0x2088 == "Xác nhận tăng cấp" matching (no blind click on mismatch)
        let mut confirm_snap = snap.clone();
        confirm_snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        confirm_snap.dialog_options = vec![
            "Hủy bỏ".to_string(),
            CONFIRM_LEVELUP_OPTION_TEXT.to_string(),
        ];
        assert_eq!(
            match_levelup_confirm_dialog(&crate::test_support::with_clear_terrain(&confirm_snap)),
            Some(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 1,
            }))
        );
        let mut wrong_dlg = confirm_snap.clone();
        wrong_dlg.dialog_options = vec!["Thoát".to_string()];
        assert!(match_levelup_confirm_dialog(&crate::test_support::with_clear_terrain(&wrong_dlg)).is_none());

        // 4. Per-account stat allocation isolation: ld-0 gets 8 energy + 2 vitality; ld-1 gets 6 strength + 4 vitality
        assert_eq!(
            plan_stat_allocation_if_needed(&crate::test_support::with_clear_terrain(&snap), &prof_ld0),
            Some(StepPlan::Execute(QuestAction::NativeAllocateStat {
                strength: 0,
                agility: 0,
                energy: 8,
                vitality: 2,
                dexterity: 0,
            }))
        );
        let stat_ld1 = plan_stat_allocation_if_needed(&crate::test_support::with_clear_terrain(&snap), &prof_ld1).unwrap();
        assert_eq!(
            stat_ld1,
            StepPlan::Execute(QuestAction::NativeAllocateStat {
                strength: 6,
                agility: 0,
                energy: 0,
                vitality: 4,
                dexterity: 0,
            })
        );

        // 5. Execute via AdbActionDriver backed by MockNativeGameApiBridge -> 0 ADB taps, pure native opcodes!
        let mock_bridge = Arc::new(MockNativeGameApiBridge::new());
        let driver = AdbActionDriver::new("nonexistent-adb-proves-zero-adb-taps")
            .with_native_bridge(mock_bridge.clone());
        driver
            .execute_action("emulator-5556", &QuestAction::NativeLevelUp)
            .await
            .expect("NativeLevelUp must not invoke ADB UI tap");
        if let StepPlan::Execute(act) = stat_ld1 {
            driver
                .execute_action("emulator-5556", &act)
                .await
                .expect("NativeAllocateStat must not invoke ADB UI tap");
        }
        let calls = mock_bridge.recorded_calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].1.expected_uoper(), UOPER_LEVEL_UP);
        assert_eq!(calls[1].1.expected_uoper(), UOPER_ALLOCATE_STAT);
        assert_eq!(
            calls[1].1,
            NativeOpRequest::NativeAllocateStatBatch {
                deltas: [6, 0, 0, 4, 0]
            }
        );

        // 6. RAM post-verification & INFO log format
        let mut after = snap.clone();
        after.level = Some(8);
        after.stat_points_free = Some(0);
        assert!(verify_native_op_effect(
            &crate::test_support::with_clear_terrain(&snap),
            &crate::test_support::with_clear_terrain(&after),
            &NativeOpRequest::NativeLevelUp
        ));
        assert!(verify_native_op_effect(
            &crate::test_support::with_clear_terrain(&snap),
            &crate::test_support::with_clear_terrain(&after),
            &NativeOpRequest::NativeAllocateStatBatch {
                deltas: [6, 0, 0, 4, 0]
            }
        ));
        assert_eq!(
            format_zero_ui_levelup_log(8),
            "Đã tăng cấp tự động lên Lv.8 (Zero-UI)"
        );
    }

    #[test]
    fn u39_social_party_zero_click_filters_kind5_rotates_on_timeout_and_returns_to_datau() {
        use crate::missions::kht2::common::social_party::{
            filter_and_rank_candidates, SocialPartyCoordinator, SocialPartyDecision,
            WAVE_ACTION_SPACING_MS,
        };
        use atfarm_contracts::NearbyPlayerSnapshot;
        use std::collections::HashMap;

        let mut snap = crate::test_support::snapshot(3470, 0xCADD_6000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.role_name = Some("AutoTinhVippro".to_string());
        snap.self_npc_id = Some(0x0086_AE7B);
        snap.map_id = Some(100);
        snap.pos_x = Some(180);
        snap.pos_y = Some(175);
        snap.ktask_vars.insert(1, 15);
        snap.nearby_players = vec![
            // Self -> MUST be excluded
            NearbyPlayerSnapshot {
                npc_id: 0x0086_AE7B,
                npc_index: 1,
                name: "AutoTinhVippro".to_string(),
                map_id: 100,
                level: 7,
                pos_x: 180,
                pos_y: 175,
                in_team: false,
                refuse_team: false,
                pk_mode: Some(atfarm_contracts::PkMode::LuyenCong),
            },
            // Closer but refuses team -> MUST be excluded
            NearbyPlayerSnapshot {
                npc_id: 203,
                npc_index: 10,
                name: "RefuseGuy".to_string(),
                map_id: 100,
                level: 40,
                pos_x: 180,
                pos_y: 175,
                in_team: false,
                refuse_team: true,
                pk_mode: Some(atfarm_contracts::PkMode::LuyenCong),
            },
            // Other map -> MUST be excluded
            NearbyPlayerSnapshot {
                npc_id: 204,
                npc_index: 11,
                name: "OtherMapGuy".to_string(),
                map_id: 200,
                level: 40,
                pos_x: 180,
                pos_y: 175,
                in_team: false,
                refuse_team: false,
                pk_mode: Some(atfarm_contracts::PkMode::LuyenCong),
            },
            // Far candidate #2
            NearbyPlayerSnapshot {
                npc_id: 202,
                npc_index: 35,
                name: "PlayerFar".to_string(),
                map_id: 100,
                level: 45,
                pos_x: 190,
                pos_y: 175,
                in_team: false,
                refuse_team: false,
                pk_mode: Some(atfarm_contracts::PkMode::LuyenCong),
            },
            // Nearest valid candidate #1
            NearbyPlayerSnapshot {
                npc_id: 201,
                npc_index: 22,
                name: "PlayerNear".to_string(),
                map_id: 100,
                level: 45,
                pos_x: 181,
                pos_y: 175,
                in_team: false,
                refuse_team: false,
                pk_mode: Some(atfarm_contracts::PkMode::LuyenCong),
            },
        ];

        // 1. Verify filtering & nearest-first ranking
        let ranked = filter_and_rank_candidates(&crate::test_support::with_clear_terrain(&snap), 100_000, &HashMap::new());
        let ids: Vec<u32> = ranked.iter().map(|p| p.npc_id).collect();
        assert_eq!(ids, vec![201, 202]);

        let coord = SocialPartyCoordinator::new();

        // 2. No existing teams in area -> switches to Priority 2: NativeCreateTeam first
        assert_eq!(
            coord.plan_step(&crate::test_support::with_clear_terrain(&snap), 100_000),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeCreateTeam))
        );

        // 3. Once in team (1 member) -> Wave fires NativeInviteTeam + NativeAddFriend for 201, then 202 without waiting 9s
        snap.is_in_team = true;
        snap.team_member_count = 1;
        assert_eq!(
            coord.plan_step(&crate::test_support::with_clear_terrain(&snap), 101_000),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeInviteTeam {
                npc_id: 201,
                npc_index: 22,
                name: "PlayerNear".to_string(),
            }))
        );
        assert_eq!(
            coord.plan_step(&crate::test_support::with_clear_terrain(&snap), 101_000 + WAVE_ACTION_SPACING_MS),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeAddFriend {
                npc_id: 201,
                npc_index: 22,
                name: "PlayerNear".to_string(),
            }))
        );
        assert_eq!(
            coord.plan_step(&crate::test_support::with_clear_terrain(&snap), 101_000 + WAVE_ACTION_SPACING_MS * 2),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeInviteTeam {
                npc_id: 202,
                npc_index: 35,
                name: "PlayerFar".to_string(),
            }))
        );
        assert_eq!(
            coord.plan_step(&crate::test_support::with_clear_terrain(&snap), 101_000 + WAVE_ACTION_SPACING_MS * 3),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeAddFriend {
                npc_id: 202,
                npc_index: 35,
                name: "PlayerFar".to_string(),
            }))
        );

        // 4. After wave completes -> short WaitObserving (3s) before next wave
        assert!(matches!(
            coord.plan_step(&crate::test_support::with_clear_terrain(&snap), 101_000 + WAVE_ACTION_SPACING_MS * 4),
            SocialPartyDecision::Step(StepPlan::WaitObserving { .. })
        ));

        // 5. As soon as team_member_count >= 2 -> return immediately to Dã Tẩu!
        snap.team_member_count = 2;
        assert!(matches!(
            coord.plan_step(&crate::test_support::with_clear_terrain(&snap), 103_000),
            SocialPartyDecision::ReadyToReturnToDaTau { .. }
        ));
    }

    #[test]
    fn u40_social_party_v2_apply_first_10_attempts_then_wave_invite_with_early_exit() {
        use crate::missions::kht2::common::social_party::{
            SocialPartyCoordinator, SocialPartyDecision, APPLY_WAIT_WINDOW_MS, MAX_APPLY_ATTEMPTS,
            WAVE_ACTION_SPACING_MS,
        };
        use atfarm_contracts::NearbyPlayerSnapshot;

        fn mk_player(
            id: u32,
            idx: i32,
            name: &str,
            dist: i32,
            in_team: bool,
        ) -> NearbyPlayerSnapshot {
            NearbyPlayerSnapshot {
                npc_id: id,
                npc_index: idx,
                name: name.to_string(),
                map_id: 100,
                level: 30,
                pos_x: 180 + dist,
                pos_y: 175,
                in_team,
                refuse_team: false,
                pk_mode: Some(atfarm_contracts::PkMode::LuyenCong),
            }
        }

        // =====================================================================
        // Scenario (a): Existing teams in area -> prioritize NativeApplyJoinTeam;
        // accepted on 3rd attempt -> immediate Early Exit to Dã Tẩu!
        // =====================================================================
        let mut snap_a = crate::test_support::snapshot(3470, 0xCADD_6000, true, 10_000);
        snap_a.screen = ScreenState::InGame;
        snap_a.role_name = Some("AutoTinhVippro".to_string());
        snap_a.self_npc_id = Some(999);
        snap_a.map_id = Some(100);
        snap_a.pos_x = Some(180);
        snap_a.pos_y = Some(175);
        snap_a.ktask_vars.insert(1, 15);
        snap_a.nearby_players = vec![
            mk_player(1001, 11, "TeamLeader1", 1, true),
            mk_player(1002, 12, "TeamLeader2", 2, true),
            mk_player(1003, 13, "TeamLeader3", 3, true),
            mk_player(1004, 14, "TeamLeader4", 4, true),
            mk_player(2001, 21, "SoloPlayer1", 1, false),
        ];

        let coord_a = SocialPartyCoordinator::new();
        let mut t = 10_000u64;
        // Attempt 1 -> TeamLeader1
        assert_eq!(
            coord_a.plan_step(&crate::test_support::with_clear_terrain(&snap_a), t),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeApplyJoinTeam {
                npc_id: 1001,
                npc_index: 11,
                name: "TeamLeader1".to_string(),
            }))
        );
        // Inside short apply wait window -> WaitObserving
        assert!(matches!(
            coord_a.plan_step(&crate::test_support::with_clear_terrain(&snap_a), t + 500),
            SocialPartyDecision::Step(StepPlan::WaitObserving { .. })
        ));
        // Attempt 2 -> TeamLeader2
        t += APPLY_WAIT_WINDOW_MS + 100;
        assert_eq!(
            coord_a.plan_step(&crate::test_support::with_clear_terrain(&snap_a), t),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeApplyJoinTeam {
                npc_id: 1002,
                npc_index: 12,
                name: "TeamLeader2".to_string(),
            }))
        );
        // Attempt 3 -> TeamLeader3
        t += APPLY_WAIT_WINDOW_MS + 100;
        assert_eq!(
            coord_a.plan_step(&crate::test_support::with_clear_terrain(&snap_a), t),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeApplyJoinTeam {
                npc_id: 1003,
                npc_index: 13,
                name: "TeamLeader3".to_string(),
            }))
        );
        assert_eq!(coord_a.apply_attempts(), 3);

        // Accepted on 3rd attempt -> Early Exit immediately (never touches TeamLeader4 or SoloPlayer1)!
        snap_a.is_in_team = true;
        snap_a.team_member_count = 2;
        assert!(matches!(
            coord_a.plan_step(&crate::test_support::with_clear_terrain(&snap_a), t + 400),
            SocialPartyDecision::ReadyToReturnToDaTau { .. }
        ));

        // =====================================================================
        // Scenario (b): 10 consecutive TEAM_APPLY rejections/no-responses ->
        // switches to NativeCreateTeam + dispatches batch/wave invites without
        // waiting for individual 30-60s expirations!
        // =====================================================================
        let mut snap_b = crate::test_support::snapshot(3470, 0xCADD_6000, true, 50_000);
        snap_b.screen = ScreenState::InGame;
        snap_b.role_name = Some("AutoTinhVippro".to_string());
        snap_b.self_npc_id = Some(999);
        snap_b.map_id = Some(100);
        snap_b.pos_x = Some(180);
        snap_b.pos_y = Some(175);
        snap_b.ktask_vars.insert(1, 15);
        snap_b.friend_count = Some(0);
        for i in 1..=12u32 {
            snap_b.nearby_players.push(mk_player(
                3000 + i,
                (10 + i) as i32,
                &format!("Leader{i}"),
                i as i32,
                true,
            ));
        }
        for i in 1..=5u32 {
            snap_b.nearby_players.push(mk_player(
                4000 + i,
                (40 + i) as i32,
                &format!("Solo{i}"),
                i as i32,
                false,
            ));
        }

        let coord_b = SocialPartyCoordinator::new();
        let mut tb = 50_000u64;
        for attempt in 1..=MAX_APPLY_ATTEMPTS {
            let dec = coord_b.plan_step(&crate::test_support::with_clear_terrain(&snap_b), tb);
            assert_eq!(
                dec,
                SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeApplyJoinTeam {
                    npc_id: 3000 + u32::from(attempt),
                    npc_index: 10 + i32::from(attempt),
                    name: format!("Leader{attempt}"),
                })),
                "Expected TEAM_APPLY attempt #{attempt}"
            );
            tb += APPLY_WAIT_WINDOW_MS + 100;
        }
        assert_eq!(coord_b.apply_attempts(), 10);

        // Next step MUST NOT send 11th TEAM_APPLY — must switch to Priority 2: NativeCreateTeam!
        assert_eq!(
            coord_b.plan_step(&crate::test_support::with_clear_terrain(&snap_b), tb),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeCreateTeam))
        );

        // Once team is created (solo), wave dispatches NativeInviteTeam + NativeAddFriend to Solo1, Solo2, Solo3, Solo4
        snap_b.is_in_team = true;
        snap_b.team_member_count = 1;
        tb += 500;
        // Solo1: Invite + AddFriend
        assert_eq!(
            coord_b.plan_step(&crate::test_support::with_clear_terrain(&snap_b), tb),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeInviteTeam {
                npc_id: 4001,
                npc_index: 41,
                name: "Solo1".to_string(),
            }))
        );
        tb += WAVE_ACTION_SPACING_MS;
        assert_eq!(
            coord_b.plan_step(&crate::test_support::with_clear_terrain(&snap_b), tb),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeAddFriend {
                npc_id: 4001,
                npc_index: 41,
                name: "Solo1".to_string(),
            }))
        );
        // Solo2: Invite + AddFriend (dispatched immediately after 300ms spacing, no 30-60s wait!)
        tb += WAVE_ACTION_SPACING_MS;
        assert_eq!(
            coord_b.plan_step(&crate::test_support::with_clear_terrain(&snap_b), tb),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeInviteTeam {
                npc_id: 4002,
                npc_index: 42,
                name: "Solo2".to_string(),
            }))
        );
        tb += WAVE_ACTION_SPACING_MS;
        assert_eq!(
            coord_b.plan_step(&crate::test_support::with_clear_terrain(&snap_b), tb),
            SocialPartyDecision::Step(StepPlan::Execute(QuestAction::NativeAddFriend {
                npc_id: 4002,
                npc_index: 42,
                name: "Solo2".to_string(),
            }))
        );

        // =====================================================================
        // Scenario (c): Candidate #2 in the wave accepts -> immediately cancel
        // remaining wave queue (Solo3, Solo4) and return to Dã Tẩu!
        // =====================================================================
        snap_b.team_member_count = 2;
        tb += WAVE_ACTION_SPACING_MS;
        assert!(matches!(
            coord_b.plan_step(&crate::test_support::with_clear_terrain(&snap_b), tb),
            SocialPartyDecision::ReadyToReturnToDaTau { .. }
        ));
    }

    #[test]
    fn u41_vodang_tucgia_demo_dispatch_steps_idempotent_already_joined_and_blocked_missing_config()
    {
        use crate::missions::kht2::sect_join::{dispatch_sect_join, vodang, SectRouteOutcome};
        use atfarm_contracts::DIALOG_ID_MSGSEL_BASE;

        let mut snap = crate::test_support::snapshot(3470, 0xCADD_6000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(10);
        snap.faction_side = Some("tong".to_string());
        snap.map_id = Some(vodang::MAP_ID_VODANG);
        snap.sect_id = Some(0);
        snap.branch_id = Some(0);

        // =====================================================================
        // (c) Profile without sect configured -> BlockedConfigMissing (0 blind clicks)
        // =====================================================================
        let missing_prof = mk_profile("ld-0", 0, "LDPlayer");
        match dispatch_sect_join(&crate::test_support::with_clear_terrain(&snap), &missing_prof) {
            SectRouteOutcome::BlockedConfigMissing { message } => {
                assert!(message.contains("sect_id"));
            }
            other => panic!("Expected BlockedConfigMissing, got {other:?}"),
        }

        // =====================================================================
        // (a) Lv 10, sect_id == 0, profile selects `vodang-tucgia` -> follows vodang.rs steps
        // =====================================================================
        let mut vd_prof = mk_profile("ld-1", 1, "LDPlayer-1");
        vd_prof.extensions = serde_json::json!({
            "character_build": {
                "faction_side": "tong",
                "sect_id": "vodang-tucgia"
            }
        });

        // Step 1: KTask[1002] == 0 in Map 312 -> talk to Tử Hạc chân nhân
        match dispatch_sect_join(&crate::test_support::with_clear_terrain(&snap), &vd_prof) {
            SectRouteOutcome::Plan(StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
                mission_id,
                payload,
            })) => {
                assert_eq!(mission_id, 2120);
                assert!(payload.contains("vodang_tucgia") && payload.contains("talk_tuhac_start"));
            }
            other => panic!("Expected vodang talk_tuhac_start plan, got {other:?}"),
        }

        // Step 2: UTF-8 KUiMsgSel at Tử Hạc chân nhân -> matches "Ta muốn gia nhập Võ Đang"
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        snap.dialog_options = vec![
            "Điều kiện nhập môn".to_string(),
            "Ta muốn gia nhập Võ Đang".to_string(),
        ];
        assert_eq!(
            dispatch_sect_join(&crate::test_support::with_clear_terrain(&snap), &vd_prof),
            SectRouteOutcome::Plan(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 1,
            }))
        );

        // Step 3: KTask[1002] == 1 Đạo Đức Kinh quiz at Trương Ngọ Dương -> solved via NpcQuizSolver
        snap.ktask_vars.insert(vodang::KTASK_VODANG_JOIN_VAR_ID, 1);
        snap.dialog_text = Some("Thượng Thiện Nhược?".to_string());
        snap.dialog_options = vec![
            "Kim".to_string(),
            "Mộc".to_string(),
            "Thủy".to_string(),
            "Hỏa".to_string(),
        ];
        assert_eq!(
            dispatch_sect_join(&crate::test_support::with_clear_terrain(&snap), &vd_prof),
            SectRouteOutcome::Plan(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 2,
            }))
        );

        // Step 4: Branch selection KUiMsgSel -> selects "Tục Gia" (option 1), never Đạo Gia
        snap.ktask_vars.insert(vodang::KTASK_VODANG_JOIN_VAR_ID, 4);
        snap.dialog_text = Some("Ngươi muốn bái nhập hệ phái nào của Võ Đang?".to_string());
        snap.dialog_options = vec![
            "Ta muốn theo hệ Đạo Gia".to_string(),
            "Ta muốn theo hệ Tục Gia".to_string(),
        ];
        assert_eq!(
            dispatch_sect_join(&crate::test_support::with_clear_terrain(&snap), &vd_prof),
            SectRouteOutcome::Plan(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 1,
            }))
        );

        // =====================================================================
        // (b) When RAM reports Võ Đang Tục Gia sect_id + branch_id -> AlreadyJoined (idempotent, 0 actions)
        // =====================================================================
        snap.active_dialog_id = None;
        snap.dialog_text = None;
        snap.dialog_options.clear();
        let tucgia_prof = vodang::load_tucgia_profile();
        assert_eq!(tucgia_prof.sect_id, Some(2));
        assert_eq!(tucgia_prof.branch_id, Some(15));
        snap.sect_id = Some(tucgia_prof.sect_id.unwrap_or(vodang::SPEC.sect_id));
        snap.branch_id = Some(tucgia_prof.branch_id.unwrap_or(15));
        assert_eq!(
            dispatch_sect_join(&crate::test_support::with_clear_terrain(&snap), &vd_prof),
            SectRouteOutcome::AlreadyJoined
        );
    }

    #[test]
    fn u42_npc_quiz_solver_shuffle_proof_seamless_transition_and_fail_closed_unknown() {
        use crate::missions::kht2::common::npc_quiz_solver::{
            normalize_quiz_text, NpcQuizSolver, QuizSolveOutcome,
        };
        use crate::plugins::{MainQuestPlugin, QuestPlugin};
        use atfarm_contracts::DIALOG_ID_MSGSEL_BASE;

        let solver = NpcQuizSolver::load_default_kht2();
        assert!(
            solver.entry_count() >= 9,
            "npc_quiz_answers.json must load verified entries"
        );
        assert_eq!(
            normalize_quiz_text("\x02\x7F\x10\x20  Thất   đại  Môn Phái "),
            "thất đại môn phái"
        );

        let profile = mk_profile("ld-1", 1, "LDPlayer-1");
        let plugin = MainQuestPlugin::new();

        // =====================================================================
        // (a) Shuffle-proof matching: same question with answer at idx 0, then idx 2
        // =====================================================================
        let mut snap = crate::test_support::snapshot(3470, 0xCADD_6000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(8);
        snap.ktask_vars.insert(1, 17);
        snap.active_missions.push(ActiveMission {
            mission_id: 593,
            step_id: Some(17),
            progress_current: 0,
            progress_target: 1,
            hyperlink_payload: None,
        });
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        snap.dialog_text = Some(
            "Giờ ta sẽ hỏi ngươi một vài vấn đề, câu hỏi 1: Hiện tại trong giới võ lâm có mấy đại phái thu nhận đệ tử?"
                .to_string(),
        );
        // Round 1: answer at index 0
        snap.dialog_options = vec![
            "Thất đại môn phái".to_string(),
            "Cửu đại môn phái".to_string(),
            "Bát đại môn phái".to_string(),
            "Tam đại môn phái".to_string(),
        ];
        assert_eq!(
            plugin.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 0,
            })
        );
        // Round 2: server shuffled answer down to index 2
        snap.dialog_options = vec![
            "Cửu đại môn phái".to_string(),
            "Bát đại môn phái".to_string(),
            "\x02\x10\x7F\x20Thất đại môn phái".to_string(),
            "Tam đại môn phái".to_string(),
        ];
        assert_eq!(
            plugin.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 2,
            })
        );

        // =====================================================================
        // (b) Seamless Q1 -> Q2 -> Q3 chain -> dialog closes & KTask[1] advances
        //     -> immediately exits quiz solver and emits next quest action!
        // =====================================================================
        // Q2
        snap.dialog_text = Some(
            "Trả lời tốt lắm! Câu hỏi tiếp theo: Kiếm pháp Võ Đang xuất thần nhập quỷ do đệ tử đạo gia hay đệ tử tục gia luyện?"
                .to_string(),
        );
        snap.dialog_options = vec![
            "Tục gia đệ tử".to_string(),
            "Đạo gia đệ tử".to_string(),
            "Cả hai đều đúng".to_string(),
        ];
        assert_eq!(
            plugin.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 1,
            })
        );
        // Q3
        snap.dialog_text = Some(
            "Khá lắm! Câu hỏi 3: Đường Môn được xem là gia tộc môn phái, vậy người phụ trách môn phái là ai?"
                .to_string(),
        );
        snap.dialog_options = vec![
            "Môn chủ".to_string(),
            "Chưởng môn".to_string(),
            "Tổng quản".to_string(),
            "Lão lão".to_string(),
        ];
        assert_eq!(
            plugin.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 3,
            })
        );
        // Dialog closes & KTask[1] advances 17 -> 18 (QID 594 Bách Hiểu Sinh)
        snap.active_dialog_id = None;
        snap.dialog_text = None;
        snap.dialog_options.clear();
        snap.ktask_vars.insert(1, 18);
        snap.active_missions[0].mission_id = 594;
        snap.active_missions[0].step_id = Some(18);
        assert_eq!(solver.solve(&crate::test_support::with_clear_terrain(&snap), true), QuizSolveOutcome::NotMsgSel);
        match plugin.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &profile) {
            StepPlan::Execute(QuestAction::TriggerQuestHyperlink { mission_id, .. }) => {
                assert_eq!(
                    mission_id, 594,
                    "Must immediately transition to next mission #594"
                );
            }
            other => panic!("Expected immediate transition to mission #594, got {other:?}"),
        }

        // =====================================================================
        // (c) Unknown question -> Fail-Closed EscalateUnknown (0 blind clicks)
        //     with full UTF-8 question text & all options in detail!
        // =====================================================================
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        snap.dialog_text =
            Some("Câu hỏi bí ẩn chưa có trong KB: Ai là bang chủ đời đầu?".to_string());
        snap.dialog_options = vec![
            "Đáp án A".to_string(),
            "Đáp án B".to_string(),
            "Đáp án C".to_string(),
        ];
        match plugin.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &profile) {
            StepPlan::EscalateUnknown {
                reason_code,
                detail,
            } => {
                assert!(reason_code.contains("UNKNOWN_NPC_QUIZ_DIALOG"));
                assert!(detail.contains("Ai là bang chủ đời đầu?"));
                assert!(detail.contains("Đáp án A"));
                assert!(detail.contains("Đáp án B"));
                assert!(detail.contains("Đáp án C"));
            }
            other => panic!("Expected EscalateUnknown on unknown quiz question, got {other:?}"),
        }
    }

    #[test]
    fn u43_vodang_ram_item_check_event_driven_speed_and_zero_tab_gear_skill() {
        use crate::missions::kht2::sect_join::vodang::{
            self, ITEM_HIEP_THIEU_KIEM, ITEM_PHAN_QUAN_BUT, ITEM_THIEU_TUU,
            KTASK_VODANG_JOIN_VAR_ID, MAP_ID_VODANG, SKILL_THAT_TINH_QUYET,
        };
        use atfarm_contracts::{BagItemSnapshot, LearnedSkillSnapshot};

        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(10);
        snap.map_id = Some(MAP_ID_VODANG);
        snap.ktask_vars.insert(KTASK_VODANG_JOIN_VAR_ID, 2);

        // (a) Old Hiệp Thiếu kiếm equipped (place == 1) without Thiêu tửu -> 1-shot Zero-Tab NativeUseItem
        snap.bag_items.push(BagItemSnapshot {
            slot: 5,
            n_idx: 5,
            place: 1,
            dw_id: 19106166,
            genre: ITEM_HIEP_THIEU_KIEM.0,
            detail: ITEM_HIEP_THIEU_KIEM.1,
            particular: ITEM_HIEP_THIEU_KIEM.2,
            count: 40,
            max_count: 40,
            ..Default::default()
        });
        assert_eq!(
            vodang::plan_join(&crate::test_support::with_clear_terrain(&snap), vodang::BRANCH_KEY_TUCGIA),
            StepPlan::Execute(QuestAction::NativeUseItem { n_idx: 5 })
        );

        // (b) Both Hiệp Thiếu kiếm (in bag, place==2) & Thiêu tửu (2,1,12) present -> skip shop bundle!
        snap.bag_items[0].place = 2;
        snap.bag_items.push(BagItemSnapshot {
            slot: 6,
            n_idx: 6,
            place: 2,
            dw_id: 19106199,
            genre: ITEM_THIEU_TUU.0,
            detail: ITEM_THIEU_TUU.1,
            particular: ITEM_THIEU_TUU.2,
            count: 1,
            max_count: 99,
            ..Default::default()
        });
        assert_eq!(
            vodang::plan_join(&crate::test_support::with_clear_terrain(&snap), vodang::BRANCH_KEY_TUCGIA),
            StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
                mission_id: 2122,
                payload: "sect:vodang:vodang_tucgia:bai_to_items_ready".to_string(),
            })
        );

        // (c) Event-driven wait <= 150ms while moving
        snap.is_moving = true;
        match vodang::plan_join(&crate::test_support::with_clear_terrain(&snap), vodang::BRANCH_KEY_TUCGIA) {
            StepPlan::WaitObserving { wait_ms, .. } => assert!(wait_ms <= 150),
            other => panic!("Expected fast event-driven wait_ms<=150, got {other:?}"),
        }
        snap.is_moving = false;

        // (d) Already joined Võ Đang Tục Gia -> auto-equip Phán Quan bút (0,9,75) & set Thất Tinh Quyết (152) Zero-Tab!
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.bag_items.push(BagItemSnapshot {
            slot: 14,
            n_idx: 14,
            place: 2,
            dw_id: 19106175,
            genre: ITEM_PHAN_QUAN_BUT.0,
            detail: ITEM_PHAN_QUAN_BUT.1,
            particular: ITEM_PHAN_QUAN_BUT.2,
            count: 70,
            max_count: 70,
            ..Default::default()
        });
        assert_eq!(
            vodang::plan_join(&crate::test_support::with_clear_terrain(&snap), vodang::BRANCH_KEY_TUCGIA),
            StepPlan::Execute(QuestAction::NativeUseItem { n_idx: 14 })
        );
        snap.bag_items.last_mut().unwrap().place = 1;
        snap.learned_skills.push(LearnedSkillSnapshot {
            skill_id: u32::from(SKILL_THAT_TINH_QUYET),
            level: 1,
        });
        assert_eq!(
            vodang::plan_join(&crate::test_support::with_clear_terrain(&snap), vodang::BRANCH_KEY_TUCGIA),
            StepPlan::Execute(QuestAction::NativeSetShortcutSkill {
                skill_id: SKILL_THAT_TINH_QUYET,
                is_right: true,
            })
        );
        snap.right_skill_id = Some(SKILL_THAT_TINH_QUYET);
        assert_eq!(
            vodang::plan_join(&crate::test_support::with_clear_terrain(&snap), vodang::BRANCH_KEY_TUCGIA),
            StepPlan::Completed
        );
    }

    #[test]
    fn u44_npc_quiz_160_entries_and_auto_relogin_recovery_contract() {
        use crate::missions::kht2::common::npc_quiz_solver::{NpcQuizSolver, QuizSolveOutcome};
        use crate::recovery::{NetworkDecision, NetworkRecoveryFlow};
        use atfarm_contracts::DIALOG_ID_MSGSEL_BASE;

        let solver = NpcQuizSolver::load_default_kht2();
        assert!(
            solver.entry_count() >= 150,
            "Expected merged static pak + live quizzes >= 150, got {}",
            solver.entry_count()
        );

        // Verify a static quiz entry merged from settings_c.pak solves shuffle-proof
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 4);
        snap.dialog_text = Some("Ai là người hướng dẫn tân thủ?".to_string());
        snap.dialog_options = vec![
            "Dị nhân".to_string(),
            "Đường Tăng".to_string(),
            "Hướng dẫn tân thủ".to_string(),
            "GM".to_string(),
        ];
        assert!(matches!(
            solver.solve(&crate::test_support::with_clear_terrain(&snap), false),
            QuizSolveOutcome::Matched {
                option_index: 2,
                ..
            }
        ));

        // Verify mid-session kick to Login/SelectServer/SelectRole triggers Relogin (max 2 attempts) then Fail-Closed
        let mut net = NetworkRecoveryFlow::new();
        assert!(matches!(
            net.handle_screen("ld-1", &ScreenState::Login).0,
            NetworkDecision::TriggerRelogin { attempt: 1, .. }
        ));
        assert!(matches!(
            net.handle_screen("ld-1", &ScreenState::SelectServer).0,
            NetworkDecision::TriggerRelogin { attempt: 2, .. }
        ));
        assert!(matches!(
            net.handle_screen("ld-1", &ScreenState::SelectRole).0,
            NetworkDecision::StopNeedsAttention { .. }
        ));
        // Duplicate login always remains immediate Fail-Closed
        assert!(matches!(
            net.handle_screen("ld-1", &ScreenState::DuplicateLoginModal)
                .0,
            NetworkDecision::StopDuplicateLogin { .. }
        ));
    }

    #[test]
    fn u45_priority_scheduler_chinh_tuyen_sumon_phu_and_lv10_to_lv70_routing() {
        use crate::plugins::{
            MainQuestPlugin, ProbeResult, QuestPlugin, SideQuestPlugin, SumonQuestPlugin,
        };
        use crate::scheduler::{default_task_priority, PriorityScheduler, ScheduleDecision};
        use atfarm_contracts::InstanceTaskToggle;
        use std::sync::Arc;

        assert_eq!(default_task_priority("nv-chinhtuyen"), 10);
        assert_eq!(default_task_priority("nv-sumon"), 20);
        assert_eq!(default_task_priority("nv-phu"), 30);

        // Unique mission IDs across full Lv 1 -> Lv 70+ chain
        let ids = main_quest::all_stage5_mission_ids();
        let uniq: HashSet<u32> = ids.iter().copied().collect();
        assert_eq!(
            ids.len(),
            uniq.len(),
            "Duplicate mission_id in stage_01..stage_05!"
        );
        assert!(ids.contains(&1000015) && ids.contains(&1000016) && ids.contains(&1000240));

        // Scheduler Level-Gate handoff prefers nv-sumon (20) before nv-phu (30)
        let mut sched = PriorityScheduler::new();
        sched.register_plugin(Arc::new(MainQuestPlugin::new()));
        sched.register_plugin(Arc::new(SumonQuestPlugin::new()));
        sched.register_plugin(Arc::new(SideQuestPlugin::new()));

        let mut profile = mk_profile("ld-1", 1, "LDPlayer-1");
        profile.tasks = vec![
            InstanceTaskToggle {
                task_id: "nv-chinhtuyen".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
            InstanceTaskToggle {
                task_id: "nv-sumon".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
            InstanceTaskToggle {
                task_id: "nv-phu".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
        ];
        // At Lv 15 already joined Võ Đang (sect 2, branch 15), KTask[1]=25 -> MainQuestPlugin runs post-Lv10!
        // (At Lv 10..14 post-sect, SPEC_13 verified 1000015 requires Lv 15 so MainQuest yields to Sư Môn.)
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        crate::test_support::allow_sumon_acceptance(&mut snap);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.ktask_vars.insert(1, 25);
        assert!(matches!(
            sched.schedule(&crate::test_support::with_clear_terrain(&snap), &profile).decision,
            ScheduleDecision::RunTask { ref task_id, .. } if task_id == "nv-chinhtuyen"
        ));

        // When nv-chinhtuyen hits BlockedNeedLevel (e.g., mission 1004 requires Lv 15 while Lv 12) -> picks nv-sumon!
        snap.ktask_vars.clear();
        snap.level = Some(12);
        snap.completed_mission_ids = [1001, 1002, 1003].into_iter().collect();
        let outcome = sched.schedule(&crate::test_support::with_clear_terrain(&snap), &profile);
        assert!(
            matches!(
                outcome.decision,
                ScheduleDecision::RunTask { ref task_id, handoff: Some(_) } if task_id == "nv-sumon"
            ),
            "Expected LevelGateHandoff to nv-sumon (prio 20), got {:?}",
            outcome.decision
        );

        // Routing Lv 35 & Lv 60 without crashing or looping
        snap.level = Some(35);
        assert!(matches!(
            main_quest::dispatch_main_quest_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::Execute(QuestAction::TriggerQuestHyperlink { .. })
        ));
        snap.level = Some(60);
        assert!(matches!(
            main_quest::dispatch_main_quest_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::Execute(QuestAction::TriggerQuestHyperlink { .. })
        ));
        let main_p = MainQuestPlugin::new();
        snap.level = Some(70);
        profile.extensions = serde_json::json!({ "main_quest": { "stop_at_level": 70 } });
        assert_eq!(
            main_p.probe_progress(&crate::test_support::with_clear_terrain(&snap), &profile),
            ProbeResult::AlreadyDone
        );
    }

    #[test]
    fn u46_sumon_daily_and_mobile_side_quests_fail_closed_zero_blind_clicks() {
        use crate::plugins::{ProbeResult, QuestPlugin, SideQuestPlugin, SumonQuestPlugin};
        use atfarm_contracts::DIALOG_ID_MSGSEL_BASE;

        let sumon = SumonQuestPlugin::new();
        let profile = mk_profile("ld-1", 1, "LDPlayer-1");

        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(10);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);

        // Active Sư Môn quest #1601 with Võ Đang Tục Gia Du Chấn Sinh
        snap.active_missions.push(ActiveMission {
            mission_id: 1601,
            step_id: Some(1),
            progress_current: 2,
            progress_target: 10,
            hyperlink_payload: Some("sumon:20050001".to_string()),
        });
        assert!(matches!(
            sumon.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
                mission_id: 1601,
                ..
            })
        ));

        // Unknown KUiMsgSel during Sư Môn -> Fail-Closed (0 blind clicks)
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        snap.dialog_text = Some("Câu hỏi lạ chưa từng thấy trong Sư Môn?".to_string());
        snap.dialog_options = vec!["Chọn bừa 1".to_string(), "Chọn bừa 2".to_string()];
        assert!(matches!(
            sumon.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::EscalateUnknown { .. }
        ));

        // Reach daily limit KTask[346] == 10 (SPEC_13 verified daily limit 10/10) with no active quest -> AlreadyDone
        snap.active_dialog_id = None;
        snap.active_missions.clear();
        snap.ktask_vars.insert(346, 10);
        assert_eq!(
            sumon.probe_progress(&crate::test_support::with_clear_terrain(&snap), &profile),
            ProbeResult::AlreadyDone
        );

        // SideQuestPlugin recognizes Mobile settings_c.pak side quest IDs
        assert!(SideQuestPlugin::is_side_mission_id(1000017));
        assert!(SideQuestPlugin::is_side_mission_id(1000206));
    }

    #[test]
    fn u47_proactive_quest_cross_map_routing_and_acquisition() {
        use crate::missions::kht2::common::world_navigator::{
            navigate_to_npc, NavOutcome, WorldCatalogs,
        };
        use crate::plugins::{QuestPlugin, SumonQuestPlugin};
        use atfarm_contracts::DIALOG_ID_MSGSEL_BASE;

        let catalogs = WorldCatalogs::global();
        assert!(!catalogs.routes.is_empty());
        assert!(!catalogs.storages.is_empty());
        assert!(!catalogs.shops.is_empty());

        // Cross-map BFS from Hạnh Hoa thôn (202) -> Võ Đang (312) first hops through Dương Châu (150)
        let (_cost, hop) = catalogs
            .find_shortest_path(202, 312)
            .expect("Phải tìm được tuyến 202 -> 312");
        assert_eq!(hop.target_map_id, 150);

        // SumonQuestPlugin with empty active_missions navigates proactively instead of idle waiting
        let sumon = SumonQuestPlugin::new();
        let profile = mk_profile("ld-1", 1, "LDPlayer-1");
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        crate::test_support::allow_sumon_acceptance(&mut snap);
        snap.screen = ScreenState::InGame;
        snap.level = Some(10);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(100);
        snap.pos_x = Some(183); // Old static envoy cell is actually the clothing merchant.
        snap.pos_y = Some(185);

        // B2: corrected live placement routes away from the clothing merchant to the envoy.
        crate::test_support::assert_walk_towards(&snap,
            &sumon.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &profile),185,181);

        // Sứ giả môn phái dialog open -> picks Võ Đang by UTF-8 match
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 5);
        snap.dialog_options = vec![
            "Thiếu Lâm".to_string(),
            "Võ Đang".to_string(),
            "Nga My".to_string(),
            "Cái Bang".to_string(),
            "Đường Môn".to_string(),
        ];
        assert_eq!(
            sumon.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &profile),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 5,
                option_index: 1,
            })
        );

        // Arrived on Map 312 at Tử Hạc chân nhân / Du Chấn Sinh -> closed-loop walk
        let th_pos = catalogs
            .find_npc_on_map(312, "Tử Hạc chân nhân")
            .or_else(|| catalogs.find_npc_on_map(312, "Du Chấn Sinh"));
        assert!(th_pos.is_some());
        snap.map_id = Some(312);
        snap.active_dialog_id = None;
        snap.pos_x = Some(190);
        snap.pos_y = Some(220);
        assert!(matches!(
            navigate_to_npc(&crate::test_support::with_clear_terrain(&snap), 312, "Du Chấn Sinh", Some((229, 207))),
            NavOutcome::Plan(StepPlan::Execute(
                QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. } | QuestAction::NudgeMove { .. }
            ))
        ));
    }

    #[test]
    fn u48_bag_sort_and_sell_safety_rules() {
        use crate::guards::GuardPipeline;
        use crate::missions::kht2::common::inventory_bank::{
            is_item_sellable, select_sellable_bag_items, should_sort_bag,
        };
        use atfarm_contracts::{BagItemSnapshot, GuardKind, InstanceUtilityConfig};

        let util = InstanceUtilityConfig {
            auto_sort_bag: true,
            auto_sell_when_full: true,
            sell_bag_trigger_free_slots: 5,
            sell_white_equip: true,
            sell_blue_equip: false,
            sell_purple_equip: false,
            sell_max_equip_level: 40,
            sell_misc_junk: true,
            ..Default::default()
        };

        let white_junk = BagItemSnapshot {
            n_idx: 10,
            place: 2,
            genre: 0,
            level_req: 10,
            magic_type: 0,
            name: "Đoản kiếm trắng".to_string(),
            x: 5,
            y: 4,
            ..Default::default()
        };
        let blue_good = BagItemSnapshot {
            n_idx: 11,
            place: 2,
            genre: 0,
            level_req: 10,
            magic_type: 88,
            name: "Phán Quan bút".to_string(),
            x: 0,
            y: 0,
            ..Default::default()
        };
        let equipped_white = BagItemSnapshot {
            n_idx: 12,
            place: 1,
            genre: 0,
            level_req: 1,
            magic_type: 0,
            name: "Áo đang mặc".to_string(),
            ..Default::default()
        };
        let quest_letter = BagItemSnapshot {
            n_idx: 13,
            place: 2,
            genre: 2,
            detail: 0,
            particular: 49,
            name: "Thư Triệu Diên Niên".to_string(),
            ..Default::default()
        };
        let potion = BagItemSnapshot {
            n_idx: 14,
            place: 2,
            genre: 1,
            name: "Kim Sáng Tán".to_string(),
            ..Default::default()
        };
        let charm = BagItemSnapshot {
            n_idx: 15,
            place: 2,
            genre: 2,
            detail: 5,
            name: "Thổ Địa Phù".to_string(),
            ..Default::default()
        };

        assert!(is_item_sellable(&white_junk, &util));
        assert!(!is_item_sellable(&blue_good, &util));
        assert!(!is_item_sellable(&equipped_white, &util));
        assert!(!is_item_sellable(&quest_letter, &util));
        assert!(!is_item_sellable(&potion, &util));
        assert!(!is_item_sellable(&charm, &util));

        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.device_id = "u48-bag".into();
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(100);
        snap.pos_x = Some(173);
        snap.pos_y = Some(187);
        snap.bag_used = Some(86);
        snap.bag_capacity = Some(90);
        snap.free_bag_slots = Some(4); // <= trigger 5
        snap.bag_items = vec![
            blue_good,
            white_junk,
            equipped_white,
            quest_letter,
            potion,
            charm,
        ];

        assert!(should_sort_bag(&crate::test_support::with_clear_terrain(&snap), &util));
        assert_eq!(select_sellable_bag_items(&snap, &util).len(), 1);

        let mut guards = GuardPipeline::new();
        let trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 1000)
            .unwrap();
        assert_eq!(trig.kind, GuardKind::G5BagFull);
        assert!(trig.requires_context_push);
        assert_eq!(guards.paused_context_depth(), 1);

        // Once free slots become healthy -> PausedQuestContext popped, G8BagSort runs Zero-UI
        snap.free_bag_slots = Some(20);
        snap.bag_used = Some(70);
        let trig_sort = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 2000)
            .unwrap();
        assert_eq!(guards.paused_context_depth(), 0);
        assert_eq!(trig_sort.kind, GuardKind::G8BagSort);
        assert_eq!(
            trig_sort.action,
            Some(QuestAction::NativeSortBag { room: 2 })
        );
    }

    #[test]
    fn u49_bank_gold_deposit_withdraw_math_and_storage_routing() {
        use crate::guards::GuardPipeline;
        use crate::missions::kht2::common::inventory_bank::{pending_bank_gold_op, DONG_PER_GOLD};
        use crate::missions::kht2::common::world_navigator::WorldCatalogs;
        use atfarm_contracts::{GuardKind, InstanceUtilityConfig};

        let mut util = InstanceUtilityConfig {
            bank_deposit_enabled: true,
            bank_deposit_trigger_gold: 3, // 30,000 đồng
            bank_deposit_keep_gold: 1,    // 10,000 đồng
            bank_storage_target_mode: "nearest_storage".to_string(),
            ..Default::default()
        };

        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.device_id = "u49-bank".into();
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(100);
        snap.pos_x = Some(189);
        snap.pos_y = Some(179);
        snap.gold = Some(45_000); // 4.5 Vàng -> deposit 35,000 đồng keeping 1 Vàng

        assert_eq!(
            pending_bank_gold_op(&crate::test_support::with_clear_terrain(&snap), &util),
            Some((true, 45_000 - DONG_PER_GOLD))
        );

        let catalogs = WorldCatalogs::global();
        let st = catalogs
            .select_storage_npc(100, 189, 179, &util.bank_storage_target_mode, None)
            .unwrap();
        assert_eq!(st.map_id, 100);
        assert!(st.npc_name.contains("Thủ khố"));

        // Storebox already open -> Guard G7 emits Zero-Blind-Click NativeStoreMoney
        snap.ui_storebox_open = true;
        let mut guards = GuardPipeline::new();
        let trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 1000)
            .unwrap();
        assert_eq!(trig.kind, GuardKind::G7BankGold);
        assert_eq!(
            trig.action,
            Some(QuestAction::NativeStoreMoney {
                is_deposit: true,
                amount: 35_000,
            })
        );
        assert_eq!(guards.paused_context_depth(), 1);

        // After deposit, gold drops to 10,000 đồng -> G7 clears & pops context
        snap.gold = Some(10_000);
        snap.ui_storebox_open = false;
        assert!(guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 2000)
            .is_none());
        assert_eq!(guards.paused_context_depth(), 0);

        // Withdraw case: gold < 2 Vàng -> withdraw 20,000 đồng
        util.bank_withdraw_enabled = true;
        util.bank_withdraw_below_gold = 2;
        util.bank_withdraw_amount = 2;
        snap.gold = Some(5_000);
        assert_eq!(pending_bank_gold_op(&crate::test_support::with_clear_terrain(&snap), &util), Some((false, 20_000)));
    }

    #[test]
    fn u50_utility_extensions_parsing_and_native_verify_effects() {
        use crate::missions::kht2::common::native_bridge::{
            verify_native_op_effect, NativeOpRequest,
        };
        use atfarm_contracts::{BagItemSnapshot, InstanceUtilityConfig};

        let ext = serde_json::json!({
            "utilities": {
                "page1": {
                    "auto_sort_bag": true,
                    "sell_bag": {
                        "enabled": true,
                        "trigger_free_slots": 8,
                        "sell_white_equip": true,
                        "sell_blue_equip": true,
                        "sell_purple_equip": false,
                        "max_equip_level": 50,
                        "sell_misc_junk": true,
                        "sell_target_mode": "nearest_weapon_shop",
                        "target_map_id": 200,
                        "target_npc_name": "Chủ Tiệm vũ khí"
                    },
                    "bank_gold": {
                        "deposit_enabled": true,
                        "deposit_trigger_gold": 5,
                        "deposit_keep_gold": 2,
                        "withdraw_enabled": true,
                        "withdraw_below_gold": 1,
                        "withdraw_amount": 2,
                        "storage_target_mode": "specific_map_storage",
                        "target_map_id": 200
                    }
                }
            }
        });
        let cfg = InstanceUtilityConfig::from_extensions(&ext);
        assert!(cfg.auto_sort_bag);
        assert!(cfg.auto_sell_when_full);
        assert_eq!(cfg.sell_bag_trigger_free_slots, 8);
        assert!(cfg.sell_blue_equip);
        assert_eq!(cfg.sell_max_equip_level, 50);
        assert_eq!(cfg.sell_target_mode, "nearest_weapon_shop");
        assert!(cfg.bank_deposit_enabled);
        assert_eq!(cfg.bank_deposit_trigger_gold, 5);
        assert_eq!(cfg.bank_deposit_keep_gold, 2);
        assert_eq!(cfg.bank_storage_target_mode, "specific_map_storage");
        assert_eq!(cfg.bank_target_map_id, Some(200));

        let mut before = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        before.gold = Some(50_000);
        before.bag_items.push(BagItemSnapshot {
            n_idx: 2,
            place: 2,
            x: 3,
            y: 1,
            ..Default::default()
        });
        let mut after = before.clone();
        after.gold = Some(20_000);
        after.bag_items[0].x = 0;
        after.bag_items[0].y = 0;

        assert!(verify_native_op_effect(
            &crate::test_support::with_clear_terrain(&before),
            &crate::test_support::with_clear_terrain(&after),
            &NativeOpRequest::NativeSortBag { room: 2 }
        ));
        assert!(verify_native_op_effect(
            &crate::test_support::with_clear_terrain(&before),
            &crate::test_support::with_clear_terrain(&after),
            &NativeOpRequest::NativeStoreMoney {
                is_deposit: true,
                amount: 30_000
            }
        ));
    }

    #[test]
    fn u51_autokht2_defaults_and_sect_weapons_22_branches() {
        use crate::missions::kht2::common::weapon_manager::SectWeaponsCatalog;
        use atfarm_contracts::InstanceUtilityConfig;

        let def = InstanceUtilityConfig::default();
        assert!(def.auto_repair);
        assert_eq!(def.repair_durability_pct, 10);
        assert!(def.wait_regen_enabled);
        assert_eq!(def.wait_regen_target_pct, 85);
        assert!(def.force_peace_pk);
        assert!(def.use_free_buff);
        assert!(def.emergency_potion_enabled);
        assert_eq!(def.hp_potion_threshold_pct, 50);
        assert_eq!(def.mp_potion_threshold_pct, 50);
        assert!(def.auto_equip_buy_weapon);
        assert!(def.sell_broken_equip);
        assert!(!def.auto_buy_potions);
        assert_eq!(def.buy_hp_qty, 20);
        assert_eq!(def.buy_mp_qty, 20);

        let cat = SectWeaponsCatalog::global();
        assert_eq!(cat.branches.len(), 22);

        let vd_tg = cat.find_branch(2, Some(15)).expect("Võ Đang Tục Gia");
        assert_eq!(vd_tg.detail_type, 9);
        assert!(vd_tg
            .weapons
            .iter()
            .any(|w| w.particular == 75 && w.name.contains("Phán Quan bút")));

        let tl_tt = cat.find_branch(1, Some(2)).expect("Thiếu Lâm Thiền Tông");
        assert_eq!(tl_tt.detail_type, 8);
        let nm_tg = cat.find_branch(3, Some(2)).expect("Nga My Tục Gia");
        assert_eq!(nm_tg.detail_type, 10);
        let ty_ln = cat.find_branch(10, Some(2)).expect("Thúy Yên Linh Nữ");
        assert_eq!(ty_ln.detail_type, 12);
    }

    #[test]
    fn u52_weapon_guard_equips_from_bag_or_buys_at_weapon_shop() {
        use crate::guards::GuardPipeline;
        use atfarm_contracts::{
            BagItemSnapshot, GuardKind, InstanceUtilityConfig, QuestAction, ShopItemSnapshot,
        };

        let util = InstanceUtilityConfig::default();
        let mut guards = GuardPipeline::new();

        // Case 1: Empty weapon slot (place=1), Phán Quan bút in bag (place=2) -> Zero-Tab NativeEquipItem
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.device_id = "u52-weapon".into();
        snap.screen = ScreenState::InGame;
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.level = Some(10);
        snap.map_id = Some(202);
        snap.pos_x = Some(195);
        snap.pos_y = Some(183);
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 2,
            place: 2,
            genre: 0,
            detail: 9,
            particular: 75,
            x: 1,
            y: 0,
            level_req: 10,
            count: 70,
            max_count: 70,
            name: "Phán Quan bút".to_string(),
            ..Default::default()
        });

        let t1 = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 1_000)
            .expect("should equip from bag");
        assert_eq!(t1.kind, GuardKind::G9WeaponCheck);
        assert_eq!(
            t1.action,
            Some(QuestAction::NativeEquipItem {
                n_idx: 2,
                x: 1,
                y: 0
            })
        );

        // Case 2: No weapon in bag & equipped weapon is broken (count=0) while in Weapon Shop -> unequip, sell broken, buy
        snap.bag_items[0].place = 1;
        snap.bag_items[0].count = 0; // broken durability 0/70
        snap.ui_shop_open = true;
        snap.gold = Some(223);
        snap.shop_items.push(ShopItemSnapshot {
            n_idx: 42,
            genre: 0,
            detail: 9,
            particular: 75,
            level_req: 10,
            price_xu: 141,
            name: "Phán Quan bút".to_string(),
        });

        let t2 = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 2_000)
            .expect("should unequip broken weapon in shop");
        assert_eq!(t2.kind, GuardKind::G9WeaponCheck);
        assert!(t2.requires_context_push);
        assert_eq!(
            t2.action,
            Some(QuestAction::NativeEquipItem {
                n_idx: 2,
                x: 1,
                y: 0
            })
        );

        // Broken weapon now in bag -> sell broken equip first (`sell_broken_equip: true`)
        snap.bag_items[0].place = 2;
        let t3 = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 3_000)
            .expect("should sell broken weapon");
        assert_eq!(t3.action, Some(QuestAction::NativeSellItem { n_idx: 2 }));

        // Sold broken weapon -> buy Phán Quan bút via NativeBuyItem (`opReq0C 0x24`)
        snap.bag_items.clear();
        let t4 = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 4_000)
            .expect("should buy Phán Quan bút");
        assert_eq!(
            t4.action,
            Some(QuestAction::NativeBuyItem {
                shop_n_idx: 42,
                count: 1
            })
        );

        // Bought and equipped validly -> PausedQuestContext pops back to paused mission!
        snap.ui_shop_open = false;
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 99,
            place: 1,
            genre: 0,
            detail: 9,
            particular: 75,
            level_req: 10,
            count: 70,
            max_count: 70,
            name: "Phán Quan bút".to_string(),
            ..Default::default()
        });
        assert!(guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 5_000)
            .is_none());
        assert_eq!(guards.paused_context_depth(), 0);
    }

    #[test]
    fn u53_monster_spawns_catalog_and_ram_kill_counter_loop() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress, MonsterSpawnsCatalog,
        };
        use crate::missions::kht2::sect_quest::sumon_daily;
        use atfarm_contracts::{ActiveMission, MonsterSnapshot, QuestAction};

        let kb = MonsterSpawnsCatalog::global();
        let (mob_name, map_id, sx, sy) = kb
            .resolve_sumon_target(Some(6), Some("Thiết Giáp Trùng"))
            .expect("Thiết Giáp Trùng spawn in Hạnh Hoa thôn");
        assert_eq!(mob_name, "Thiết Giáp Trùng");
        assert_eq!(map_id, 202);
        assert_eq!((sx, sy), (195, 184));

        // While kill_current (2) < kill_required (30) and monster nearby in melee range -> selectNpc / NativeAttackBurst
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 2_400);
        snap.screen = ScreenState::InGame;
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.level = Some(10);
        snap.map_id = Some(202);
        snap.pos_x = Some(194);
        snap.pos_y = Some(182);
        snap.left_skill_id = Some(152);
        snap.bag_items.push(atfarm_contracts::BagItemSnapshot {
            n_idx: 2,
            place: 1,
            genre: 0,
            detail: 9,
            particular: 75,
            level_req: 10,
            count: 70,
            max_count: 70,
            ..Default::default()
        });
        snap.ktask_vars.insert(2951, 6);
        snap.target_monster_name = Some("Thiết Giáp Trùng".to_string());
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 10249,
            npc_index: 8,
            kind: 0,
            name: "Thiết Giáp Trùng".to_string(),
            map_id: 202,
            pos_x: 195,
            pos_y: 183,
            hp: 100,
            hp_max: 100,
        });
        let mission = ActiveMission {
            mission_id: 1666,
            step_id: Some(1),
            progress_current: 2,
            progress_target: 30,
            hyperlink_payload: None,
        };
        snap.active_missions.push(mission.clone());

        let plan_sel = plan_combat_progress(&crate::test_support::with_clear_terrain(&snap), &mission, "Sư Môn");
        assert_eq!(
            plan_sel,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 10249,
                npc_index: 8
            })
        );

        snap.captured_at_ms = 3_200;
        let plan_atk = plan_combat_progress(&crate::test_support::with_clear_terrain(&snap), &mission, "Sư Môn");
        assert_eq!(
            plan_atk,
            StepPlan::Execute(QuestAction::NativeAttackBurst {
                repeats: 3,
                interval_ms: 180
            })
        );

        // Once kill_current == kill_required -> sumon_daily routes back toward Võ Đang (Map 312) for turn-in
        snap.active_missions[0].progress_current = 30;
        let prof = mk_profile("ld-0", 0, "LDPlayer-0");
        let plan_turnin = sumon_daily::plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert!(matches!(plan_turnin, StepPlan::Execute(_)));
    }

    #[test]
    fn u54_native_bridge_wire_protocol_and_verify_effects_spec07() {
        use crate::missions::kht2::common::native_bridge::{
            verify_native_op_effect, NativeOpRequest,
        };
        use atfarm_contracts::{BagItemSnapshot, InstanceUtilityConfig};

        let equip_req = NativeOpRequest::NativeEquipItem {
            n_idx: 2,
            x: 1,
            y: 0,
        };
        assert_eq!(equip_req.expected_uoper(), 0x16);
        assert_eq!(equip_req.to_wire_json()["op"], "equip_item");

        let buy_req = NativeOpRequest::NativeBuyItem {
            shop_n_idx: 42,
            count: 1,
        };
        assert_eq!(buy_req.expected_uoper(), 0x24);
        assert_eq!(buy_req.to_wire_json()["op"], "buy_item");

        let sel_req = NativeOpRequest::NativeSelectNpc {
            npc_id: 10249,
            npc_index: 8,
        };
        assert_eq!(sel_req.expected_uoper(), 0);
        assert_eq!(sel_req.to_wire_json()["npc_index"], 8);

        let atk_req = NativeOpRequest::NativeBasicAttack;
        assert_eq!(atk_req.expected_uoper(), 0x07);
        assert_eq!(atk_req.to_wire_json()["op"], "basic_attack");

        let mut before = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        before.gold = Some(223);
        before.bag_items.push(BagItemSnapshot {
            n_idx: 2,
            place: 2,
            ..Default::default()
        });
        let mut after = before.clone();
        after.bag_items[0].place = 1;
        after.gold = Some(82);

        assert!(verify_native_op_effect(&crate::test_support::with_clear_terrain(&before), &crate::test_support::with_clear_terrain(&after), &equip_req));
        assert!(verify_native_op_effect(&crate::test_support::with_clear_terrain(&before), &crate::test_support::with_clear_terrain(&after), &buy_req));

        let ext = serde_json::json!({
            "utilities": {
                "page1": {
                    "auto_equip_buy_weapon": false,
                    "sell_broken_equip": false,
                    "buy_gear": {
                        "buy_hp_enabled": true,
                        "buy_hp_qty": 30,
                        "buy_mp_qty": 25,
                        "rebuy_broken_weapon": false
                    }
                }
            }
        });
        let cfg = InstanceUtilityConfig::from_extensions(&ext);
        assert!(!cfg.auto_equip_buy_weapon);
        assert!(!cfg.sell_broken_equip);
        assert!(cfg.auto_buy_potions);
        assert_eq!(cfg.buy_hp_qty, 30);
        assert_eq!(cfg.buy_mp_qty, 25);
    }

    #[test]
    fn u55_zero_popup_sell_protects_stronger_gear_and_stack() {
        use crate::missions::kht2::common::inventory_bank::select_sellable_bag_items;
        use atfarm_contracts::{BagItemSnapshot, InstanceUtilityConfig};

        let mut util = InstanceUtilityConfig {
            auto_sell_when_full: true,
            sell_white_equip: true,
            sell_blue_equip: true,
            sell_max_equip_level: 40,
            ..Default::default()
        };
        util.sell_bag_trigger_free_slots = 5;

        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(10);
        // Đang mặc Áo Lv.5 Trắng (detail=100)
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 1,
            place: 1,
            genre: 0,
            detail: 100,
            level_req: 5,
            count: 50,
            max_count: 50,
            name: "Áo vải Lv5".to_string(),
            ..Default::default()
        });
        // Trong túi có Áo Lv.10 Xanh -> mạnh hơn -> KHÔNG BÁN
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 2,
            place: 2,
            genre: 0,
            detail: 100,
            level_req: 10,
            magic_type: 1,
            quality_tier: 2,
            count: 60,
            max_count: 60,
            name: "Trường bào Lv10".to_string(),
            ..Default::default()
        });
        // Trong túi có Nón Lv.1 Trắng yếu (và đang mặc Nón Lv.10 Tím) -> ĐƯỢC BÁN
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 3,
            place: 1,
            genre: 0,
            detail: 101,
            level_req: 10,
            quality_tier: 3,
            count: 60,
            max_count: 60,
            name: "Mũ Đạo Lv10".to_string(),
            ..Default::default()
        });
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 4,
            place: 2,
            genre: 0,
            detail: 101,
            level_req: 1,
            count: 20,
            max_count: 20,
            name: "Khăn vải rách".to_string(),
            ..Default::default()
        });

        let sellables = select_sellable_bag_items(&snap, &util);
        assert_eq!(sellables.len(), 1);
        assert_eq!(sellables[0].n_idx, 4);
    }

    #[test]
    fn u56_anti_stuck_walker_fine_tune_and_angle_rotation() {
        use crate::missions::kht2::common::world_navigator::AntiStuckWalker;

        let mut walker = AntiStuckWalker::new();
        // Khoảng cách > 6 -> NativeWalkTo
        let far = walker.plan_step(200, 160, 180, 180, 195, 1_000);
        assert_eq!(
            far,
            QuestAction::NativeWalkTo {
                x_map: 180,
                y_map: 195
            }
        );

        // Khoảng cách <= 6 -> NudgeMove tinh chỉnh bước nhỏ
        let near = walker.plan_step(200, 178, 194, 180, 195, 2_000);
        assert!(matches!(near, QuestAction::NudgeMove { .. }));

        // Đứng im tại chỗ > 2.0s -> xoay góc +90°, -90°, +135°
        let _init = walker.plan_step(200, 160, 180, 185, 180, 10_000);
        let rot1 = walker.plan_step(200, 160, 180, 185, 180, 12_100);
        assert_eq!(
            rot1,
            QuestAction::NudgeMove {
                angle_deg: 90,
                duration_ms: 950
            }
        );
        let rot2 = walker.plan_step(200, 160, 180, 185, 180, 14_200);
        assert_eq!(
            rot2,
            QuestAction::NudgeMove {
                angle_deg: 270,
                duration_ms: 950
            }
        );
        let rot3 = walker.plan_step(200, 160, 180, 185, 180, 16_300);
        assert_eq!(
            rot3,
            QuestAction::NudgeMove {
                angle_deg: 135,
                duration_ms: 950
            }
        );
    }

    #[test]
    fn u57_auto_equip_best_gear_all_slots_level_then_color() {
        use crate::guards::GuardPipeline;
        use crate::missions::kht2::common::auto_equip::find_better_bag_equipment;
        use atfarm_contracts::{BagItemSnapshot, GuardKind, InstanceUtilityConfig};

        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(10);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.hp = Some(500);
        snap.hp_max = Some(500);
        snap.mp = Some(200);
        snap.mp_max = Some(200);

        // Đang mặc Áo Lv.5 Tím (detail=100)
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 1,
            place: 1,
            genre: 0,
            detail: 100,
            level_req: 5,
            quality_tier: 3,
            sect_flag: 2,
            count: 50,
            max_count: 50,
            name: "Áo Sư Môn Lv5".to_string(),
            ..Default::default()
        });
        // Trong túi có Áo Lv.10 Xanh -> thắng Lv.5 Tím nhờ cấp bậc cao hơn (10 > 5)
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 2,
            place: 2,
            genre: 0,
            detail: 100,
            level_req: 10,
            magic_type: 1,
            quality_tier: 2,
            count: 60,
            max_count: 60,
            x: 1,
            y: 2,
            name: "Áo Lam Lv10".to_string(),
            ..Default::default()
        });
        // Trong túi có Áo Lv.10 Tím -> thắng luôn Lv.10 Xanh nhờ màu sắc (4 > 3)
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 3,
            place: 2,
            genre: 0,
            detail: 100,
            level_req: 10,
            quality_tier: 3,
            sect_flag: 2,
            count: 80,
            max_count: 80,
            x: 2,
            y: 2,
            name: "Áo Tím Lv10".to_string(),
            ..Default::default()
        });
        // Món Lv.20 vượt cấp -> phải bỏ qua
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 4,
            place: 2,
            genre: 0,
            detail: 100,
            level_req: 20,
            quality_tier: 3,
            count: 80,
            max_count: 80,
            name: "Áo Lv20".to_string(),
            ..Default::default()
        });

        let best = find_better_bag_equipment(&snap).expect("find best gear");
        assert_eq!(best.n_idx, 3);

        let util = InstanceUtilityConfig::default();
        assert!(util.auto_equip_best_gear);
        let mut guards = GuardPipeline::new();
        let trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 1000)
            .unwrap();
        assert_eq!(trig.kind, GuardKind::G10AutoEquip);
        assert_eq!(
            trig.action,
            Some(QuestAction::NativeEquipItem {
                n_idx: 3,
                x: 2,
                y: 2
            })
        );
    }

    #[test]
    fn u58_meditate_priority_hp75_mp30_to_85_and_combat_interrupt() {
        use crate::guards::GuardPipeline;
        use atfarm_contracts::{GuardKind, InstanceUtilityConfig};

        let util = InstanceUtilityConfig::default();
        assert!(util.meditate_enabled);
        assert_eq!(util.meditate_trigger_hp_pct, 75);
        assert_eq!(util.meditate_trigger_mp_pct, 30);
        assert_eq!(util.meditate_target_pct, 85);

        let mut guards = GuardPipeline::new();
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.hp = Some(70);
        snap.hp_max = Some(100);
        snap.mp = Some(90);
        snap.mp_max = Some(100);
        snap.in_combat = false;

        // 1) Ngoài giao tranh, HP = 70% < 75% -> G2Meditate kích hoạt NativeMeditate (KHÔNG đốt bình máu)
        let t1 = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 1000)
            .unwrap();
        assert_eq!(t1.kind, GuardKind::G2Meditate);
        assert_eq!(t1.action, Some(QuestAction::NativeMeditate));

        // 2) RAM xác nhận is_meditating = true, HP hồi lên 82% < 85% -> giữ nguyên trạng thái ngồi (action = None)
        snap.is_meditating = true;
        snap.hp = Some(82);
        let t2 = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 2000)
            .unwrap();
        assert_eq!(t2.kind, GuardKind::G2Meditate);
        assert_eq!(t2.action, None);

        // 3) HP/MP hồi đạt 86% >= 85% -> gửi NativeMeditate đứng dậy tiếp tục quest
        snap.hp = Some(86);
        let t3 = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 3000)
            .unwrap();
        assert_eq!(t3.kind, GuardKind::G2Meditate);
        assert_eq!(t3.action, Some(QuestAction::NativeMeditate));

        // 4) Bị quái đánh khi đang ngồi thiền -> ưu tiên ngắt thiền hoặc dùng bình trong combat
        snap.in_combat = true;
        snap.hp = Some(40);
        let t_combat = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 4000)
            .unwrap();
        assert_eq!(t_combat.kind, GuardKind::G2Meditate);
        assert_eq!(t_combat.action, Some(QuestAction::NativeMeditate));
        snap.is_meditating = false;
        assert!(guards.evaluate(&snap, &util, Some("nv-sumon"), 5000).is_none());
    }

    #[test]
    fn u59_auto_loot_kobjset_filters_and_native_pickup_burst() {
        use crate::missions::kht2::common::loot_collector::LootAttemptTracker;
        use crate::missions::kht2::common::native_bridge::{
            verify_native_op_effect, NativeOpRequest,
        };
        use atfarm_contracts::{GroundItemSnapshot, InstanceUtilityConfig};

        let mut util = InstanceUtilityConfig::default();
        assert!(util.auto_loot_enabled);

        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(201);
        snap.pos_x = Some(180);
        snap.pos_y = Some(192);
        // Vật phẩm trắng ở gần hơn (d=1) nhưng Vật phẩm nhiệm vụ ở (d=3) phải được ưu tiên
        snap.ground_items.push(GroundItemSnapshot {
            obj_index: 5,
            obj_id: 35001,
            kind: 2,
            name: "Kiếm gỗ".to_string(),
            map_id: 201,
            pos_x: 180,
            pos_y: 193,
            genre: 0,
            detail: 2,
            particular: 1,
            quality_tier: 0,
            ..Default::default()
        });
        snap.ground_items.push(GroundItemSnapshot {
            obj_index: 8,
            obj_id: 35002,
            kind: 2,
            name: "Đuôi Thỏ".to_string(),
            map_id: 201,
            pos_x: 182,
            pos_y: 193,
            genre: 2,
            detail: 0,
            particular: 50,
            quality_tier: 0,
            ..Default::default()
        });

        let mut tracker = LootAttemptTracker::new();
        let (act, _) = tracker
            .select_next(&crate::test_support::with_clear_terrain(&snap), &util, 16)
            .expect("pickup quest item first");
        assert_eq!(
            act,
            QuestAction::NativePickupBurst {
                obj_id: 35002,
                obj_index: 8,
                repeats: 3,
                interval_ms: 120
            }
        );
        // Only a bounded settlement timeout counts as a failed pickup.
        snap.captured_at_ms = 12_500;
        assert!(tracker.select_next(&crate::test_support::with_clear_terrain(&snap), &util, 16).is_some());
        snap.captured_at_ms = 15_000;
        let (act_third, _) = tracker
            .select_next(&crate::test_support::with_clear_terrain(&snap), &util, 16)
            .expect("third burst should be sent before its confirmation snapshot");
        assert_eq!(
            act_third,
            QuestAction::NativePickupBurst {
                obj_id: 35002,
                obj_index: 8,
                repeats: 3,
                interval_ms: 120
            }
        );
        // Sau 3 burst thất bại được xác nhận, 35002 vào blacklist 20s và chuyển sang 35001.
        snap.captured_at_ms = 17_500;
        let (act_next, _) = tracker
            .select_next(&crate::test_support::with_clear_terrain(&snap), &util, 16)
            .expect("fallback to second item after cooldown");
        assert_eq!(
            act_next,
            QuestAction::NativePickupBurst {
                obj_id: 35001,
                obj_index: 5,
                repeats: 3,
                interval_ms: 120
            }
        );

        // Nếu tắt loot vật phẩm NV và đặt ngưỡng trang bị >= Xanh (2) -> bỏ qua Kiếm gỗ trắng (tier 0)
        util.loot_all_indiscriminate = false;
        util.loot_quest_items = false;
        util.loot_equip_min_color = 2;
        let mut tracker2 = LootAttemptTracker::new();
        assert!(tracker2.select_next(&crate::test_support::with_clear_terrain(&snap), &util, 16).is_none());

        // Wire & verification check for NativePickupBurst
        let req = NativeOpRequest::NativePickupBurst {
            obj_id: 35002,
            obj_index: 8,
            repeats: 3,
            interval_ms: 120,
        };
        assert_eq!(req.expected_uoper(), 0x08);
        assert_eq!(req.to_wire_json()["op"], "pickup_burst");
        let mut after = snap.clone();
        after.ground_items.retain(|g| g.obj_id != 35002);
        assert!(verify_native_op_effect(&crate::test_support::with_clear_terrain(&snap), &crate::test_support::with_clear_terrain(&after), &req));
    }

    #[test]
    fn u60_auto_bind_basic_skill_and_blacklist_no_damage_target() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{
            ActiveMission, BagItemSnapshot, LearnedSkillSnapshot, MonsterSnapshot,
        };

        let util = InstanceUtilityConfig::default();
        let mission = ActiveMission {
            mission_id: 1666,
            step_id: Some(1),
            progress_current: 0,
            progress_target: 2,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 1_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(202);
        snap.pos_x = Some(195);
        snap.pos_y = Some(183);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.learned_skills = vec![
            LearnedSkillSnapshot {
                skill_id: 147,
                level: 1,
            },
            LearnedSkillSnapshot {
                skill_id: 148,
                level: 1,
            },
        ];
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 2,
            place: 1,
            genre: 0,
            detail: 9,
            particular: 75,
            level_req: 10,
            count: 70,
            max_count: 70,
            ..Default::default()
        });
        snap.target_monster_name = Some("Thiết Giáp Trùng".to_string());
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 10249,
            npc_index: 8,
            kind: 0,
            name: "Thiết Giáp Trùng".to_string(),
            map_id: 202,
            pos_x: 195,
            pos_y: 183,
            hp: 100,
            hp_max: 100,
        });

        let mut tracker = CombatTracker::new();
        assert_eq!(
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U60", &mut tracker),
            StepPlan::Execute(QuestAction::NativeSetShortcutSkill {
                skill_id: 147,
                is_right: true
            })
        );
        snap.right_skill_id = Some(147);
        snap.captured_at_ms = 1_100;
        assert_eq!(
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U60", &mut tracker),
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 10249,
                npc_index: 8
            })
        );
        snap.captured_at_ms = 1_300;
        assert_eq!(
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U60", &mut tracker),
            StepPlan::Execute(QuestAction::NativeAttackBurst {
                repeats: 3,
                interval_ms: 180
            })
        );
        snap.captured_at_ms = 6_401;
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 10250,
            npc_index: 9,
            kind: 0,
            name: "Thiết Giáp Trùng".to_string(),
            map_id: 202,
            pos_x: 196,
            pos_y: 183,
            hp: 100,
            hp_max: 100,
        });
        crate::test_support::walk_point(&snap,
            &plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U60", &mut tracker));
        assert_eq!(tracker.locked_target_id(), None);
        assert!(tracker.is_blacklisted(10249,6_401));
    }

    #[test]
    fn u64_mission_target_precedence_isolated_from_stale_sumon_event() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{ActiveMission, MonsterSnapshot, QuestAction};

        let util = InstanceUtilityConfig::default();
        let mut bunny_snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 1_000);
        bunny_snap.screen = ScreenState::InGame;
        bunny_snap.map_id = Some(205);
        bunny_snap.pos_x = Some(195);
        bunny_snap.pos_y = Some(184);
        bunny_snap.right_skill_id = Some(147);
        // Simulate the stale shared Sư Môn event while side quest 1827 is active.
        bunny_snap.ktask_vars.insert(2951, 6);
        bunny_snap.target_monster_name = Some("Thiết Giáp Trùng".to_string());
        let bunny_mission = ActiveMission {
            mission_id: 1827,
            step_id: Some(25),
            progress_current: 0,
            progress_target: 10,
            hyperlink_payload: None,
        };

        let mut bunny_tracker = CombatTracker::new();
        crate::test_support::assert_walk_towards(&bunny_snap,
            &plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&bunny_snap),
                &util,&bunny_mission,"NV Mở rương",&mut bunny_tracker),195,178);

        let mut sect_snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 1_000);
        sect_snap.screen = ScreenState::InGame;
        sect_snap.map_id = Some(202);
        sect_snap.pos_x = Some(195);
        sect_snap.pos_y = Some(184);
        sect_snap.right_skill_id = Some(147);
        // The runtime name now contradicts the event; mission 1666 still owns
        // the authoritative Thiết Giáp Trùng target from the quest catalog.
        sect_snap.ktask_vars.insert(2951, 6);
        sect_snap.target_monster_name = Some("Thỏ xám".to_string());
        sect_snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 10249,
            npc_index: 8,
            kind: 0,
            name: "Thiết Giáp Trùng".to_string(),
            map_id: 202,
            pos_x: 195,
            pos_y: 184,
            hp: 100,
            hp_max: 100,
        });
        let sect_mission = ActiveMission {
            mission_id: 1666,
            step_id: Some(1),
            progress_current: 0,
            progress_target: 10,
            hyperlink_payload: None,
        };

        let mut sect_tracker = CombatTracker::new();
        assert_eq!(
            plan_combat_progress_with_tracker(
                &crate::test_support::with_clear_terrain(&sect_snap),
                &util,
                &sect_mission,
                "Sư Môn",
                &mut sect_tracker,
            ),
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 10249,
                npc_index: 8,
            }),
            "mission 1666 must still resolve to the Thiết Giáp Trùng spawn"
        );
    }

    #[test]
    fn u61_instant_burst_loot_priority_and_multi_item_pickup() {
        use crate::missions::kht2::common::loot_collector::LootAttemptTracker;
        use atfarm_contracts::{GroundItemSnapshot, InstanceUtilityConfig};

        let util = InstanceUtilityConfig::default();
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 1_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(205);
        snap.pos_x = Some(211);
        snap.pos_y = Some(190);
        snap.ground_items = vec![
            GroundItemSnapshot {
                obj_index: 5,
                obj_id: 35001,
                kind: 2,
                name: "Kiếm gỗ".to_string(),
                map_id: 205,
                pos_x: 212,
                pos_y: 190,
                genre: 0,
                quality_tier: 1,
                ..Default::default()
            },
            GroundItemSnapshot {
                obj_index: 8,
                obj_id: 35002,
                kind: 2,
                name: "Đuôi Thỏ".to_string(),
                map_id: 205,
                pos_x: 212,
                pos_y: 191,
                genre: 2,
                detail: 0,
                ..Default::default()
            },
        ];

        let mut tracker = LootAttemptTracker::new();
        let (first, _) = tracker.select_next(&crate::test_support::with_clear_terrain(&snap), &util, 20).unwrap();
        assert!(matches!(
            first,
            QuestAction::NativePickupBurst { obj_id: 35002, .. }
        ));
        snap.captured_at_ms = 1_200;
        snap.ground_items.retain(|item| item.obj_id != 35002);
        let (second, _) = tracker.select_next(&crate::test_support::with_clear_terrain(&snap), &util, 20).unwrap();
        assert!(matches!(
            second,
            QuestAction::NativePickupBurst { obj_id: 35001, .. }
        ));

        // Kiểm chứng G8BagSort bị chặn khi đang có vật phẩm nhặt được hoặc đang combat
        let mut bag_util = util.clone();
        bag_util.auto_sort_bag = true;
        snap.bag_items = vec![
            atfarm_contracts::BagItemSnapshot {
                n_idx: 1,
                place: 2,
                x: 0,
                y: 0,
                ..Default::default()
            },
            atfarm_contracts::BagItemSnapshot {
                n_idx: 2,
                place: 2,
                x: 3,
                y: 0,
                ..Default::default()
            },
        ];
        assert!(
            !crate::missions::kht2::common::inventory_bank::should_sort_bag(&crate::test_support::with_clear_terrain(&snap), &bag_util),
            "G8BagSort không được chen ngang khi còn đồ rơi trên đất"
        );
        snap.ground_items.clear();
        snap.in_combat = true;
        assert!(
            !crate::missions::kht2::common::inventory_bank::should_sort_bag(&crate::test_support::with_clear_terrain(&snap), &bag_util),
            "G8BagSort không được chen ngang khi đang giao tranh"
        );
    }

    #[test]
    fn u62_anti_stall_watchdogs_rotate_spawn_and_return_after_completion() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use crate::missions::kht2::common::world_navigator::{
            navigate_to_npc, AntiStuckWalker, NavOutcome, WorldCatalogs,
        };
        use crate::missions::kht2::sect_quest::sumon_daily;
        use atfarm_contracts::ActiveMission;

        let catalogs = WorldCatalogs::global();
        let (_, hop_205) = catalogs
            .find_shortest_path(205, 202)
            .expect("Phải có tuyến portal từ Đông Biện Kinh tới Hạnh Hoa thôn");
        assert_eq!(
            (
                hop_205.source_map_id,
                hop_205.target_map_id,
                hop_205.npcs[0].x_map,
                hop_205.npcs[0].y_map,
            ),
            (205, 200, 195, 178)
        );

        let mut portal_snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 1_000);
        portal_snap.screen = ScreenState::InGame;
        portal_snap.map_id = Some(205);
        portal_snap.pos_x = Some(195);
        portal_snap.pos_y = Some(184);
        portal_snap.is_moving = false;
        for captured_at_ms in [1_000, 3_100, 5_200] {
            portal_snap.captured_at_ms = captured_at_ms;
            crate::test_support::assert_nav_walk_towards(&portal_snap,
                &navigate_to_npc(&crate::test_support::with_clear_terrain(&portal_snap),202,"Thỏ xám",None),195,178);
        }

        portal_snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 3);
        portal_snap.dialog_text = Some(
            "Hiện đang trong thời gian hoạt động Vận Tiêu, bạn bắt buộc phải chuyển trạng thái chiến đấu, xin mời chọn:"
                .to_string(),
        );
        portal_snap.dialog_options = vec![
            "Phe bảo vệ tiêu (chiến đấu 1)".to_string(),
            "Phe cướp tiêu (chiến đấu 2)".to_string(),
            "Phe cướp tiêu (chiến đấu 3)".to_string(),
        ];
        portal_snap.hp = Some(1);
        portal_snap.hp_max = Some(1_153);
        portal_snap.mp = Some(66);
        portal_snap.mp_max = Some(66);
        let mut guards = crate::guards::GuardPipeline::new();
        assert!(
            guards
                .evaluate(
                    &crate::test_support::with_clear_terrain(&portal_snap),
                    &InstanceUtilityConfig::default(),
                    Some("nv-phu"),
                    5_300,
                )
                .is_none(),
            "HP thấp không được để G2 chặn dialog hợp lệ đang chờ navigator xử lý"
        );
        assert!(matches!(
            navigate_to_npc(&crate::test_support::with_clear_terrain(&portal_snap), 202, "Thỏ xám", None),
            NavOutcome::Plan(StepPlan::EscalateUnknown { reason_code, .. }) if reason_code == "BLOCKED_BY_EVENT"
        ), "Vận Tiêu phải chặn; không được tự chọn phe chiến đấu");

        portal_snap.dialog_text = None;
        assert!(matches!(
            navigate_to_npc(&crate::test_support::with_clear_terrain(&portal_snap), 202, "Thỏ xám", None),
            NavOutcome::Plan(StepPlan::EscalateUnknown { reason_code, .. }) if reason_code == "BLOCKED_BY_EVENT"
        ), "Các lựa chọn phe PK không cấp quyền vượt gate");

        portal_snap.dialog_options[0] = "Lựa chọn chưa biết".to_string();
        assert!(matches!(
            navigate_to_npc(&crate::test_support::with_clear_terrain(&portal_snap), 202, "Thỏ xám", None),
            NavOutcome::Plan(StepPlan::EscalateUnknown { .. })
        ));

        portal_snap.map_id = Some(200);
        portal_snap.pos_x = Some(197);
        portal_snap.pos_y = Some(191);
        portal_snap.active_dialog_id = None;
        portal_snap.dialog_text = None;
        portal_snap.dialog_options.clear();
        let (_, hop_200) = catalogs
            .find_shortest_path_for_snapshot(&portal_snap, 202, false, &[])
            .expect("Phải có tuyến tiếp theo từ Biện Kinh tới Hạnh Hoa thôn");
        let hop_200_npc = hop_200
            .npcs
            .iter()
            .min_by_key(|npc| {
                let dx = i64::from(npc.x_map - portal_snap.pos_x.unwrap_or_default());
                let dy = i64::from(npc.y_map - portal_snap.pos_y.unwrap_or_default());
                dx * dx + dy * dy
            })
            .expect("Hop kế tiếp phải có tọa độ trung chuyển");
        assert_ne!(
            (hop_200_npc.x_map, hop_200_npc.y_map),
            (hop_205.npcs[0].x_map, hop_205.npcs[0].y_map),
            "Sau khi đổi map phải chọn tọa độ trung chuyển mới"
        );
        crate::test_support::assert_nav_walk_towards(&portal_snap,
            &navigate_to_npc(&crate::test_support::with_clear_terrain(&portal_snap),202,"Thỏ xám",None),
            hop_200_npc.x_map,hop_200_npc.y_map);

        portal_snap.map_id = Some(201);
        portal_snap.pos_x = Some(199);
        portal_snap.pos_y = Some(173);
        crate::test_support::assert_nav_walk_towards(&portal_snap,
            &navigate_to_npc(&crate::test_support::with_clear_terrain(&portal_snap),202,"Thỏ xám",None),175,198);

        let mut walker = AntiStuckWalker::new();
        let _ = walker.plan_step(205, 211, 190, 211, 190, 1_000);
        assert!(matches!(
            walker.plan_step(205, 211, 190, 211, 190, 3_001),
            QuestAction::NudgeMove { .. }
        ));

        let util = InstanceUtilityConfig::default();
        let mission = ActiveMission {
            mission_id: 2003,
            step_id: Some(1),
            progress_current: 0,
            progress_target: 10,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 1_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(308);
        snap.pos_x = Some(184);
        snap.pos_y = Some(192);
        snap.target_monster_name = Some("Thỏ xám".to_string());
        snap.active_missions.push(ActiveMission {
            mission_id: 2003,
            step_id: Some(1),
            progress_current: 0,
            progress_target: 10,
            hyperlink_payload: None,
        });
        let mut tracker = CombatTracker::new();
        let _ = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U62", &mut tracker);
        snap.captured_at_ms = 4_001;
        assert!(matches!(
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U62", &mut tracker),
            StepPlan::Execute(QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. })
        ));

        snap.active_missions[0].progress_current = 10;
        let prof = mk_profile("ld-1", 1, "LDPlayer-1");
        assert!(matches!(
            sumon_daily::plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::Execute(_)
        ));
    }

    #[test]
    fn u63_plugin_defaults_and_per_device_isolation() {
        let ld0 = InstanceProfile {
            extensions: serde_json::json!({
                "utilities": { "page2": { "plugin": {
                    "plugin_range": 1500,
                    "loot_equipment": false,
                    "loot_items": false,
                    "move_to_loot": false,
                    "chase_target": false,
                    "around_point": true,
                    "attack_boss": true,
                    "use_xaphu_sect_escort": false,
                    "use_return_charm": false,
                    "use_than_hanh_bao_dien": false,
                    "skill_setting_enabled": false
                }}}
            }),
            ..mk_profile("ld-0", 0, "LDPlayer-0")
        };
        let ld1 = InstanceProfile {
            extensions: serde_json::json!({
                "utilities": { "page2": { "plugin": {
                    "plugin_range": 2500,
                    "loot_equipment": true,
                    "loot_items": true,
                    "move_to_loot": true,
                    "chase_target": true,
                    "around_point": false,
                    "attack_boss": false,
                    "use_xaphu_sect_escort": true,
                    "use_return_charm": true,
                    "use_than_hanh_bao_dien": true,
                    "auto_bind_basic_skill": true,
                    "skills": [{ "name": "Hư Không Kiếm", "slot": 1, "level": 1 }]
                }}}
            }),
            ..mk_profile("ld-1", 1, "LDPlayer-1")
        };
        let cfg0 = InstanceUtilityConfig::from_extensions(&ld0.extensions);
        let cfg1 = InstanceUtilityConfig::from_extensions(&ld1.extensions);
        assert_eq!(cfg0.plugin_range, 1500);
        assert!(!cfg0.loot_equipment);
        assert!(!cfg0.loot_items);
        assert!(!cfg0.move_to_loot);
        assert!(!cfg0.chase_target);
        assert!(cfg0.around_point);
        assert!(cfg0.attack_boss);
        assert!(!cfg0.use_xaphu_sect_escort);
        assert!(!cfg0.use_return_charm);
        assert!(!cfg0.use_than_hanh_bao_dien);
        // `skill_setting_enabled: false` phải KHÔNG tắt `auto_bind_basic_skill` mặc định
        assert!(cfg0.auto_bind_basic_skill);

        assert_eq!(cfg1.plugin_range, 2000);
        assert!(cfg1.loot_equipment);
        assert!(cfg1.loot_items);
        assert!(cfg1.move_to_loot);
        assert!(cfg1.chase_target);
        assert!(cfg1.use_xaphu_sect_escort);
        assert!(cfg1.use_return_charm);
        assert!(cfg1.use_than_hanh_bao_dien);
        assert!(cfg1.auto_bind_basic_skill);
        assert_eq!(cfg1.plugin_skills.len(), 1);
        assert_eq!(InstanceUtilityConfig::default().plugin_range, 2000);
        assert!(InstanceUtilityConfig::default().auto_bind_basic_skill);
    }

    #[test]
    fn u65_death_recovery_flow_revive_modal_meditate_and_resume_spec09() {
        use crate::guards::GuardPipeline;
        use crate::plugins::side_quest::SideQuestPlugin;
        use crate::plugins::QuestPlugin;
        use crate::recovery::{DeathDecision, DeathRecoveryFlow};
        use atfarm_contracts::{ActiveMission, BagItemSnapshot, GuardKind};

        let util = InstanceUtilityConfig::default();
        let mut guards = GuardPipeline::new();
        let mut death_flow = DeathRecoveryFlow::new();
        let prof = mk_profile("ld-1", 1, "LDPlayer-1");

        // 1) Nhân vật đang hiện hộp thoại "Bạn đã bị trọng thương!" (HP có thể vẫn là 1)
        let mut snap = crate::test_support::snapshot(3718, 0xCB35_B000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(205);
        snap.pos_x = Some(195);
        snap.pos_y = Some(184);
        snap.hp = Some(1);
        snap.hp_max = Some(1153);
        snap.mp = Some(66);
        snap.mp_max = Some(66);
        snap.is_revive_modal_open = true;
        snap.active_missions.push(ActiveMission {
            mission_id: 1827,
            step_id: Some(1),
            progress_current: 10,
            progress_target: 10,
            hyperlink_payload: None,
        });
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 10,
            place: 2,
            genre: 2,
            detail: 0,
            count: 10,
            name: "Đuôi Thỏ".to_string(),
            ..Default::default()
        });

        let g0 = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-phu"), 10_000)
            .expect("G0Death phải kích hoạt khi is_revive_modal_open=true");
        assert_eq!(g0.kind, GuardKind::G0Death);

        let (dec1, _) = death_flow.handle_death(&crate::test_support::with_clear_terrain(&snap), "nv-phu", true, &util, 10_000);
        assert_eq!(dec1, DeathDecision::RespawnInTown { death_count_10m: 1 });

        // 2) Sau khi bấm Về thành -> về Biện Kinh (200), hết modal, HP thấp -> G2Meditate hồi máu
        snap.is_revive_modal_open = false;
        snap.is_dead = false;
        snap.map_id = Some(200);
        snap.pos_x = Some(170);
        snap.pos_y = Some(180);
        snap.hp = Some(300);
        death_flow.on_alive();
        let g2 = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-phu"), 11_000)
            .expect("G2Meditate phải hồi HP sau khi về thành");
        assert_eq!(g2.kind, GuardKind::G2Meditate);
        assert_eq!(g2.action, Some(QuestAction::NativeMeditate));

        // 3) Hồi đủ >= 85% HP -> đứng dậy và tiếp tục nhiệm vụ 1827 (10/10 Đuôi Thỏ -> đi tới Thủ khố)
        snap.is_meditating = true;
        snap.hp = Some(1000);
        let stand = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-phu"), 15_000)
            .expect("Đứng dậy sau khi hồi >= 85% HP");
        assert_eq!(stand.kind, GuardKind::G2Meditate);
        snap.is_meditating = false;
        assert!(guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-phu"), 16_000)
            .is_none());

        let side_plugin = SideQuestPlugin::new();
        let resume_plan = side_plugin.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert!(
            matches!(resume_plan, StepPlan::Execute(QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. })),
            "Sau khi hồi phục phải tiếp tục định tuyến tới Thủ khố trả #1827"
        );

        // 4) Bảo toàn chống vòng lặp chết >= 3 lần / 10 phút
        let mut loop_snap = snap.clone();
        loop_snap.is_dead = true;
        death_flow.on_alive();
        let (d2, _) = death_flow.handle_death(&crate::test_support::with_clear_terrain(&loop_snap), "nv-sumon", false, &util, 20_000);
        assert_eq!(d2, DeathDecision::RespawnInTown { death_count_10m: 2 });
        death_flow.on_alive();
        let (d3, _) = death_flow.handle_death(&crate::test_support::with_clear_terrain(&loop_snap), "nv-sumon", false, &util, 30_000);
        assert!(matches!(
            d3,
            DeathDecision::StopNeedsAttention {
                death_count_10m: 3,
                ..
            }
        ));
    }

    #[test]
    fn u66_hp_mp_potion_priority_and_out_of_combat_meditate() {
        use crate::guards::GuardPipeline;
        use atfarm_contracts::{
            BagItemSnapshot, GuardKind, InstanceUtilityConfig, MonsterSnapshot, QuestAction,
        };

        let mut util = InstanceUtilityConfig {
            hp_potion_priority: vec!["Bạch Vân tán".to_string(), "Kim Sáng Tán".to_string()],
            mp_potion_priority: vec!["Đại Hoàn đơn".to_string(), "Tiểu Hoàn đơn".to_string()],
            ..InstanceUtilityConfig::default()
        };

        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(202);
        snap.pos_x = Some(190);
        snap.pos_y = Some(175);
        snap.hp = Some(400);
        snap.hp_max = Some(1000);
        snap.mp = Some(30);
        snap.mp_max = Some(100);
        snap.bag_items = vec![
            BagItemSnapshot {
                n_idx: 11,
                count: 3,
                place: 2,
                genre: 2,
                name: "Tàng Hồng Hoa".to_string(),
                ..Default::default()
            },
            BagItemSnapshot {
                n_idx: 12,
                count: 3,
                place: 2,
                genre: 2,
                name: "Kim Sáng Tán".to_string(),
                ..Default::default()
            },
            BagItemSnapshot {
                n_idx: 13,
                count: 3,
                place: 2,
                genre: 2,
                name: "Bạch Vân tán".to_string(),
                ..Default::default()
            },
            BagItemSnapshot {
                n_idx: 14,
                count: 3,
                place: 2,
                genre: 2,
                name: "Tiểu Hoàn đơn".to_string(),
                ..Default::default()
            },
            BagItemSnapshot {
                n_idx: 15,
                count: 3,
                place: 2,
                genre: 2,
                name: "Đại Hoàn đơn".to_string(),
                ..Default::default()
            },
        ];

        // 1) In combat / hostile within <= 8 tiles -> drinks highest priority HP potion (#13 Bạch Vân tán)
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 9001,
            npc_index: 5,
            kind: 0,
            hp: 100,
            hp_max: 100,
            map_id: 202,
            pos_x: 192,
            pos_y: 175,
            name: "Thiết Giáp Trùng".to_string(),
        });
        let mut guards = GuardPipeline::new();
        let g_hp = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 10_000)
            .expect("G1 phải dùng bình máu ưu tiên #1");
        assert_eq!(g_hp.kind, GuardKind::G1EmergencyPotion);
        assert_eq!(g_hp.action, Some(QuestAction::NativeUseItem { n_idx: 13 }));

        // HP cooldown must not starve an independently eligible MP medicine.
        let g_mp = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 10_800)
            .unwrap();
        assert_eq!(g_mp.action, Some(QuestAction::NativeUseItem { n_idx: 15 }));

        // Neither resource sends again inside its own cooldown.
        snap.hp = Some(900);
        assert!(guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 11_600)
            .is_none());

        // Disabling medicines leaves the separate out-of-combat meditation policy.
        util.auto_use_hp_potion = false;
        util.auto_use_mp_potion = false;
        snap.nearby_monsters.clear();
        snap.in_combat = false;
        snap.hp = Some(400);
        let g_med = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 14_000)
            .expect("Rời giao tranh phải ưu tiên Ngồi Thiền");
        assert_eq!(g_med.kind, GuardKind::G2Meditate);
        assert_eq!(g_med.action, Some(QuestAction::NativeMeditate));
    }

    #[test]
    fn u67_pk_mode_luyen_cong_enforce_and_idempotent() {
        use crate::guards::GuardPipeline;
        use atfarm_contracts::{GuardKind, InstanceUtilityConfig, PkMode, QuestAction};

        let util = InstanceUtilityConfig::default();
        assert!(util.enforce_pk_mode);
        assert_eq!(util.target_pk_mode(), PkMode::LuyenCong);

        let mut guards = GuardPipeline::new();
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.device_id = "u67-pk".into();
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(312);
        snap.hp = Some(1000);
        snap.hp_max = Some(1000);
        snap.mp = Some(66);
        snap.mp_max = Some(66);

        // 1) PK mode != LuyenCong -> switch to LuyenCong
        snap.pk_mode = Some(PkMode::Fight);
        let trigger = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 10_000)
            .expect("G3 phải chuyển PK về Luyện Công");
        assert_eq!(trigger.kind, GuardKind::G3PkPeace);
        assert_eq!(
            trigger.action,
            Some(QuestAction::SetPkMode {
                mode: PkMode::LuyenCong
            })
        );

        // 2) Already LuyenCong -> idempotent (None)
        snap.pk_mode = Some(PkMode::LuyenCong);
        assert!(guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 11_000)
            .is_none());

        let legacy = InstanceUtilityConfig {
            pk_mode_target: "slaughter".into(), ..util
        };
        assert!(guards.evaluate(&crate::test_support::with_clear_terrain(&snap),
            &legacy, Some("nv-sumon"), 12_000).is_none());
        snap.pk_mode = Some(PkMode::Fight);
        assert_eq!(guards.evaluate(&crate::test_support::with_clear_terrain(&snap),
            &legacy, Some("nv-sumon"), 13_000).unwrap().action,
            Some(QuestAction::SetPkMode { mode: PkMode::LuyenCong }));
        for now in [13_200, 14_000, 17_999, 18_000] {
            assert_eq!(guards.evaluate(&crate::test_support::with_clear_terrain(&snap),
                &legacy, Some("nv-sumon"), now).unwrap().action, None);
        }
        assert_eq!(guards.take_pending_incident().unwrap().0, "TRAINING_MODE_ACK_TIMEOUT");
        snap.pk_mode = Some(PkMode::LuyenCong);
        assert!(guards.evaluate(&crate::test_support::with_clear_terrain(&snap),
            &legacy, Some("nv-sumon"), 18_200).is_none());
    }

    #[test]
    fn u68_plugin_bootstrap_runs_once_and_skips_when_already_configured() {
        use crate::missions::kht2::sect_join::vodang::SKILL_VODANG_KY_KINH;
        use crate::missions::kht2::common::plugin_bootstrap::PluginBootstrapState;
        use atfarm_contracts::{InstanceUtilityConfig, LearnedSkillSnapshot, QuestAction};

        let util = InstanceUtilityConfig::default();
        let mut boot = PluginBootstrapState::new();

        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.role_name = Some("AutoTinhVippro".to_string());
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.learned_skills = vec![
            LearnedSkillSnapshot {
                skill_id: u32::from(SKILL_VODANG_KY_KINH),
                level: 1,
            },
            LearnedSkillSnapshot {
                skill_id: 148,
                level: 1,
            },
        ];

        // 1) Unconfigured shortcut -> binds Võ Đang Tục Gia basic skill once
        let first = boot.plan_bootstrap(&crate::test_support::with_clear_terrain(&snap), &util);
        assert_eq!(
            first,
            Some(StepPlan::Execute(QuestAction::NativeSetShortcutSkill {
                skill_id: SKILL_VODANG_KY_KINH,
                is_right: true,
            }))
        );
        assert!(!boot.is_bootstrapped(&crate::test_support::with_clear_terrain(&snap)));

        // A dispatch is pending until RAM confirms the exact right skill.
        assert!(matches!(boot.plan_bootstrap(&snap, &util), Some(StepPlan::WaitObserving { .. })));
        snap.right_skill_id = Some(SKILL_VODANG_KY_KINH);
        assert!(boot.plan_bootstrap(&crate::test_support::with_clear_terrain(&snap), &util).is_none());
        assert!(boot.is_bootstrapped(&snap));

        // 3) Fresh character already having right_skill_id configured -> 0 actions
        let mut boot2 = PluginBootstrapState::new();
        snap.right_skill_id = Some(SKILL_VODANG_KY_KINH);
        assert!(boot2.plan_bootstrap(&crate::test_support::with_clear_terrain(&snap), &util).is_none());
        assert!(boot2.is_bootstrapped(&crate::test_support::with_clear_terrain(&snap)));
    }

    #[test]
    fn u69_auto_chain_next_sumon_and_zero_ui_levelup() {
        use crate::missions::kht2::common::stat_levelup::plan_levelup_if_ready;
        use crate::missions::kht2::sect_quest::sumon_daily::plan_sumon_step;
        use atfarm_contracts::{QuestAction, DIALOG_ID_MSGSEL_BASE};

        let profile = mk_profile("ld-1", 1, "LDPlayer-1");

        // 1) Just turned in #1666 at Tử Hạc chân nhân -> dialog "Tìm Bần đạo có việc gì?"
        // must immediately select "Ta muốn cống hiến cho sư môn (nhiệm vụ sư môn)" to chain next quest.
        let mut snap = crate::test_support::snapshot(4148, 0xCB27_9000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(10);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.exp = Some(5175);
        snap.exp_next_level = Some(1500);
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 3);
        snap.dialog_text = Some("Tử Hạc chân nhân: Tìm Bần đạo có việc gì?".to_string());
        snap.dialog_options = vec![
            "Ta muốn cống hiến cho sư môn (nhiệm vụ sư môn)".to_string(),
            "Ta muốn tra xem độ cống hiến".to_string(),
            "Ta muốn tìm hiểu độ cống hiến sư môn".to_string(),
        ];

        let plan = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &profile);
        assert_eq!(
            plan,
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 3,
                option_index: 0,
            })
        );

        // 2) Enough EXP (5175 >= 1500) -> Zero-UI NativeLevelUp fires immediately
        snap.active_dialog_id = None;
        let lv_plan = plan_levelup_if_ready(&crate::test_support::with_clear_terrain(&snap), &profile, 11);
        assert_eq!(lv_plan, Some(StepPlan::Execute(QuestAction::NativeLevelUp)));
    }

    #[test]
    fn u70_hp_mp_and_pk_mode_per_device_isolation() {
        use atfarm_contracts::{InstanceUtilityConfig, PkMode};

        let ld0_ext = serde_json::json!({
            "utilities": {
                "page1": {
                    "enforce_pk_mode": true,
                    "pk_mode_target": "luyen_cong"
                },
                "page2": {
                    "hp_mp_enabled": true,
                    "hp_mp": {
                        "auto_use_hp_potion": true,
                        "hp_potion_threshold_pct": 55,
                        "hp_potion_priority": ["Bạch Vân tán", "Kim Sáng Tán"],
                        "auto_use_mp_potion": true,
                        "mp_potion_threshold_pct": 45,
                        "mp_potion_priority": ["Đại Hoàn đơn"]
                    }
                }
            }
        });
        let ld1_ext = serde_json::json!({
            "utilities": {
                "page1": {
                    "enforce_pk_mode": true,
                    "pk_mode_target": "peace"
                },
                "page2": {
                    "hp_mp_enabled": true,
                    "hp_mp": {
                        "auto_use_hp_potion": false,
                        "hp_potion_threshold_pct": 30,
                        "hp_potion_priority": ["Kim Sáng Tán"],
                        "auto_use_mp_potion": true,
                        "mp_potion_threshold_pct": 60,
                        "mp_potion_priority": ["Tiểu Hoàn đơn"]
                    }
                }
            }
        });

        let c0 = InstanceUtilityConfig::from_extensions(&ld0_ext);
        let c1 = InstanceUtilityConfig::from_extensions(&ld1_ext);

        assert_eq!(c0.target_pk_mode(), PkMode::LuyenCong);
        assert_eq!(c1.target_pk_mode(), PkMode::Peace);
        assert!(c0.auto_use_hp_potion);
        assert!(!c1.auto_use_hp_potion);
        assert_eq!(c0.hp_potion_threshold_pct, 55);
        assert_eq!(c1.hp_potion_threshold_pct, 30);
        assert_eq!(c0.hp_potion_priority, vec!["Bạch Vân tán", "Kim Sáng Tán"]);
        assert_eq!(c1.hp_potion_priority, vec!["Kim Sáng Tán"]);
        assert_eq!(c0.mp_potion_priority, vec!["Đại Hoàn đơn"]);
        assert_eq!(c1.mp_potion_priority, vec!["Tiểu Hoàn đơn"]);
    }

    #[test]
    fn u71_universal_quest_resolver_heo_rung_and_diacritic_tolerance() {
        use crate::missions::kht2::common::universal_quest_resolver::{
            match_target_monster_name, resolve_active_quest_objective, QuestKind,
            QuestObjectiveType,
        };
        use atfarm_contracts::ActiveMission;

        // Diacritic-insensitive + color-tag-safe matching
        assert!(match_target_monster_name("Heo rừng", "heo rung"));
        assert!(match_target_monster_name("<color=green>Heo rừng</color>", "Heo Rừng"));
        assert!(match_target_monster_name("Thiết Giáp Trùng", "thiet giap trung"));
        assert!(match_target_monster_name("Thỏ xám", "tho xam"));
        assert!(!match_target_monster_name("Ong vàng", "Heo rừng"));

        // Dynamic resolution of Sư Môn #1602 (Heo rừng) even while standing in Thiếu Lâm (204)
        // with stale KTask[2951] = 6 (Thiết Giáp Trùng) -> MUST route to open hunting field Hạnh Hoa thôn (202)!
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.map_id = Some(204);
        snap.pos_x = Some(220);
        snap.pos_y = Some(220);
        snap.ktask_vars.insert(2951, 6);
        let m1602 = ActiveMission {
            mission_id: 1602,
            step_id: Some(0),
            progress_current: 0,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let resolved = resolve_active_quest_objective(&crate::test_support::with_clear_terrain(&snap), &m1602, None)
            .expect("must resolve mission 1602 dynamically");
        assert_eq!(resolved.quest_kind, QuestKind::SumonQuest);
        assert_eq!(resolved.objective_type, QuestObjectiveType::KillMonster);
        assert!(match_target_monster_name(&resolved.target_name, "Heo rừng"));
        assert_eq!(
            resolved.target_map_id,
            Some(202),
            "Heo rừng must resolve to open hunting field Hạnh Hoa thôn (202), not safe Thiếu Lâm (204)"
        );

        // Also resolves arbitrary unhardcoded tracker text dynamically
        let custom_mission = ActiveMission {
            mission_id: 99999,
            step_id: Some(0),
            progress_current: 2,
            progress_target: 10,
            hyperlink_payload: None,
        };
        let custom = resolve_active_quest_objective(
            &crate::test_support::with_clear_terrain(&snap),
            &custom_mission,
            Some("Nhiệm vụ phụ: tiêu diệt <ActionPoint=Ong vàng,talk>Ong vàng</ActionPoint>"),
        )
        .expect("must resolve arbitrary tracker mission dynamically");
        assert_eq!(custom.quest_kind, QuestKind::SideQuest);
        assert_eq!(custom.objective_type, QuestObjectiveType::KillMonster);
        assert!(match_target_monster_name(&custom.target_name, "Ong vàng"));
    }

    #[test]
    fn u72_full_npcpool_high_slot_and_combat_interrupt_on_sight() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{
            ActiveMission, InstanceUtilityConfig, MonsterSnapshot, QuestAction,
        };

        let util = InstanceUtilityConfig {
            auto_bind_basic_skill: false,
            chase_target: true,
            ..Default::default()
        };

        // Player is actively patrolling (`is_moving == true`) at (185, 180) on Map 202.
        // A high-slot (>256) `Heo rừng` appears right nearby at (190, 182) (dist=7, within sight).
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.map_id = Some(202);
        snap.pos_x = Some(185);
        snap.pos_y = Some(180);
        snap.is_moving = true;
        snap.right_skill_id = Some(147);
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 55001,
            npc_index: 312, // High slot > 256!
            kind: 0,
            name: "Heo rừng".to_string(),
            map_id: 202,
            pos_x: 190,
            pos_y: 182,
            hp: 400,
            hp_max: 400,
        });
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 55002,
            npc_index: 410,
            kind: 0,
            name: "Heo rừng".to_string(),
            map_id: 202,
            pos_x: 198,
            pos_y: 190,
            hp: 400,
            hp_max: 400,
        });
        let mission = ActiveMission {
            mission_id: 1602,
            step_id: Some(0),
            progress_current: 0,
            progress_target: 30,
            hyperlink_payload: None,
        };

        let mut tracker = CombatTracker::new();
        // Tick 1: Immediately interrupts patrol to lock nearest high-slot Heo rừng (#55001, slot 312)
        let step1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "Sư Môn", &mut tracker);
        assert_eq!(
            step1,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 55001,
                npc_index: 312,
            })
        );

        // Tick 2: Still `is_moving == true` from previous patrol -> MUST interrupt immediately with walk toward (190, 182)
        snap.captured_at_ms = 10_200;
        let step2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "Sư Môn", &mut tracker);
        crate::test_support::assert_walk_towards(&snap,&step2,190,182);
    }

    #[test]
    fn u73_silent_levelup_zero_popup_and_zero_ui_stat_alloc() {
        use crate::missions::kht2::common::stat_levelup::{
            is_silent_levelup_complete, plan_levelup_if_ready, plan_stat_allocation_if_needed,
        };
        use atfarm_contracts::QuestAction;

        let mut profile = mk_profile("ld-1", 1, "LDPlayer-1");
        profile.extensions = serde_json::json!({
            "auto_level_up": true,
            "stat_allocation_plan": {
                "enabled": true,
                "strength": 4,
                "agility": 1,
                "energy": 0,
                "vitality": 3,
                "dexterity": 0
            }
        });

        let mut before = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        before.screen = ScreenState::InGame;
        before.level = Some(13);
        before.exp = Some(4200);
        before.exp_next_level = Some(4000);
        before.active_dialog_id = None;

        // Triggers NativeLevelUp (which silently confirms KUiMsgSel inside KCoreShell::Breathe)
        let step = plan_levelup_if_ready(&crate::test_support::with_clear_terrain(&before), &profile, 70);
        assert_eq!(step, Some(StepPlan::Execute(QuestAction::NativeLevelUp)));

        let mut after = before.clone();
        after.level = Some(14);
        after.exp = Some(200);
        after.exp_next_level = Some(5000);
        after.stat_points_free = Some(5);
        after.active_dialog_id = None; // Zero confirmation popup left open!

        assert!(is_silent_levelup_complete(&crate::test_support::with_clear_terrain(&before), &crate::test_support::with_clear_terrain(&after)));

        // Follow-up Zero-UI stat allocation runs cleanly with no popup
        let stat_step = plan_stat_allocation_if_needed(&crate::test_support::with_clear_terrain(&after), &profile);
        assert!(matches!(
            stat_step,
            Some(StepPlan::Execute(QuestAction::NativeAllocateStat { .. }))
        ));
    }

    #[test]
    fn u74_spec11_regression_preserves_heo_rung_and_previous_catalogs() {
        use crate::missions::kht2::common::combat_and_loot::MonsterSpawnsCatalog;

        let kb = MonsterSpawnsCatalog::global();
        // Heo rừng -> Hạnh Hoa thôn (202)
        let (_, map_heo, _, _) = kb
            .find_combat_target(1602, Some("Heo rừng"), Some(6), Some(204))
            .expect("Heo rừng target");
        assert_eq!(map_heo, 202);
        // Thiết Giáp Trùng -> Hạnh Hoa thôn (202)
        let (_, map_tgt, _, _) = kb
            .find_combat_target(1666, Some("Thiết Giáp Trùng"), Some(6), Some(202))
            .expect("Thiết Giáp Trùng target");
        assert_eq!(map_tgt, 202);
        // Thỏ xám (#1827) -> Nam Biện Kinh (201) when near Biện Kinh
        let (_, map_tho, _, _) = kb
            .find_combat_target(1827, Some("Thỏ xám"), Some(6), Some(200))
            .expect("Thỏ xám target");
        assert_eq!(map_tho, 201);
    }

    #[test]
    fn u75_mission_plugin_binding_sumon_1602_never_leaks_to_side_quest() {
        use crate::plugins::{MainQuestPlugin, ProbeResult, QuestPlugin, SideQuestPlugin, SumonQuestPlugin};
        use crate::scheduler::{PriorityScheduler, ScheduleDecision};
        use atfarm_contracts::{ActiveMission, InstanceTaskToggle, TaskRuntimeStatus};
        use std::sync::Arc;

        let mut profile = mk_profile("ld-1", 1, "LDPlayer-1");
        profile.tasks = vec![
            InstanceTaskToggle {
                task_id: "nv-chinhtuyen".to_string(),
                enabled: true,
                status: "NOT_STARTED".to_string(),
            },
            InstanceTaskToggle {
                task_id: "nv-sumon".to_string(),
                enabled: true,
                status: "NOT_STARTED".to_string(),
            },
            InstanceTaskToggle {
                task_id: "nv-phu".to_string(),
                enabled: true,
                status: "NOT_STARTED".to_string(),
            },
        ];

        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(202);
        snap.pos_x = Some(192);
        snap.pos_y = Some(173);
        snap.ktask_vars.insert(1, 25); // Newbie main quest completed
        snap.ktask_vars.insert(336, 4);
        snap.target_monster_name = Some("Heo rừng".to_string());
        snap.active_missions.push(ActiveMission {
            mission_id: 1602,
            step_id: Some(0),
            progress_current: 5,
            progress_target: 30,
            hyperlink_payload: None,
        });

        let main_plugin = Arc::new(MainQuestPlugin::new());
        let sumon_plugin = Arc::new(SumonQuestPlugin::new());
        let side_plugin = Arc::new(SideQuestPlugin::new());

        // Strict QuestKind ownership
        assert!(!SideQuestPlugin::is_side_mission_id(1602));
        assert!(!MainQuestPlugin::is_main_mission_id(1602));
        assert!(crate::missions::kht2::sect_quest::sumon_daily::is_sumon_mission_id(1602));
        assert!(matches!(
            side_plugin.probe_progress(&crate::test_support::with_clear_terrain(&snap), &profile),
            ProbeResult::ReadyToStart
        ));
        assert_eq!(
            sumon_plugin.probe_progress(&crate::test_support::with_clear_terrain(&snap), &profile),
            ProbeResult::InProgress {
                step_label: "Heo rừng 5/30".to_string(),
            }
        );

        let mut sched = PriorityScheduler::new();
        sched.register_plugin(main_plugin);
        sched.register_plugin(sumon_plugin);
        sched.register_plugin(side_plugin);

        let outcome = sched.schedule(&crate::test_support::with_clear_terrain(&snap), &profile);
        assert!(
            matches!(
                outcome.decision,
                ScheduleDecision::RunTask { ref task_id, .. } if task_id == "nv-sumon"
            ),
            "Expected nv-sumon to own active #1602, got {:?}",
            outcome.decision
        );
        let sumon_status = outcome
            .probed_statuses
            .iter()
            .find(|s| s.task_id == "nv-sumon")
            .expect("nv-sumon status");
        assert_eq!(sumon_status.status, TaskRuntimeStatus::Running);
        assert_eq!(sumon_status.detail.as_deref(), Some("Heo rừng 5/30"));
        let side_status = outcome
            .probed_statuses
            .iter()
            .find(|s| s.task_id == "nv-phu")
            .expect("nv-phu status");
        assert_ne!(side_status.status, TaskRuntimeStatus::Running);
    }

    #[test]
    fn u76_combat_near_target_no_false_blacklist_and_self_unstick() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{
            ActiveMission, InstanceUtilityConfig, MonsterSnapshot, QuestAction,
        };

        let util = InstanceUtilityConfig {
            auto_bind_basic_skill: false,
            chase_target: true,
            ..Default::default()
        };
        let mission = ActiveMission {
            mission_id: 1602,
            step_id: Some(0),
            progress_current: 5,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.map_id = Some(202);
        snap.pos_x = Some(184);
        snap.pos_y = Some(173);
        snap.right_skill_id = Some(147);
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 66001,
            npc_index: 120,
            kind: 0,
            name: "Heo rừng".to_string(),
            map_id: 202,
            pos_x: 192, // dist = 8 (> ATTACK_RANGE=3, <= 10)
            pos_y: 173,
            hp: 400,
            hp_max: 400,
        });

        let mut tracker = CombatTracker::new();
        // Tick 1: select near Heo rừng
        let s1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "Sư Môn", &mut tracker);
        assert_eq!(
            s1,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 66001,
                npc_index: 120,
            })
        );
        // Tick 2..3: walking > 5 seconds before reaching attack range MUST NOT blacklist!
        snap.captured_at_ms = 11_000;
        let s2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "Sư Môn", &mut tracker);
        crate::test_support::assert_walk_towards(&snap,&s2,192,173);
        snap.captured_at_ms = 16_500;
        snap.pos_x = Some(189); // still dist = 3 -> now in melee range!
        let s3 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "Sư Môn", &mut tracker);
        assert!(
            matches!(s3, StepPlan::Execute(QuestAction::NativeAttackBurst { repeats: 3, .. })),
            "walking time must never trigger false blacklist; must attack immediately on reaching range"
        );
        assert!(!tracker.is_blacklisted(66001, 16_500));

        // B10: a temporary dwID lease cannot be bypassed by nearest-target nudges.
        let mut tracker2 = CombatTracker::new();
        tracker2.mark_blacklisted_for_test(66001, 20_000);
        snap.captured_at_ms = 20_500;
        snap.pos_x = Some(190);
        let unstick =
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "Sư Môn", &mut tracker2);
        assert!(!matches!(unstick, StepPlan::Execute(QuestAction::NudgeMove { .. }
            | QuestAction::NativeSelectNpc { npc_id:66001, .. })));
        assert!(tracker2.is_blacklisted(66001,20_500));
        // Only expiration makes the same identity eligible again.
        snap.captured_at_ms = 40_001;
        let retry =
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "Sư Môn", &mut tracker2);
        assert_eq!(
            retry,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 66001,
                npc_index: 120,
            })
        );
    }

    #[test]
    fn u77_proactive_hp_mp_potion_no_dead_zone() {
        use crate::guards::GuardPipeline;
        use atfarm_contracts::{
            BagItemSnapshot, GuardKind, InstanceUtilityConfig, MonsterSnapshot, QuestAction,
        };

        let util = InstanceUtilityConfig {
            auto_use_hp_potion: true,
            hp_potion_threshold_pct: 50,
            hp_potion_priority: vec!["Kim Sáng Tán".to_string(), "Bạch Vân tán".to_string()],
            auto_use_mp_potion: true,
            mp_potion_threshold_pct: 50,
            mp_potion_priority: vec!["Tiểu Hoàn đơn".to_string()],
            auto_buy_hp_potion: false,
            auto_buy_mp_potion: false,
            ..Default::default()
        };

        // HP = 42% on open field Map 202, in_combat = false, monster 6 tiles away -> MUST drink HP potion!
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(202);
        snap.pos_x = Some(192);
        snap.pos_y = Some(173);
        snap.hp = Some(420);
        snap.hp_max = Some(1000);
        snap.mp = Some(80);
        snap.mp_max = Some(100);
        snap.in_combat = false;
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 77001,
            npc_index: 44,
            kind: 0,
            name: "Heo rừng".to_string(),
            map_id: 202,
            pos_x: 198, // 6 tiles away
            pos_y: 173,
            hp: 400,
            hp_max: 400,
        });
        snap.bag_items = vec![
            BagItemSnapshot {
                n_idx: 29,
                place: 2,
                genre: 1,
                count: 15,
                name: "Kim Sáng Tán".to_string(),
                ..Default::default()
            },
            BagItemSnapshot {
                n_idx: 30,
                place: 2,
                genre: 1,
                count: 10,
                name: "Tiểu Hoàn đơn".to_string(),
                ..Default::default()
            },
        ];

        let mut guards = GuardPipeline::new();
        let hp_trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 10_000)
            .expect("must proactively drink HP potion at 42% even with in_combat=false");
        assert_eq!(hp_trig.kind, GuardKind::G1EmergencyPotion);
        assert_eq!(hp_trig.action, Some(QuestAction::NativeUseItem { n_idx: 29 }));

        // After 1.2s cooldown with HP safe and MP = 40% -> proactively drinks MP potion
        snap.hp = Some(900);
        snap.mp = Some(40);
        let mp_trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 11_300)
            .expect("must proactively drink MP potion after 1.2s cooldown");
        assert_eq!(mp_trig.kind, GuardKind::G1EmergencyPotion);
        assert_eq!(mp_trig.action, Some(QuestAction::NativeUseItem { n_idx: 30 }));

        // Missing medicine never consumes a return charm or interrupts combat.
        snap.hp = Some(300);
        snap.mp = Some(90);
        snap.in_combat = true;
        snap.bag_items = vec![BagItemSnapshot {
            n_idx: 40,
            place: 2,
            genre: 2,
            detail: 5,
            count: 2,
            name: "Thổ Địa Phù".to_string(),
            ..Default::default()
        }];
        assert!(guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 13_000)
            .is_none());
    }

    #[test]
    fn u78_auto_buy_potions_at_medicine_shop_and_insufficient_gold_guard() {
        use crate::guards::GuardPipeline;
        use atfarm_contracts::{
            ActiveMission, BagItemSnapshot, GuardKind, InstanceUtilityConfig, QuestAction,
            ShopItemSnapshot,
        };

        let util = InstanceUtilityConfig {
            auto_buy_hp_potion: true,
            hp_potion_min_count: 5,
            hp_potion_buy_qty: 30,
            auto_buy_mp_potion: true,
            mp_potion_min_count: 5,
            mp_potion_buy_qty: 20,
            buy_dai_hoan_don: false,
            buy_bach_van_tan: false,
            buy_ngoc_linh_tan: false,
            medicine_shop_mode: "nearest_medicine_shop".to_string(),
            auto_equip_buy_weapon: false,
            auto_equip_best_gear: false,
            ..Default::default()
        };

        // 1) In Hạnh Hoa thôn (202) with 3 HP potions (<=5) & 0 MP potions (<=5) and Tàng Hồng Hoa (ignored!) -> routes to Biện Kinh (200) Chủ Dược điếm
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.map_id = Some(202);
        snap.pos_x = Some(192);
        snap.pos_y = Some(173);
        snap.hp = Some(1000);
        snap.hp_max = Some(1000);
        snap.mp = Some(100);
        snap.mp_max = Some(100);
        snap.gold = Some(5000);
        snap.active_missions.push(ActiveMission {
            mission_id: 1602,
            step_id: Some(0),
            progress_current: 5,
            progress_target: 30,
            hyperlink_payload: None,
        });
        snap.bag_items = vec![
            BagItemSnapshot {
                n_idx: 8,
                place: 2,
                genre: 1,
                count: 20,
                name: "Tàng Hồng Hoa".to_string(), // Quest herb -> MUST NOT count as HP potion!
                ..Default::default()
            },
            BagItemSnapshot {
                n_idx: 29,
                place: 2,
                genre: 1,
                count: 3,
                name: "Kim Sáng Tán".to_string(),
                ..Default::default()
            },
        ];

        let mut guards = GuardPipeline::new();
        let route_trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 10_000)
            .expect("must trigger G3AutoBuyPotions from Hạnh Hoa thôn");
        assert_eq!(route_trig.kind, GuardKind::G3AutoBuyPotions);
        // Nearest Chủ Dược điếm from Map 202 (Hạnh Hoa thôn) is Map 150 (Dương Châu, 1 trap_portal hop)
        assert!(
            route_trig.reason.contains("Map 150") || route_trig.reason.contains("Map 200"),
            "unexpected nearest medicine shop route reason: {}",
            route_trig.reason
        );
        assert_eq!(guards.paused_context_depth(), 1);
        assert_eq!(
            guards.current_paused_context().unwrap().mission_id,
            Some(1602)
        );

        // 1b) When configured with specific_map_shop = 200 (Biện Kinh) -> routes explicitly to Map 200
        let util_bk = InstanceUtilityConfig {
            medicine_shop_mode: "specific_map_shop".to_string(),
            medicine_shop_map_id: Some(200),
            ..util.clone()
        };
        let mut guards_bk = GuardPipeline::new();
        let route_bk = guards_bk
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util_bk, Some("nv-sumon"), 10_000)
            .expect("must route to specific Biện Kinh Chủ Dược điếm");
        assert!(
            route_bk.reason.contains("Map 200"),
            "specific_map_shop=200 must target Map 200, got: {}",
            route_bk.reason
        );

        // 2) Arrived at Biện Kinh (200) & KUiShop opened -> buys HP (27 to reach 30) then MP (20) via NativeBuyItem
        snap.map_id = Some(200);
        snap.pos_x = Some(170);
        snap.pos_y = Some(176);
        snap.ui_shop_open = true;
        snap.shop_items = vec![
            ShopItemSnapshot {
                n_idx: 0,
                genre: 1,
                detail: 0,
                particular: 2,
                level_req: 0,
                price_xu: 10,
                name: "Kim Sáng Tán".to_string(),
            },
            ShopItemSnapshot {
                n_idx: 3,
                genre: 1,
                detail: 0,
                particular: 4,
                level_req: 0,
                price_xu: 10,
                name: "Tiểu Hoàn đơn".to_string(),
            },
        ];
        let buy_hp = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 12_000)
            .expect("must buy HP potions via NativeBuyItem");
        assert_eq!(buy_hp.kind, GuardKind::G3AutoBuyPotions);
        assert_eq!(
            buy_hp.action,
            Some(QuestAction::NativeBuyItem {
                shop_n_idx: 0,
                count: 27,
            })
        );

        // HP now 30 -> next buys 20 MP potions
        snap.bag_items[1].count = 30;
        let buy_mp = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 13_000)
            .expect("must buy MP potions via NativeBuyItem");
        assert_eq!(buy_mp.kind, GuardKind::G3AutoBuyPotions);
        assert_eq!(
            buy_mp.action,
            Some(QuestAction::NativeBuyItem {
                shop_n_idx: 3,
                count: 20,
            })
        );

        // 3) Both HP=30 and MP=20 verified on KItemList -> Pop PausedQuestContext cleanly!
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 31,
            place: 2,
            genre: 1,
            count: 20,
            name: "Tiểu Hoàn đơn".to_string(),
            ..Default::default()
        });
        snap.ui_shop_open = false;
        assert!(guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 14_000)
            .is_none());
        assert_eq!(guards.paused_context_depth(), 0);

        // 4) Insufficient gold (0 đồng) -> logs warning ONCE (action: None), never loops to town!
        snap.bag_items[1].count = 2;
        snap.gold = Some(0);
        let warn_once = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 15_000)
            .expect("must warn once on 0 gold");
        assert_eq!(warn_once.kind, GuardKind::G3AutoBuyPotions);
        assert_eq!(warn_once.action, None);
        assert!(guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 16_000)
            .is_none());
    }

    #[test]
    fn u79_medicine_shop_config_per_device_isolation() {
        use atfarm_contracts::InstanceUtilityConfig;

        let ld0_ext = serde_json::json!({
            "utilities": {
                "page1": {
                    "buy_gear": {
                        "auto_buy_hp_potion": true,
                        "hp_potion_min_count": 8,
                        "hp_potion_buy_qty": 40,
                        "auto_buy_mp_potion": false,
                        "mp_potion_min_count": 3,
                        "mp_potion_buy_qty": 15,
                        "medicine_shop_mode": "specific_map_shop",
                        "medicine_shop_map_id": 100
                    }
                }
            }
        });
        let ld1_ext = serde_json::json!({
            "utilities": {
                "page1": {
                    "buy_gear": {
                        "auto_buy_hp_potion": true,
                        "hp_potion_min_count": 5,
                        "hp_potion_buy_qty": 30,
                        "auto_buy_mp_potion": true,
                        "mp_potion_min_count": 5,
                        "mp_potion_buy_qty": 20,
                        "medicine_shop_mode": "nearest_medicine_shop",
                        "medicine_shop_map_id": null
                    }
                }
            }
        });

        let c0 = InstanceUtilityConfig::from_extensions(&ld0_ext);
        let c1 = InstanceUtilityConfig::from_extensions(&ld1_ext);

        assert!(c0.auto_buy_hp_potion);
        assert_eq!(c0.hp_potion_min_count, 8);
        assert_eq!(c0.hp_potion_buy_qty, 40);
        assert!(!c0.auto_buy_mp_potion);
        assert_eq!(c0.medicine_shop_mode, "specific_map_shop");
        assert_eq!(c0.medicine_shop_map_id, Some(100));

        assert!(c1.auto_buy_hp_potion);
        assert_eq!(c1.hp_potion_min_count, 5);
        assert_eq!(c1.hp_potion_buy_qty, 30);
        assert!(c1.auto_buy_mp_potion);
        assert_eq!(c1.mp_potion_min_count, 5);
        assert_eq!(c1.mp_potion_buy_qty, 20);
        assert_eq!(c1.medicine_shop_mode, "nearest_medicine_shop");
        assert_eq!(c1.medicine_shop_map_id, None);
    }

    #[test]
    fn u80_default_three_medicines_x20_and_per_device_isolation() {
        use atfarm_contracts::InstanceUtilityConfig;

        let def = InstanceUtilityConfig::default();
        assert!(def.buy_dai_hoan_don);
        assert_eq!(def.buy_dai_hoan_don_qty, 20);
        assert!(def.buy_bach_van_tan);
        assert_eq!(def.buy_bach_van_tan_qty, 20);
        assert!(def.buy_ngoc_linh_tan);
        assert_eq!(def.buy_ngoc_linh_tan_qty, 20);
        assert!(def
            .hp_potion_priority
            .iter()
            .any(|p| p.contains("Bạch Vân")));
        assert!(def
            .hp_potion_priority
            .iter()
            .any(|p| p.contains("Ngọc Linh")));
        assert!(def
            .mp_potion_priority
            .iter()
            .any(|p| p.contains("Đại Hoàn")));

        // Per-device isolation between ld-0 and ld-1
        let ld0_ext = serde_json::json!({
            "utilities": {
                "page1": {
                    "buy_gear": {
                        "buy_dai_hoan_don": false,
                        "buy_dai_hoan_don_qty": 10,
                        "buy_bach_van_tan": true,
                        "buy_bach_van_tan_qty": 30,
                        "buy_ngoc_linh_tan": false,
                        "buy_ngoc_linh_tan_qty": 5
                    }
                }
            }
        });
        let ld1_ext = serde_json::json!({
            "utilities": {
                "page1": {
                    "buy_gear": {
                        "buy_dai_hoan_don": true,
                        "buy_dai_hoan_don_qty": 20,
                        "buy_bach_van_tan": true,
                        "buy_bach_van_tan_qty": 20,
                        "buy_ngoc_linh_tan": true,
                        "buy_ngoc_linh_tan_qty": 20
                    }
                }
            }
        });
        let c0 = InstanceUtilityConfig::from_extensions(&ld0_ext);
        let c1 = InstanceUtilityConfig::from_extensions(&ld1_ext);
        assert!(!c0.buy_dai_hoan_don);
        assert_eq!(c0.buy_dai_hoan_don_qty, 10);
        assert!(c0.buy_bach_van_tan);
        assert_eq!(c0.buy_bach_van_tan_qty, 30);
        assert!(!c0.buy_ngoc_linh_tan);

        assert!(c1.buy_dai_hoan_don);
        assert_eq!(c1.buy_dai_hoan_don_qty, 20);
        assert!(c1.buy_bach_van_tan);
        assert_eq!(c1.buy_bach_van_tan_qty, 20);
        assert!(c1.buy_ngoc_linh_tan);
        assert_eq!(c1.buy_ngoc_linh_tan_qty, 20);
    }

    #[test]
    fn u81_medicine_shop_anti_stall_closes_immediately_on_81_dong_meditates_and_resumes() {
        use crate::guards::GuardPipeline;
        use atfarm_contracts::{
            ActiveMission, BagItemSnapshot, GuardKind, InstanceUtilityConfig, QuestAction,
            ShopItemSnapshot,
        };

        let util = InstanceUtilityConfig {
            auto_equip_buy_weapon: false,
            auto_equip_best_gear: false,
            ..Default::default()
        };

        // Reproduce exact live LDPlayer-1 state: KUiShop open at Tuyền Châu (100), gold = 81 đồng,
        // 20 Kim Sáng Tán in bag, 0 Đại Hoàn đơn / Bạch Vân tán / Ngọc Linh tán, HP = 60% (needs meditate after exit).
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.map_id = Some(100);
        snap.pos_x = Some(179);
        snap.pos_y = Some(183);
        snap.hp = Some(850);
        snap.hp_max = Some(1423); // 59% -> needs meditate to >= 85%
        snap.mp = Some(81);
        snap.mp_max = Some(81);
        snap.gold = Some(81);
        snap.ui_shop_open = true;
        snap.bag_used = Some(20);
        snap.active_missions.push(ActiveMission {
            mission_id: 1602,
            step_id: Some(0),
            progress_current: 13,
            progress_target: 30,
            hyperlink_payload: None,
        });
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 12,
            place: 2,
            genre: 1,
            count: 20,
            name: "Kim Sáng Tán".to_string(),
            ..Default::default()
        });
        snap.shop_items = vec![
            ShopItemSnapshot {
                n_idx: 2,
                genre: 1,
                detail: 0,
                particular: 4,
                level_req: 0,
                price_xu: 720,
                name: "Bạch Vân tán".to_string(),
            },
            ShopItemSnapshot {
                n_idx: 5,
                genre: 1,
                detail: 0,
                particular: 9,
                level_req: 0,
                price_xu: 700,
                name: "Đại Hoàn đơn".to_string(),
            },
            ShopItemSnapshot {
                n_idx: 8,
                genre: 1,
                detail: 0,
                particular: 14,
                level_req: 0,
                price_xu: 800,
                name: "Ngọc Linh tán".to_string(),
            },
        ];

        let mut guards = GuardPipeline::new();
        // Tick 1: Insufficient gold (81 < 700) inside KUiShop -> IMMEDIATELY emits close_shop (<= 1 tick)!
        let t_close = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 10_000)
            .expect("must immediately close shop on 81 đồng");
        assert_eq!(t_close.kind, GuardKind::G3AutoBuyPotions);
        assert_eq!(
            t_close.action,
            Some(QuestAction::TriggerQuestHyperlink {
                mission_id: 0,
                payload: "close_shop".to_string(),
            })
        );
        assert_eq!(guards.paused_context_depth(), 0);

        // Tick 2: Shop closed -> immediately sits down to meditate until HP/MP >= 85% (never re-enters shop!)
        snap.ui_shop_open = false;
        let t_med = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 11_000)
            .expect("must meditate after exiting shop with low HP");
        assert_eq!(t_med.kind, GuardKind::G2Meditate);
        assert_eq!(t_med.action, Some(QuestAction::NativeMeditate));

        // Tick 3: HP/MP recovered >= 85% -> stands up, then tick 4 returns None to resume quest #1602 (blocked from shop while gold == 81!)
        snap.is_meditating = true;
        snap.hp = Some(1300); // 91% >= 85%
        let t_stand = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 15_000)
            .expect("must stand up at >= 85%");
        assert_eq!(t_stand.kind, GuardKind::G2Meditate);
        snap.is_meditating = false;
        assert!(
            guards
                .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 16_000)
                .is_none(),
            "must NOT re-enter Chủ Dược điếm while gold is still 81 đồng"
        );

        // Tick 5: Even if KUiShop is open with empty shop_items for > 4s -> 4.0s watchdog closes shop immediately!
        let mut guards2 = GuardPipeline::new();
        snap.ui_shop_open = true;
        snap.gold = Some(2000);
        snap.shop_items.clear();
        let w1 = guards2
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 20_000)
            .expect("loading shop");
        assert_eq!(w1.action, None);
        let w_timeout = guards2
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 24_100)
            .expect("4.0s watchdog must close stalled shop");
        assert_eq!(
            w_timeout.action,
            Some(QuestAction::TriggerQuestHyperlink {
                mission_id: 0,
                payload: "close_shop".to_string(),
            })
        );
    }

    #[test]
    fn u82_loot_any_owner_12s_cooldown_and_nearest_quest_mob_lock() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use crate::missions::kht2::common::loot_collector::{
            LootAttemptTracker, LOOT_SERVER_LOCK_COOLDOWN_MS,
        };
        use atfarm_contracts::{
            ActiveMission, GroundItemSnapshot, InstanceUtilityConfig, MonsterSnapshot, QuestAction,
        };

        let util = InstanceUtilityConfig::default();

        // Part A: Loot any drop on ground regardless of owner, quest drop first then nearest Euclidean;
        // server-locked drop cools down for exactly 12s then retries automatically.
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(202);
        snap.pos_x = Some(192);
        snap.pos_y = Some(173);
        snap.ground_items = vec![
            GroundItemSnapshot {
                obj_index: 4,
                obj_id: 88001,
                kind: 3, // money/drop killed by another player (farther)
                name: "Bạc".to_string(),
                map_id: 202,
                pos_x: 195,
                pos_y: 173,
                ..Default::default()
            },
            GroundItemSnapshot {
                obj_index: 9,
                obj_id: 88002,
                kind: 2, // drop killed by another player (closer)
                name: "Nanh heo rừng".to_string(),
                map_id: 202,
                pos_x: 193,
                pos_y: 173,
                genre: 1,
                ..Default::default()
            },
        ];

        let mut loot = LootAttemptTracker::new();
        // Picks nearest item (88002 at dist 1) immediately without any owner exclusion!
        let (a1, _) = loot.select_next(&crate::test_support::with_clear_terrain(&snap), &util, 20).expect("must loot nearest drop");
        assert!(matches!(a1, QuestAction::NativePickupBurst { obj_id: 88002, .. }));

        // Three expired pickup observations enter the 12s server-lock cooldown.
        snap.captured_at_ms = 12_500;
        let _ = loot.select_next(&crate::test_support::with_clear_terrain(&snap), &util, 20);
        snap.captured_at_ms = 15_000;
        let _ = loot.select_next(&crate::test_support::with_clear_terrain(&snap), &util, 20);
        snap.captured_at_ms = 17_500;
        let (a_fallback, _) = loot
            .select_next(&crate::test_support::with_clear_terrain(&snap), &util, 20)
            .expect("must fall back to second drop 88001");
        assert!(matches!(a_fallback, QuestAction::NativePickupBurst { obj_id: 88001, .. }));
        assert_eq!(
            loot.cooldown_until(88002),
            Some(17_500 + LOOT_SERVER_LOCK_COOLDOWN_MS)
        );
        assert_eq!(LOOT_SERVER_LOCK_COOLDOWN_MS, 12_000);

        // After 12s lock expires, 88002 is retried if still on ground.
        snap.ground_items.retain(|g| g.obj_id == 88002);
        snap.captured_at_ms = 29_501;
        let (a_retry, _) = loot
            .select_next(&crate::test_support::with_clear_terrain(&snap), &util, 20)
            .expect("must retry 88002 after 12s cooldown expires");
        assert!(matches!(a_retry, QuestAction::NativePickupBurst { obj_id: 88002, .. }));

        // Part B: Nearest living quest mob (Heo rừng) by Euclidean distance is ALWAYS selected first!
        snap.ground_items.clear();
        snap.is_moving = true; // even while patrolling, must interrupt and lock nearest Heo rừng!
        snap.right_skill_id = Some(46);
        snap.nearby_monsters = vec![
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 9001,
                npc_index: 50,
                kind: 0,
                name: "Heo rừng".to_string(),
                map_id: 202,
                pos_x: 205,
                pos_y: 185,
                hp: 400,
                hp_max: 400,
            },
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 9002,
                npc_index: 120,
                kind: 0,
                name: "Heo rừng".to_string(),
                map_id: 202,
                pos_x: 193,
                pos_y: 174, // dist^2 = 2 (closest!)
                hp: 400,
                hp_max: 400,
            },
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 9003,
                npc_index: 140,
                kind: 0,
                name: "Heo rừng".to_string(),
                map_id: 202,
                pos_x: 196,
                pos_y: 173, // dist^2 = 16
                hp: 400,
                hp_max: 400,
            },
        ];
        let mission = ActiveMission {
            mission_id: 1602,
            step_id: Some(0),
            progress_current: 13,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let mut combat = CombatTracker::new();
        let step = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "Sư môn", &mut combat);
        assert_eq!(
            step,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 9002,
                npc_index: 120,
            }),
            "must lock nearest living Heo rừng (npc_id=9002) by Euclidean distance"
        );
    }

    #[test]
    fn u83_sumon_continuous_loop_turnin_reaccept_and_stop_conditions() {
        use crate::missions::kht2::sect_quest::sumon_daily::{
            plan_sumon_step, probe_sumon_progress, reset_sumon_device_state,
        };
        use crate::plugins::ProbeResult;
        use atfarm_contracts::SumonQuestConfig;

        let dev_id = "ld-u83";
        reset_sumon_device_state(dev_id);

        // 1. Verify SPEC_13 / SPEC_19 / SPEC_21 defaults (Stop-First: default "stop_task")
        let def_cfg = SumonQuestConfig::default();
        assert!(def_cfg.death_limit_enabled);
        assert_eq!(def_cfg.death_limit_count, 3);
        assert_eq!(def_cfg.death_limit_action, "stop_task");
        assert!(!def_cfg.cancel_on_missing_task);
        assert_eq!(def_cfg.stop_at_contribution, 30);
        assert_eq!(def_cfg.stop_at_level, 15);
        assert_eq!(def_cfg.daily_limit, 10);

        let mut prof = InstanceProfile {
            schema_version: 1,
            app_id: "kht2".to_string(),
            device_id: dev_id.to_string(),
            ld_index: 1,
            display_name: "LDPlayer-1".to_string(),
            enabled: true,
            tasks: vec![],
            extensions: serde_json::json!({
                "nv_sumon": {
                    "stop_at_contribution_enabled": true,
                    "stop_at_contribution": 30,
                    "stop_at_level_enabled": true,
                    "stop_at_level": 15
                }
            }),
        };

        // 2. Just turned in #1602 at Tử Hạc chân nhân (Map 312), K[336]=6 contrib, K[346]=3/10 daily -> immediately re-accept!
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.sect_contribution = Some(6);
        snap.sumon_daily_completed = Some(3);
        snap.active_dialog_id = Some(9104);
        snap.dialog_text = Some("Tử Hạc chân nhân: Con muốn làm gì?".to_string());
        snap.dialog_options = vec![
            "Dùng kim phiếu hoàn thành nhanh".to_string(),
            "Tiếp nhận nhiệm vụ sư môn mới".to_string(),
            "Muốn hủy nhiệm vụ sư môn hiện tại".to_string(),
            "Rời khỏi".to_string(),
        ];

        assert_eq!(probe_sumon_progress(&crate::test_support::with_clear_terrain(&snap), &prof), ProbeResult::ReadyToStart);
        let step = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert_eq!(
            step,
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: 9104,
                option_index: 1,
            }),
            "must immediately accept next Sư Môn quest without clicking Kim phiếu"
        );

        // 3. Stop at contribution >= 30 (SPEC_17: closes open dialog first, then Completed once dialog is None)
        snap.sect_contribution = Some(30);
        assert_eq!(probe_sumon_progress(&crate::test_support::with_clear_terrain(&snap), &prof), ProbeResult::AlreadyDone);
        assert!(matches!(
            plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::CloseDialog { dialog_id: 9104, .. }
        ));
        snap.active_dialog_id = None;
        assert_eq!(plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof), StepPlan::Completed);
        snap.active_dialog_id = Some(9104);

        // 4. Stop at level >= 15
        snap.sect_contribution = Some(10);
        snap.level = Some(15);
        assert_eq!(probe_sumon_progress(&crate::test_support::with_clear_terrain(&snap), &prof), ProbeResult::AlreadyDone);

        // 5. Stop at daily limit 10/10
        snap.level = Some(13);
        snap.sumon_daily_completed = Some(10);
        assert_eq!(probe_sumon_progress(&crate::test_support::with_clear_terrain(&snap), &prof), ProbeResult::AlreadyDone);

        // 6. Stop when master dialog announces daily limit reached
        snap.sumon_daily_completed = Some(9);
        snap.dialog_text =
            Some("Hôm nay ngươi đã thực hiện 10/10 nhiệm vụ sư môn rồi, ngày mai hãy đến.".to_string());
        prof.extensions = serde_json::json!({});
        assert_eq!(probe_sumon_progress(&crate::test_support::with_clear_terrain(&snap), &prof), ProbeResult::AlreadyDone);
        reset_sumon_device_state(dev_id);
    }

    #[test]
    fn u84_sumon_death_limit_cancel_and_reaccept_never_clicks_kim_phieu() {
        use crate::missions::kht2::sect_quest::sumon_daily::{
            on_sumon_alive, plan_sumon_step, probe_sumon_progress, record_sumon_death,
            reset_sumon_device_state, SumonDeathOutcome,
        };
        use crate::plugins::ProbeResult;
        use atfarm_contracts::SumonQuestConfig;

        let dev_id = "ld-u84";
        reset_sumon_device_state(dev_id);
        let cfg = SumonQuestConfig {
            death_limit_action: "cancel_quest".to_string(),
            ..Default::default()
        };

        // 3 deaths on active Sư Môn #1602 -> triggers CancelAndReaccept on 3rd death
        assert_eq!(
            record_sumon_death(dev_id, Some(1602), &cfg),
            SumonDeathOutcome::ContinueRespawn { deaths: 1, limit: 3 }
        );
        on_sumon_alive(dev_id);
        assert_eq!(
            record_sumon_death(dev_id, Some(1602), &cfg),
            SumonDeathOutcome::ContinueRespawn { deaths: 2, limit: 3 }
        );
        on_sumon_alive(dev_id);
        assert_eq!(
            record_sumon_death(dev_id, Some(1602), &cfg),
            SumonDeathOutcome::TriggerCancelAndReaccept { deaths: 3, limit: 3 }
        );
        on_sumon_alive(dev_id);

        let prof = InstanceProfile {
            schema_version: 1,
            app_id: "kht2".to_string(),
            device_id: dev_id.to_string(),
            ld_index: 1,
            display_name: "LDPlayer-1".to_string(),
            enabled: true,
            tasks: vec![],
            extensions: serde_json::json!({
                "nv_sumon": {
                    "death_limit_enabled": true,
                    "death_limit_count": 3,
                    "death_limit_action": "cancel_quest"
                }
            }),
        };

        // At Tử Hạc chân nhân (Map 312) with active #1602 -> must pick "Muốn hủy nhiệm vụ sư môn hiện tại" (index 2), NEVER Kim phiếu (index 0)
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 20_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.active_missions.push(ActiveMission {
            mission_id: 1602,
            step_id: Some(0),
            progress_current: 2,
            progress_target: 30,
            hyperlink_payload: None,
        });
        snap.active_dialog_id = Some(9104);
        snap.dialog_text = Some("Ngươi muốn làm gì với nhiệm vụ sư môn?".to_string());
        snap.dialog_options = vec![
            "Dùng kim phiếu hoàn thành nhanh".to_string(),
            "Nhiệm vụ sư môn đã hoàn thành".to_string(),
            "Muốn hủy nhiệm vụ sư môn hiện tại".to_string(),
            "Rời khỏi".to_string(),
        ];

        let cancel_step = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert_eq!(
            cancel_step,
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: 9104,
                option_index: 2,
            }),
            "CancelAndReaccept must select UTF-8 cancel option and never click Kim phiếu"
        );

        // After quest is cancelled (active_missions empty), death counter resets & immediately re-accepts!
        snap.active_missions.clear();
        snap.dialog_text = Some("Tử Hạc chân nhân: Có muốn làm tiếp không?".into());
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        snap.dialog_options = vec![
            "Tiếp nhận nhiệm vụ sư môn mới".to_string(),
            "Rời khỏi".to_string(),
        ];
        assert_eq!(probe_sumon_progress(&crate::test_support::with_clear_terrain(&snap), &prof), ProbeResult::ReadyToStart);
        let reaccept_step = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert_eq!(
            reaccept_step,
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 0,
            }),
            "must immediately accept new Sư Môn quest after cancellation"
        );

        // Verify stop_task action stops Sư Môn cleanly on 3rd death
        reset_sumon_device_state(dev_id);
        let stop_cfg = SumonQuestConfig {
            death_limit_action: "stop_task".to_string(),
            ..SumonQuestConfig::default()
        };
        record_sumon_death(dev_id, Some(1603), &stop_cfg);
        on_sumon_alive(dev_id);
        record_sumon_death(dev_id, Some(1603), &stop_cfg);
        on_sumon_alive(dev_id);
        assert_eq!(
            record_sumon_death(dev_id, Some(1603), &stop_cfg),
            SumonDeathOutcome::StopSumonTask { deaths: 3, limit: 3 }
        );
        assert_eq!(probe_sumon_progress(&crate::test_support::with_clear_terrain(&snap), &prof), ProbeResult::AlreadyDone);
        reset_sumon_device_state(dev_id);
    }

    #[test]
    fn u85_main_quest_lv13_yields_need_level_15_zero_movement_and_resumes_at_lv15() {
        use crate::missions::kht2::sect_quest::sumon_daily::reset_sumon_device_state;
        use crate::plugins::{
            MainQuestPlugin, ProbeResult, QuestPlugin, SideQuestPlugin, SumonQuestPlugin,
        };
        use crate::scheduler::{PriorityScheduler, ScheduleDecision};
        use atfarm_contracts::InstanceTaskToggle;

        let dev_id = "ld-u85";
        reset_sumon_device_state(dev_id);

        let prof = InstanceProfile {
            schema_version: 1,
            app_id: "kht2".to_string(),
            device_id: dev_id.to_string(),
            ld_index: 1,
            display_name: "LDPlayer-1".to_string(),
            enabled: true,
            tasks: vec![
                InstanceTaskToggle {
                    task_id: "nv-chinhtuyen".to_string(),
                    enabled: true,
                    status: "IDLE".to_string(),
                },
                InstanceTaskToggle {
                    task_id: "nv-sumon".to_string(),
                    enabled: true,
                    status: "IDLE".to_string(),
                },
                InstanceTaskToggle {
                    task_id: "nv-phu".to_string(),
                    enabled: true,
                    status: "IDLE".to_string(),
                },
            ],
            extensions: serde_json::json!({}),
        };

        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 30_000);
        crate::test_support::allow_sumon_acceptance(&mut snap);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.ktask_vars.insert(1, 25); // newbie chain done
        snap.ktask_vars.insert(1002, 4); // Võ Đang sect joined
        snap.sumon_daily_completed = Some(3);

        let main_plugin = MainQuestPlugin::new();
        crate::test_support::allow_sumon_acceptance(&mut snap);
        assert_eq!(
            main_plugin.probe_progress(&crate::test_support::with_clear_terrain(&snap), &prof),
            ProbeResult::BlockedNeedLevel { required_level: 15 },
            "At Lv 13 post-sect, MainQuest must yield BlockedNeedLevel(15) with 0 movement"
        );

        let mut scheduler = PriorityScheduler::new();
        scheduler.register_plugin(std::sync::Arc::new(MainQuestPlugin::new()));
        scheduler.register_plugin(std::sync::Arc::new(SumonQuestPlugin::new()));
        scheduler.register_plugin(std::sync::Arc::new(SideQuestPlugin::new()));

        let res_lv13 = scheduler.schedule(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert!(
            matches!(
                res_lv13.decision,
                ScheduleDecision::RunTask { ref task_id, .. } if task_id == "nv-sumon"
            ),
            "Scheduler must hand off to nv-sumon when MainQuest needs Lv 15, got {:?}",
            res_lv13.decision
        );

        // Once character levels up to Lv 15, MainQuest automatically resumes!
        snap.level = Some(15);
        let res_lv15 = scheduler.schedule(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert!(
            matches!(
                res_lv15.decision,
                ScheduleDecision::RunTask { ref task_id, .. } if task_id == "nv-chinhtuyen"
            ),
            "Scheduler must hand back to nv-chinhtuyen at Lv 15, got {:?}",
            res_lv15.decision
        );
        reset_sumon_device_state(dev_id);
    }

    #[test]
    fn u86_xaphu_tuong_duong_dialog_never_hits_quiz_solver_and_escapes_cleanly() {
        use crate::missions::kht2::common::world_navigator::is_xaphu_dialog;
        use crate::missions::kht2::sect_quest::sumon_daily::reset_sumon_device_state;
        use crate::plugins::{MainQuestPlugin, QuestPlugin, SumonQuestPlugin};

        let dev_id = "ld-u86";
        reset_sumon_device_state(dev_id);

        let prof = InstanceProfile {
            schema_version: 1,
            app_id: "kht2".to_string(),
            device_id: dev_id.to_string(),
            ld_index: 1,
            display_name: "LDPlayer-1".to_string(),
            enabled: true,
            tasks: vec![],
            extensions: serde_json::json!({}),
        };

        // Exact live LDPlayer-1 Tương Dương Xa phu dialog state
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 40_000);
        crate::test_support::allow_sumon_acceptance(&mut snap);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(350);
        snap.pos_x = Some(165);
        snap.pos_y = Some(180);
        snap.active_dialog_id = Some(9103);
        snap.dialog_text = Some(
            "Ta có thể nhanh chóng đưa ngươi đến thành thị khác, miễn phí cho tân thủ từ cấp 15 trở xuống."
                .to_string(),
        );
        snap.dialog_options = vec![
            "Thành Đô".to_string(),
            "Tuyền Châu".to_string(),
            "Biện Kinh".to_string(),
        ];

        assert!(is_xaphu_dialog(&crate::test_support::with_clear_terrain(&snap)));

        // 1. SumonQuestPlugin heading to Võ Đang (312) must NOT escalate unknown; must escape via transit city
        let sumon = SumonQuestPlugin::new();
        let sumon_step = sumon.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert!(
            matches!(
                sumon_step,
                StepPlan::Execute(QuestAction::SelectDialogOption { dialog_id: 9103, .. })
            ),
            "SumonQuest must escape Tương Dương Xa phu cleanly via transit city, got {:?}",
            sumon_step
        );

        // 2. MainQuestPlugin seeing Xa phu must NEVER feed it into NpcQuizSolver or EscalateUnknown
        let main = MainQuestPlugin::new();
        let main_step = main.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert!(
            !matches!(main_step, StepPlan::EscalateUnknown { .. }),
            "MainQuest must never escalate Xa phu dialog to NpcQuizSolver/Unknown, got {:?}",
            main_step
        );

        // 3. When "Không đi đâu cả" is present -> dismisses cleanly via that option
        snap.dialog_options.push("Không đi đâu cả".to_string());
        let dismiss_step = main.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert_eq!(
            dismiss_step,
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: 9103,
                option_index: 3,
            })
        );
        reset_sumon_device_state(dev_id);
    }

    #[test]
    fn u87_sumon_cancel_on_blacklisted_monster_and_missing_task() {
        use crate::missions::kht2::sect_quest::sumon_daily::{
            plan_sumon_step, reset_sumon_device_state,
        };

        let dev_id = "ld-u87";
        reset_sumon_device_state(dev_id);

        let prof = InstanceProfile {
            schema_version: 1,
            app_id: "kht2".to_string(),
            device_id: dev_id.to_string(),
            ld_index: 1,
            display_name: "LDPlayer-1".to_string(),
            enabled: true,
            tasks: vec![],
            extensions: serde_json::json!({
                "nv_sumon": {
                    "cancel_on_monster_enabled": true,
                    "cancel_monster_blacklist": ["Cô Lâu đao thủ", "Cô Lâu thương thủ"],
                    "cancel_on_missing_task": true
                }
            }),
        };

        // 1. Blacklisted monster "Cô Lâu đao thủ" -> selects cancel option at master
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 50_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.target_monster_name = Some("Cô Lâu đao thủ".to_string());
        snap.active_missions.push(ActiveMission {
            mission_id: 1620,
            step_id: Some(0),
            progress_current: 0,
            progress_target: 20,
            hyperlink_payload: Some("sumon:1620".to_string()),
        });
        snap.active_dialog_id = Some(9104);
        snap.dialog_options = vec![
            "Nhiệm vụ sư môn đã hoàn thành".to_string(),
            "Muốn hủy nhiệm vụ sư môn hiện tại".to_string(),
            "Rời khỏi".to_string(),
        ];

        assert_eq!(
            plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: 9104,
                option_index: 1,
            }),
            "Blacklisted monster must trigger cancel at master"
        );

        // 2. Missing/unreadable task target (no target_monster_name, unmapped mission_id, empty hyperlink)
        // SPEC_19: Even with `cancel_on_missing_task = true`, must wait >= 15s continuously before cancelling!
        snap.target_monster_name = None;
        snap.active_missions[0].mission_id = 20149999;
        snap.active_missions[0].hyperlink_payload = None;
        // At t = 50_000 (0s missing): MUST NOT cancel yet!
        assert_ne!(
            plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: 9104,
                option_index: 1,
            }),
            "Missing task target must not trigger immediate cancel before 15s window"
        );
        // At t = 65_500 (>= 15s continuous missing): now triggers cancel!
        snap.captured_at_ms = 65_500;
        assert_eq!(
            plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: 9104,
                option_index: 1,
            }),
            "Missing/unresolvable Sư Môn target must trigger cancel when cancel_on_missing_task=true"
        );
        reset_sumon_device_state(dev_id);
    }

    #[test]
    fn u88_sect_map_303_ma_hau_detected_and_locked_immediately() {
        use crate::guards::GuardPipeline;
        use crate::missions::kht2::common::combat_and_loot::{
            clear_learned_spawn_for_test, lookup_learned_spawn,
            plan_combat_progress_with_tracker, CombatTracker, MonsterSpawnsCatalog,
        };
        use crate::missions::kht2::common::universal_quest_resolver::{
            is_capital_city_safe_map, is_sect_hunting_map,
        };
        use atfarm_contracts::{BagItemSnapshot, GuardKind, MonsterSnapshot};

        clear_learned_spawn_for_test(303, "Mã Hầu");
        assert!(is_capital_city_safe_map(300));
        assert!(is_capital_city_safe_map(350));
        assert!(!is_capital_city_safe_map(303));
        assert!(is_sect_hunting_map(303));
        assert!(is_sect_hunting_map(312));

        let resolved = MonsterSpawnsCatalog::global()
            .find_combat_target(1605, Some("Mã Hầu"), Some(17), Some(303))
            .expect("Mã Hầu #1605 must resolve cleanly on Nga My 303");
        assert_eq!(resolved.1, 303);

        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(303);
        snap.pos_x = Some(236);
        snap.pos_y = Some(208);
        snap.hp = Some(900);
        snap.hp_max = Some(1000);
        snap.mp = Some(300);
        snap.mp_max = Some(300);
        snap.target_monster_name = Some("Mã Hầu".to_string());
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 5501,
            npc_index: 19,
            name: "Mã hầu".to_string(),
            kind: 0,
            hp: 420,
            hp_max: 420,
            map_id: 303,
            pos_x: 232,
            pos_y: 205,
        });
        let mission = ActiveMission {
            mission_id: 1605,
            step_id: Some(0),
            progress_current: 0,
            progress_target: 30,
            hyperlink_payload: Some("sumon:1605".to_string()),
        };
        snap.active_missions.push(mission.clone());

        let util = InstanceUtilityConfig::default();
        let mut tracker = CombatTracker::new();
        let step = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "Sư Môn", &mut tracker);
        assert_eq!(
            step,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 5501,
                npc_index: 19,
            }),
            "Mã Hầu on Nga My 303 must be locked immediately (case/diacritic tolerant)"
        );
        assert_eq!(
            lookup_learned_spawn(303, "Mã Hầu"),
            Some((232, 205)),
            "Spotted Mã Hầu must be cached in LearnedSpawnCache"
        );

        // G1EmergencyPotion must remain active on sect hunting map 303 when HP drops with nearby hostile
        snap.hp = Some(300);
        snap.bag_items.push(BagItemSnapshot { repair: None,
            slot: 0,
            n_idx: 41,
            dw_id: 4101,
            genre: 1,
            detail: 0,
            particular: 1,
            name: "Bạch Vân tán".to_string(),
            place: 2,
            x: 0,
            y: 0,
            count: 10,
            max_count: 99,
            level_req: 0,
            quality_tier: 0,
            magic_type: 0,
            sect_flag: 0,
            is_unidentified: false,
        });
        let mut guards = GuardPipeline::new();
        let trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 11_000)
            .expect("G1 must protect character on Nga My 303 when HP=30%");
        assert_eq!(trig.kind, GuardKind::G1EmergencyPotion);
        clear_learned_spawn_for_test(303, "Mã Hầu");
    }

    #[test]
    fn u89_unknown_monster_auto_discovery_patrol_interrupt_and_cache() {
        use crate::missions::kht2::common::combat_and_loot::{
            clear_learned_spawn_for_test, lookup_learned_spawn,
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::MonsterSnapshot;

        clear_learned_spawn_for_test(305, "Kỳ Lân Bóng Đêm");
        let util = InstanceUtilityConfig::default();
        let mut tracker = CombatTracker::new();

        let mission = ActiveMission {
            mission_id: 99_888,
            step_id: Some(0),
            progress_current: 0,
            progress_target: 10,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 120_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(25);
        snap.map_id = Some(305);
        snap.pos_x = Some(200);
        snap.pos_y = Some(200);
        snap.is_moving = false;
        snap.target_monster_name = Some("Kỳ Lân Bóng Đêm".to_string());
        snap.active_missions.push(mission.clone());

        // 1. Unknown mob not in catalog -> expanding patrol waypoint
        let step1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U89", &mut tracker);
        let wp1_mps = crate::test_support::walk_point(&snap,&step1);
        let wp1 = (wp1_mps.x,wp1_mps.y);

        // After > 4s without seeing target -> rotates to a different patrol waypoint
        snap.captured_at_ms = 124_500;
        let step2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U89", &mut tracker);
        let wp2_mps = crate::test_support::walk_point(&snap,&step2);
        let wp2 = (wp2_mps.x,wp2_mps.y);
        assert_ne!(wp1, wp2, "Expanding patrol must rotate waypoint every 4s");

        // 2. Monster appears in NpcPool while moving -> Combat-Interrupt-On-Sight + LearnedSpawnCache
        snap.captured_at_ms = 125_000;
        snap.is_moving = true;
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 8812,
            npc_index: 44,
            name: "Kỳ Lân Bóng Đêm".to_string(),
            kind: 0,
            hp: 950,
            hp_max: 950,
            map_id: 305,
            pos_x: 214,
            pos_y: 198,
        });
        let step3 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U89", &mut tracker);
        assert_eq!(
            step3,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 8812,
                npc_index: 44,
            }),
            "Must interrupt patrol immediately upon spotting unknown monster in NpcPool"
        );
        assert_eq!(
            lookup_learned_spawn(305, "Kỳ Lân Bóng Đêm"),
            Some((214, 198)),
            "Must save spotted unknown monster coordinates into LearnedSpawnCache"
        );

        // 3. After mob disappears and player is far away -> returns straight to LearnedSpawnCache (214, 198)
        snap.captured_at_ms = 126_000;
        snap.is_moving = false;
        snap.pos_x = Some(160);
        snap.pos_y = Some(160);
        snap.nearby_monsters.clear();
        let mut tracker2 = CombatTracker::new();
        let step4 =
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U89", &mut tracker2);
        crate::test_support::assert_walk_towards(&snap,&step4,214,198);
        clear_learned_spawn_for_test(305, "Kỳ Lân Bóng Đêm");
    }

    #[test]
    fn u90_shortest_return_from_ngamy_303_to_vodang_312_and_portal_cross_through() {
        use crate::missions::kht2::common::world_navigator::{
            navigate_to_npc_with_util, reset_portal_sweeper_for_test, NavOutcome, WorldCatalogs,
        };
        use atfarm_contracts::BagItemSnapshot;

        reset_portal_sweeper_for_test(90001);
        let catalogs = WorldCatalogs::global();

        // 1. Priority 1: Thổ Địa Phù in bag with use_return_charm=true -> NativeUseItem immediately!
        let mut snap = crate::test_support::snapshot(90001, 0xCB24_D000, true, 30_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.sect_id = Some(2);
        snap.map_id = Some(303);
        snap.pos_x = Some(226);
        snap.pos_y = Some(204);
        snap.gold = Some(81);
        snap.bag_items.push(BagItemSnapshot { repair: None,
            slot: 1,
            n_idx: 77,
            dw_id: 7701,
            genre: 2,
            detail: 5,
            particular: 1,
            name: "Thổ Địa Phù".to_string(),
            place: 2,
            x: 1,
            y: 1,
            count: 5,
            max_count: 99,
            level_req: 0,
            quality_tier: 0,
            magic_type: 0,
            sect_flag: 0,
            is_unidentified: false,
        });
        let util = InstanceUtilityConfig::default();
        // When walking (Lv 18 broke -> trap_portal cost >= 6), charm takes Priority 1!
        let mut broke_lv18 = snap.clone();
        broke_lv18.level = Some(18);
        assert_eq!(
            navigate_to_npc_with_util(
                &crate::test_support::with_clear_terrain(&broke_lv18),
                312,
                "Tử Hạc chân nhân",
                None,
                Some(&util)
            ),
            NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeUseItem { n_idx: 77 })),
            "Priority 1 must use Thổ Địa Phù when returning from Nga My 303 to Võ Đang 312"
        );

        // 2. Free newbie (Lv 13) shortest route: Nga My (303) -> Thành Đô (300, xaphu) -> Võ Đang (312, faction_envoy)
        let hops = catalogs.describe_shortest_route(303, 312, Some(13), Some(2), true);
        assert_eq!(hops.len(), 2);
        assert_eq!((hops[0].0, hops[0].2.as_str()), (300, "xaphu"));
        assert_eq!((hops[1].0, hops[1].2.as_str()), (312, "faction_envoy"));

        // 3. Portal edge stall fix: standing <= 5 tiles from trap_portal -> NudgeMove cross-through + 2.5s angle sweep
        let (_, portal_edge) = catalogs
            .find_shortest_path_with_budget(303, 312, Some(18), Some(2), false)
            .expect("Must find walking trap_portal route from 303 -> 312 when broke at Lv 18");
        assert_eq!(portal_edge.route_type, "trap_portal");
        let portal_npc = &portal_edge.npcs[0];

        let mut at_portal = crate::test_support::snapshot(90001, 0xCB24_D000, true, 40_000);
        at_portal.screen = ScreenState::InGame;
        at_portal.level = Some(18);
        at_portal.sect_id = Some(2);
        at_portal.gold = Some(50);
        at_portal.map_id = Some(303);
        at_portal.pos_x = Some(portal_npc.x_map - 2);
        at_portal.pos_y = Some(portal_npc.y_map);
        let nav1 = navigate_to_npc_with_util(&crate::test_support::with_clear_terrain(&at_portal), 312, "Tử Hạc chân nhân", None, None);
        let NavOutcome::Plan(ref plan1) = nav1 else { panic!("{nav1:?}"); };
        let point1 = crate::test_support::walk_point(&at_portal,plan1);
        assert_eq!(point1,atfarm_contracts::MpsCoord { x:portal_npc.x_mps,y:portal_npc.y_mps });
        at_portal.captured_at_ms = 42_600;
        let nav2 = navigate_to_npc_with_util(&crate::test_support::with_clear_terrain(&at_portal),312,"Tử Hạc chân nhân",None,None);
        let NavOutcome::Plan(ref plan2) = nav2 else { panic!("{nav2:?}"); };
        let point2 = crate::test_support::walk_point(&at_portal,plan2);
        assert_ne!(point2,point1,"A stalled endpoint must be excluded from the next safe lookahead");
        assert!((point2.x-point1.x).abs() <= 64 && (point2.y-point1.y).abs() <= 64);
        reset_portal_sweeper_for_test(90001);
    }

    #[test]
    fn u91_xaphu_budget_walk_fallback_when_lv16_and_low_gold() {
        use crate::missions::kht2::common::world_navigator::{
            can_afford_xaphu, plan_xaphu_dialog_escape, WorldCatalogs,
        };

        assert!(can_afford_xaphu(Some(13), Some(81)));
        assert!(can_afford_xaphu(Some(14), Some(0)));
        assert!(!can_afford_xaphu(Some(15), Some(0)));
        assert!(!can_afford_xaphu(Some(16), Some(299)));
        assert!(!can_afford_xaphu(Some(18), Some(81)));
        assert!(can_afford_xaphu(Some(18), Some(300)));

        let catalogs = WorldCatalogs::global();
        let hops = catalogs.describe_shortest_route(303, 312, Some(18), Some(2), false);
        assert!(
            !hops.is_empty(),
            "Walking fallback route from Nga My (303) to Võ Đang (312) must exist"
        );
        assert!(
            hops.iter().all(|(_, _, rt)| rt != "xaphu"),
            "Budget fallback route must exclude all paid xaphu hops: {hops:?}"
        );
        assert_eq!(hops[0].2, "trap_portal");
        assert_eq!(hops.last().map(|(mid, _, _)| *mid), Some(312));

        // If Xa phu dialog opens while broke at Lv 18 -> must dismiss cleanly, never pick paid city
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 50_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(18);
        snap.gold = Some(81);
        snap.map_id = Some(303);
        snap.pos_x = Some(220);
        snap.pos_y = Some(200);
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        snap.dialog_text = Some("Ta có thể nhanh chóng đưa ngươi đến thành thị khác".to_string());
        snap.dialog_options = vec![
            "Thành Đô".to_string(),
            "Tương Dương".to_string(),
            "Không đi đâu cả".to_string(),
        ];
        assert_eq!(
            plan_xaphu_dialog_escape(&crate::test_support::with_clear_terrain(&snap), Some(312)),
            Some(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 2,
            })),
            "Broke Lv 18 character must dismiss Xa phu dialog instead of clicking paid city"
        );
    }

    #[test]
    fn u92_unequippable_item_session_blacklist_persists_across_map_change() {
        use crate::guards::{
            clear_unequippable_blacklist_for_test, is_item_blacklisted_unequippable, GuardPipeline,
        };
        use atfarm_contracts::{BagItemSnapshot, GuardKind};

        let pid = 99_414;
        clear_unequippable_blacklist_for_test(pid);

        let hat = BagItemSnapshot { repair: None,
            slot: 2,
            n_idx: 55,
            dw_id: 5501,
            genre: 0,
            detail: 100,
            particular: 12,
            name: "Phòng Phong Lạp".to_string(),
            place: 2,
            x: 2,
            y: 0,
            count: 1,
            max_count: 1,
            level_req: 10,
            quality_tier: 2,
            magic_type: 1,
            sect_flag: 0,
            is_unidentified: false,
        };
        let mut snap = crate::test_support::snapshot(pid, 0xCB24_D000, true, 60_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.hp = Some(1000);
        snap.hp_max = Some(1000);
        snap.mp = Some(300);
        snap.mp_max = Some(300);
        snap.bag_items.push(BagItemSnapshot { repair: None,
            slot: 0,
            n_idx: 12,
            dw_id: 1201,
            genre: 0,
            detail: 9,
            particular: 1,
            name: "Phán Quan bút".to_string(),
            place: 1,
            x: 0,
            y: 0,
            count: 50,
            max_count: 50,
            level_req: 10,
            quality_tier: 2,
            magic_type: 1,
            sect_flag: 0,
            is_unidentified: false,
        });
        snap.bag_items.push(hat.clone());

        let util = InstanceUtilityConfig::default();
        let mut guards = GuardPipeline::new();

        // Attempt 1 & Attempt 2 allowed
        assert_eq!(
            guards.evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 60_000).map(|t| t.kind),
            Some(GuardKind::G10AutoEquip)
        );
        assert_eq!(
            guards.evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 61_000).map(|t| t.kind),
            Some(GuardKind::G10AutoEquip)
        );

        // Attempt 3 blocked & permanently added to session blacklist
        assert!(guards.evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 62_000).is_none());
        assert!(is_item_blacklisted_unequippable(pid, &hat));

        // Simulate map change 312 -> 303, n_idx change 55 -> 91, AND brand-new GuardPipeline!
        snap.map_id = Some(303);
        snap.bag_items[1].n_idx = 91;
        let mut guards_after_map_change = GuardPipeline::new();
        assert!(
            guards_after_map_change
                .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 65_000)
                .is_none(),
            "Session-blacklisted 'Phòng Phong Lạp' must NEVER retry after map change 312 -> 303"
        );
        clear_unequippable_blacklist_for_test(pid);
    }

    #[test]
    fn u93_quest_first_priority_post_kill_loot_window_silent_levelup_and_indiscriminate_isolation() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
            POST_KILL_LOOT_WINDOW_MS,
        };
        use crate::missions::kht2::common::loot_collector::should_loot_ground_item;
        use crate::missions::kht2::common::stat_levelup::{
            can_level_up_now, is_silent_levelup_complete, plan_levelup_if_ready,
            plan_stat_allocation_if_needed,
        };
        use atfarm_contracts::{GroundItemSnapshot, InstanceUtilityConfig, MonsterSnapshot};

        // 1. Per-device isolation for `loot_all_indiscriminate` (SPEC_16 default=true, isolated ld-0 vs ld-1)
        assert!(InstanceUtilityConfig::default().loot_all_indiscriminate);
        let ld0 = InstanceUtilityConfig::from_extensions(&serde_json::json!({
            "utilities": { "page1": { "loot_all_indiscriminate": true } }
        }));
        let ld1 = InstanceUtilityConfig::from_extensions(&serde_json::json!({
            "utilities": { "page1": { "loot_all_indiscriminate": false } }
        }));
        assert!(ld0.loot_all_indiscriminate);
        assert!(!ld1.loot_all_indiscriminate);

        // When loot_all_indiscriminate=true, even white equipment filtered out by min_color=3 is accepted
        let mut util_all = InstanceUtilityConfig {
            auto_loot_enabled: true,
            loot_all_indiscriminate: true,
            loot_equipment: false,
            loot_equip_min_color: 3,
            loot_currency_and_materials: false,
            ..Default::default()
        };
        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(13);
        snap.map_id = Some(303);
        snap.pos_x = Some(226);
        snap.pos_y = Some(201);
        snap.right_skill_id = Some(46);
        snap.target_monster_name = Some("Mã Hầu".to_string());
        let junk_drop = |id: u32, idx: i32, x: i32, y: i32, name: &str| GroundItemSnapshot {
            obj_index: idx,
            obj_id: id,
            kind: 2,
            name: name.to_string(),
            map_id: 303,
            pos_x: x,
            pos_y: y,
            genre: 2,
            detail: 1,
            quality_tier: 0,
            ..Default::default()
        };
        assert!(should_loot_ground_item(
            &junk_drop(91001, 1, 226, 201, "Hầu Nhi Quả"),
            &crate::test_support::with_clear_terrain(&snap),
            &util_all
        ));

        // 2. Quest-First Priority on KillMonster (#1605 Mã Hầu) with 10 ground drops + living Mã Hầu:
        //    MUST attack Mã Hầu FIRST, NEVER leaving Mã Hầu to chase Hầu Nhi Quả / Gấm lam!
        for i in 0..10u32 {
            snap.ground_items.push(junk_drop(
                92000 + i,
                (i + 1) as i32,
                226 + (i % 3) as i32,
                201,
                if i % 2 == 0 { "Hầu Nhi Quả" } else { "Gấm lam" },
            ));
        }
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 11019,
            npc_index: 106,
            kind: 0,
            name: "Mã Hầu".to_string(),
            map_id: 303,
            pos_x: 227,
            pos_y: 200,
            hp: 100,
            hp_max: 100,
        });
        let mut mission = ActiveMission {
            mission_id: 1605,
            step_id: Some(0),
            progress_current: 0,
            progress_target: 30,
            hyperlink_payload: Some("sumon:1605".to_string()),
        };
        snap.active_missions.push(mission.clone());

        let mut tracker = CombatTracker::new();
        let step_before_kill =
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util_all, &mission, "U93", &mut tracker);
        assert_eq!(
            step_before_kill,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 11019,
                npc_index: 106,
            }),
            "KillMonster must prioritize attacking living Mã Hầu over 10 ground drops even with loot_all_indiscriminate=true"
        );

        // Drain all eligible drops before acquiring a new target, even beyond four items/3.5s.
        mission.progress_current = 1;
        // SPEC_25: a progress credit alone is insufficient; confirm the locked mob died.
        snap.nearby_monsters[0].hp = 0;
        let drop_count = snap.ground_items.len() as u64;
        for step_i in 0..drop_count {
            snap.captured_at_ms = 100_400 + step_i * 400;
            let loot_step =
                plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util_all, &mission, "U93", &mut tracker);
            assert!(
                matches!(
                    loot_step,
                    StepPlan::Execute(QuestAction::NativePickupBurst { .. })
                ),
                "Post-kill window must allow quick pickup #{}: got {loot_step:?}",
                step_i + 1
            );
            if let StepPlan::Execute(QuestAction::NativePickupBurst{obj_id,..}) = loot_step {
                snap.ground_items.retain(|item| item.obj_id != obj_id);
            }
        }
        // A newly spawned living target can be acquired after the ground is empty.
        snap.nearby_monsters[0].hp = 100;
        snap.captured_at_ms = 100_400 + drop_count * 400;
        let resume_combat =
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util_all, &mission, "U93", &mut tracker);
        assert_eq!(
            resume_combat,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 11019,
                npc_index: 106,
            }),
            "After draining eligible drops, resume attacking Mã Hầu"
        );
        // Also verify window expires after > POST_KILL_LOOT_WINDOW_MS
        mission.progress_current = 2;
        snap.captured_at_ms = 105_000;
        let _ = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util_all, &mission, "U93", &mut tracker);
        snap.captured_at_ms = 105_000 + POST_KILL_LOOT_WINDOW_MS + 100;
        let after_timeout =
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util_all, &mission, "U93", &mut tracker);
        assert!(
            matches!(
                after_timeout,
                StepPlan::Execute(QuestAction::NativeSelectNpc { .. })
                    | StepPlan::Execute(QuestAction::NativeAttackBurst { .. })
            ),
            "Post-kill loot window must close after 1.5s timeout: got {after_timeout:?}"
        );

        // 4. CollectItem (#1827 Đuôi Thỏ): parallel mode prioritizes quest drop immediately even with mob alive!
        util_all.loot_all_indiscriminate = false;
        let mut collect_snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 110_000);
        collect_snap.screen = ScreenState::InGame;
        collect_snap.map_id = Some(201);
        collect_snap.pos_x = Some(180);
        collect_snap.pos_y = Some(192);
        collect_snap.right_skill_id = Some(46);
        collect_snap.target_monster_name = Some("Thỏ xám".to_string());
        collect_snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 5001,
            npc_index: 10,
            kind: 0,
            name: "Thỏ xám".to_string(),
            map_id: 201,
            pos_x: 182,
            pos_y: 192,
            hp: 100,
            hp_max: 100,
        });
        collect_snap.ground_items.push(GroundItemSnapshot {
            obj_index: 7,
            obj_id: 95001,
            kind: 2,
            name: "Đuôi Thỏ".to_string(),
            map_id: 201,
            pos_x: 181,
            pos_y: 192,
            genre: 2,
            detail: 0,
            ..Default::default()
        });
        let collect_mission = ActiveMission {
            mission_id: 1827,
            step_id: Some(0),
            progress_current: 3,
            progress_target: 10,
            hyperlink_payload: Some("Thu thập Đuôi Thỏ".to_string()),
        };
        let mut collect_tracker = CombatTracker::new();
        let collect_step = plan_combat_progress_with_tracker(
            &crate::test_support::with_clear_terrain(&collect_snap),
            &util_all,
            &collect_mission,
            "U93-Collect",
            &mut collect_tracker,
        );
        assert!(
            matches!(
                collect_step,
                StepPlan::Execute(QuestAction::NativePickupBurst { obj_id: 95001, .. })
            ),
            "CollectItem (#1827) must pick up Đuôi Thỏ immediately in parallel: got {collect_step:?}"
        );

        // 5. Silent Auto Level-Up from Core RAM at Lv 13, EXP = 4800 >= 4000 -> Lv 14 + Zero-UI stat alloc
        let mut lv_before = crate::test_support::snapshot(27637, 0xCB24_D000, true, 120_000);
        lv_before.screen = ScreenState::InGame;
        lv_before.level = Some(13);
        lv_before.exp = Some(4800);
        lv_before.exp_next_level = Some(4000);
        lv_before.can_level_up = true;
        let prof = InstanceProfile {
            schema_version: 1,
            app_id: "kht2".to_string(),
            device_id: "ld-1".to_string(),
            ld_index: 1,
            display_name: "LDPlayer-1".to_string(),
            enabled: true,
            tasks: vec![],
            extensions: serde_json::json!({
                "auto_level_up": true,
                "auto_allocate_stats": true,
                "stat_allocation_plan": { "strength": 2, "agility": 0, "energy": 0, "vitality": 2, "dexterity": 0 }
            }),
        };
        assert!(can_level_up_now(&crate::test_support::with_clear_terrain(&lv_before)));
        assert_eq!(
            plan_levelup_if_ready(&crate::test_support::with_clear_terrain(&lv_before), &prof, 99),
            Some(StepPlan::Execute(QuestAction::NativeLevelUp))
        );
        let mut lv_after = lv_before.clone();
        lv_after.level = Some(14);
        lv_after.exp = Some(800);
        lv_after.exp_next_level = Some(5000);
        lv_after.can_level_up = false;
        lv_after.stat_points_free = Some(4);
        assert!(is_silent_levelup_complete(&crate::test_support::with_clear_terrain(&lv_before), &crate::test_support::with_clear_terrain(&lv_after)));
        assert_eq!(
            plan_stat_allocation_if_needed(&crate::test_support::with_clear_terrain(&lv_after), &prof),
            Some(StepPlan::Execute(QuestAction::NativeAllocateStat {
                strength: 2,
                agility: 0,
                energy: 0,
                vitality: 2,
                dexterity: 0,
            }))
        );
    }

    #[test]
    fn u94_anti_ks_never_aborts_active_kill_and_rotates_blocked_waypoint() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{MonsterSnapshot, NearbyPlayerSnapshot};

        let util = InstanceUtilityConfig::default();
        let mission = ActiveMission {
            mission_id: 1605,
            step_id: Some(25),
            progress_current: 8,
            progress_target: 30,
            hyperlink_payload: None,
        };

        let mut snap = crate::test_support::snapshot(27637, 0xCB24_D000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(14);
        snap.map_id = Some(303);
        snap.pos_x = Some(230);
        snap.pos_y = Some(192);
        snap.self_npc_id = Some(11_837_628);
        snap.left_skill_id = Some(147);
        snap.right_skill_id = Some(147);
        snap.target_monster_name = Some("Mã Hầu".to_string());
        snap.active_missions.push(mission.clone());
        snap.nearby_players = vec![
            NearbyPlayerSnapshot {
                npc_id: 1001,
                npc_index: 51,
                name: "botA".to_string(),
                map_id: 303,
                pos_x: 232,
                pos_y: 192,
                level: 20,
                in_team: false,
                refuse_team: false,
                pk_mode: Some(atfarm_contracts::PkMode::LuyenCong),
            },
            NearbyPlayerSnapshot {
                npc_id: 1002,
                npc_index: 52,
                name: "botB".to_string(),
                map_id: 303,
                pos_x: 229,
                pos_y: 194,
                level: 20,
                in_team: false,
                refuse_team: false,
                pk_mode: Some(atfarm_contracts::PkMode::LuyenCong),
            },
        ];
        snap.nearby_monsters = vec![MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 11016,
            npc_index: 81,
            name: "Mã Hầu".to_string(),
            kind: 0,
            hp: 100,
            hp_max: 100,
            map_id: 303,
            pos_x: 231,
            pos_y: 192,
        }];

        let mut tracker = CombatTracker::new();
        // Tick 1: select Mã Hầu
        let s1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U94", &mut tracker);
        assert_eq!(
            s1,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 11016,
                npc_index: 81
            })
        );

        // Tick 2 at +19s: HP dropped 100 -> 45 (actively damaging!) -> Anti-KS MUST NOT abort the kill!
        snap.captured_at_ms = 119_000;
        snap.nearby_monsters[0].hp = 45;
        let s2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U94", &mut tracker);
        assert!(
            matches!(s2, StepPlan::Execute(QuestAction::NativeAttackBurst { .. })),
            "Anti-KS must never abort an actively damaged Mã Hầu mid-fight: got {s2:?}"
        );

        // Approach-walking guard: walking 2 tiles (`is_moving=true`) for 4s must NOT trigger no-damage blacklist
        let mut approach_snap = snap.clone();
        approach_snap.nearby_players.clear();
        approach_snap.pos_x = Some(230);
        approach_snap.pos_y = Some(192);
        approach_snap.nearby_monsters[0].pos_x = 230;
        approach_snap.nearby_monsters[0].pos_y = 194; // dist = 2 <= ATTACK_RANGE
        approach_snap.nearby_monsters[0].hp = 100;
        approach_snap.is_moving = true;
        approach_snap.captured_at_ms = 200_000;
        let mut tracker_app = CombatTracker::new();
        let _ = plan_combat_progress_with_tracker(
            &crate::test_support::with_clear_terrain(&approach_snap),
            &util,
            &mission,
            "U94-App",
            &mut tracker_app,
        );
        approach_snap.captured_at_ms = 201_000;
        let a1 = plan_combat_progress_with_tracker(
            &crate::test_support::with_clear_terrain(&approach_snap),
            &util,
            &mission,
            "U94-App",
            &mut tracker_app,
        );
        assert!(matches!(a1, StepPlan::Execute(QuestAction::NativeAttackBurst { .. })));
        approach_snap.captured_at_ms = 205_000; // +4s while still approaching
        let a2 = plan_combat_progress_with_tracker(
            &crate::test_support::with_clear_terrain(&approach_snap),
            &util,
            &mission,
            "U94-App",
            &mut tracker_app,
        );
        assert!(
            matches!(a2, StepPlan::Execute(QuestAction::NativeAttackBurst { .. })),
            "Approach-walking must never falsely blacklist the target before arriving: got {a2:?}"
        );
        assert!(!tracker_app.is_blacklisted(11016, 205_000));

        // Blocked waypoint stall rotation: no living mobs visible, walking to distant spawn waypoint stalls > 2s
        snap.nearby_monsters.clear();
        snap.pos_x = Some(210);
        snap.pos_y = Some(210);
        snap.captured_at_ms = 120_000;
        let mut tracker2 = CombatTracker::new();
        let w1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U94-Walk", &mut tracker2);
        let wp1_mps = crate::test_support::walk_point(&snap,&w1);
        let wp1 = (wp1_mps.x,wp1_mps.y);
        // Still stuck at (210, 210) after 2.5s -> must rotate to a DIFFERENT waypoint instead of retrying the same wall!
        snap.captured_at_ms = 122_500;
        let w2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U94-Walk", &mut tracker2);
        let wp2_mps = crate::test_support::walk_point(&snap,&w2);
        let wp2 = (wp2_mps.x,wp2_mps.y);
        assert_ne!(wp1, wp2, "Stalled spawn walk must immediately rotate to a new waypoint");
    }

    #[test]
    fn u95_return_route_edge_fallback_and_rock_escape() {
        use crate::missions::kht2::common::world_navigator::{
            find_return_charm, is_return_charm_eligible, navigate_to_npc_with_util,
            reset_portal_sweeper_for_test, reset_return_charm_for_test,
            reset_route_fallback_for_test, NavOutcome,
        };
        use atfarm_contracts::BagItemSnapshot;

        reset_portal_sweeper_for_test(95001);
        reset_return_charm_for_test();
        reset_route_fallback_for_test();

        let pid = 99_516;
        // 1. Giám định phù (genre=2, detail=5) MUST NOT be mistaken for Thổ Địa Phù!
        let mut snap = crate::test_support::snapshot(pid, 0xCB24_D000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(14);
        snap.sect_id = Some(2);
        snap.gold = Some(77);
        snap.map_id = Some(303);
        snap.pos_x = Some(212);
        snap.pos_y = Some(198);
        snap.bag_items.push(BagItemSnapshot { repair: None,
            slot: 1,
            n_idx: 9,
            dw_id: 901,
            genre: 2,
            detail: 5,
            particular: 1,
            name: "Giám định phù cấp 1".to_string(),
            place: 2,
            x: 3,
            y: 2,
            count: 2,
            max_count: 999,
            level_req: 0,
            quality_tier: 1,
            magic_type: 0,
            sect_flag: 0,
            is_unidentified: false,
        });
        assert!(
            find_return_charm(&crate::test_support::with_clear_terrain(&snap)).is_none(),
            "Giám định phù must never match find_return_charm"
        );
        assert!(is_return_charm_eligible(303, 312));
        assert!(!is_return_charm_eligible(300, 312));

        // 2. Starting closer to Nghi Hòa (199,201) -> initially routes to xaphu (199,201).
        //    When stuck > 8s for 2 rock-escape rounds -> emits NudgeMove(700ms) x2, then
        //    blacklists xaphu for 120s and falls back immediately to trap_portal (235,207) without NEEDS_ATTENTION!
        let util = InstanceUtilityConfig::default();
        let step0 = navigate_to_npc_with_util(&crate::test_support::with_clear_terrain(&snap), 312, "Tử Hạc chân nhân", None, Some(&util));
        crate::test_support::assert_nav_walk_towards(&snap,&step0,199,201);

        // Exercise the legacy edge router independently of the stricter 4.8s
        // terrain watchdog, whose fail-closed timeout is covered by U158.
        crate::missions::kht2::common::world_navigator::reset_terrain_navigation_session(&snap.device_id);
        // Stuck > 8s (round 1): multi-angle rock escape via native terrain walk (zero NudgeMove)
        snap.captured_at_ms = 18_500;
        let esc1 = navigate_to_npc_with_util(&crate::test_support::with_clear_terrain(&snap), 312, "Tử Hạc chân nhân", None, Some(&util));
        assert!(
            matches!(
                esc1,
                NavOutcome::Plan(StepPlan::Execute(
                    QuestAction::NativeWalkToMps { .. } | QuestAction::NativeWalkTo { .. } | QuestAction::NativeNavigateToMps { .. }
                ))
            ),
            "Stuck round 1 must emit native terrain rock-escape detour (never NudgeMove): got {esc1:?}"
        );

        // Stuck > 8s again (round 2): second rock-escape native detour
        crate::missions::kht2::common::world_navigator::reset_terrain_navigation_session(&snap.device_id);
        snap.captured_at_ms = 27_000;
        let esc2 = navigate_to_npc_with_util(&crate::test_support::with_clear_terrain(&snap), 312, "Tử Hạc chân nhân", None, Some(&util));
        assert!(
            matches!(
                esc2,
                NavOutcome::Plan(StepPlan::Execute(
                    QuestAction::NativeWalkToMps { .. } | QuestAction::NativeWalkTo { .. } | QuestAction::NativeNavigateToMps { .. }
                ))
            ),
            "Stuck round 2 must emit second native terrain rock-escape detour (never NudgeMove): got {esc2:?}"
        );

        // Still stuck > 8s after 2 rock-escape rounds -> blacklists xaphu and switches to trap_portal (235,207)!
        // Replay the legacy edge-router state independently. The production
        // navigation session stops at 4.8s (U158), before these legacy delays.
        crate::missions::kht2::common::world_navigator::reset_terrain_navigation_session(&snap.device_id);
        snap.captured_at_ms = 35_500;
        let fallback =
            navigate_to_npc_with_util(&crate::test_support::with_clear_terrain(&snap), 312, "Tử Hạc chân nhân", None, Some(&util));
        let NavOutcome::Plan(ref fallback_plan) = fallback else { panic!("{fallback:?}"); };
        let point = crate::test_support::walk_point(&snap,fallback_plan);
        let from = crate::test_support::with_clear_terrain(&snap).position_mps.unwrap();
        assert!([(235,207),(203,216)].into_iter().any(|(x,y)| {
            let target = atfarm_contracts::MapCellCoord { x_map:x,y_map:y }.mps().unwrap();
            let d = |p:atfarm_contracts::MpsCoord| (i64::from(p.x)-i64::from(target.x)).pow(2)
                +(i64::from(p.y)-i64::from(target.y)).pow(2);
            d(point) < d(from)
        }),"Fallback must approach one of the alternative catalog portals");

        // 3. Thổ Địa Phù Priority 1 on Nga My 303 -> Võ Đang 312 with 2.5s verify & fallback if blocked
        reset_return_charm_for_test();
        reset_route_fallback_for_test();
        crate::missions::kht2::common::world_navigator::reset_terrain_navigation_session(&snap.device_id);
        snap.captured_at_ms = 50_000;
        snap.bag_items.push(BagItemSnapshot { repair: None,
            slot: 2,
            n_idx: 88,
            dw_id: 8801,
            genre: 2,
            detail: 5,
            particular: 2,
            name: "Thổ Địa Phù".to_string(),
            place: 2,
            x: 1,
            y: 1,
            count: 3,
            max_count: 99,
            level_req: 0,
            quality_tier: 0,
            magic_type: 0,
            sect_flag: 0,
            is_unidentified: false,
        });
        let charm1 = navigate_to_npc_with_util(&crate::test_support::with_clear_terrain(&snap), 312, "Tử Hạc chân nhân", None, Some(&util));
        assert_eq!(
            charm1,
            NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeUseItem { n_idx: 88 })),
            "Priority 1 must invoke Thổ Địa Phù on Map 303 -> 312 even at Lv 14"
        );
        // If map_id still 303 after 2.6s -> backs off charm and walks via Priority 2 (never loops!)
        snap.captured_at_ms = 52_600;
        let charm_fb = navigate_to_npc_with_util(&crate::test_support::with_clear_terrain(&snap), 312, "Tử Hạc chân nhân", None, Some(&util));
        assert!(
            matches!(
                charm_fb,
                NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. }))
            ),
            "If Thổ Địa Phù fails to teleport after 2.5s, must immediately fall back to walking route: got {charm_fb:?}"
        );
        reset_return_charm_for_test();
        reset_route_fallback_for_test();
    }

    #[test]
    fn u96_skip_unidentified_gear_in_auto_equip() {
        use crate::missions::kht2::common::auto_equip::{
            find_better_bag_equipment, plan_auto_equip_guard,
        };
        use atfarm_contracts::BagItemSnapshot;

        let mut snap = crate::test_support::snapshot(99_616, 0xCB24_D000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(14);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(303);
        // Equipped identified Phán Quan bút (durability 26/60)
        snap.bag_items.push(BagItemSnapshot { repair: None,
            slot: 0,
            n_idx: 14,
            dw_id: 1401,
            genre: 0,
            detail: 9,
            particular: 75,
            name: "Phán Quan bút".to_string(),
            place: 1,
            x: 0,
            y: 2,
            count: 26,
            max_count: 60,
            level_req: 10,
            quality_tier: 2,
            magic_type: 4259840,
            sect_flag: 0,
            is_unidentified: false,
        });
        // Bag unidentified Tử Nhung Thường (`is_unidentified = true`)
        snap.bag_items.push(BagItemSnapshot { repair: None,
            slot: 1,
            n_idx: 27,
            dw_id: 2701,
            genre: 0,
            detail: 100,
            particular: 39,
            name: "Tử Nhung Thường".to_string(),
            place: 2,
            x: 4,
            y: 3,
            count: 120,
            max_count: 120,
            level_req: 10,
            quality_tier: 2,
            magic_type: 0,
            sect_flag: 0,
            is_unidentified: true,
        });
        // Bag unidentified Phòng Phong Lạp (`is_unidentified = true`)
        snap.bag_items.push(BagItemSnapshot { repair: None,
            slot: 2,
            n_idx: 24,
            dw_id: 2401,
            genre: 0,
            detail: 103,
            particular: 39,
            name: "Phòng Phong Lạp".to_string(),
            place: 2,
            x: 1,
            y: 3,
            count: 30,
            max_count: 30,
            level_req: 13,
            quality_tier: 2,
            magic_type: 0,
            sect_flag: 0,
            is_unidentified: true,
        });
        // Bag identified duplicate Phán Quan bút with same (level_req=10, tier=3) but higher durability 70/70
        snap.bag_items.push(BagItemSnapshot { repair: None,
            slot: 3,
            n_idx: 28,
            dw_id: 2801,
            genre: 0,
            detail: 9,
            particular: 75,
            name: "Phán Quan bút".to_string(),
            place: 2,
            x: 0,
            y: 4,
            count: 70,
            max_count: 70,
            level_req: 10,
            quality_tier: 2,
            magic_type: 0,
            sect_flag: 0,
            is_unidentified: false,
        });

        let util = InstanceUtilityConfig::default();
        assert!(
            find_better_bag_equipment(&snap).is_none(),
            "Must skip all unidentified gear AND equal-tier duplicate equipped weapon"
        );
        assert!(
            plan_auto_equip_guard(&crate::test_support::with_clear_terrain(&snap), &util).is_none(),
            "G10AutoEquip must emit zero redundant equip attempts"
        );
    }

    #[test]
    fn u97_default_loot_all_indiscriminate_with_quest_first() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{GroundItemSnapshot, MonsterSnapshot};

        // 1. Default is true, isolated cleanly across ld-0 (default/true) vs ld-1 (explicit false)
        let default_util = InstanceUtilityConfig::default();
        assert!(default_util.loot_all_indiscriminate);
        let ld0 = InstanceUtilityConfig::from_extensions(&serde_json::json!({}));
        let ld1 = InstanceUtilityConfig::from_extensions(&serde_json::json!({
            "utilities": { "page1": { "loot_all_indiscriminate": false } }
        }));
        assert!(ld0.loot_all_indiscriminate);
        assert!(!ld1.loot_all_indiscriminate);

        // 2. Even with default loot_all_indiscriminate == true, KillMonster MUST prioritize living quest mob first!
        let mut snap = crate::test_support::snapshot(99_716, 0xCB24_D000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(14);
        snap.map_id = Some(303);
        snap.pos_x = Some(232);
        snap.pos_y = Some(200);
        snap.right_skill_id = Some(147);
        snap.target_monster_name = Some("Mã Hầu".to_string());
        snap.ground_items.push(GroundItemSnapshot {
            obj_index: 4,
            obj_id: 97001,
            kind: 2,
            name: "Hầu Nhi Quả".to_string(),
            map_id: 303,
            pos_x: 232,
            pos_y: 200,
            genre: 2,
            detail: 1,
            ..Default::default()
        });
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 11050,
            npc_index: 50,
            kind: 0,
            name: "Mã Hầu".to_string(),
            map_id: 303,
            pos_x: 233,
            pos_y: 200,
            hp: 100,
            hp_max: 100,
        });
        let mission = ActiveMission {
            mission_id: 1605,
            step_id: Some(25),
            progress_current: 5,
            progress_target: 30,
            hyperlink_payload: None,
        };
        snap.active_missions.push(mission.clone());

        let mut tracker = CombatTracker::new();
        let step =
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &default_util, &mission, "U97", &mut tracker);
        assert_eq!(
            step,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 11050,
                npc_index: 50,
            }),
            "Default loot_all_indiscriminate=true must still enforce Quest-First Priority on KillMonster"
        );
    }

    #[test]
    fn u98_select_3_button_dialog_and_close_dialog() {
        use crate::action_driver::{resolve_msgsel_option_point, UiActionMap};
        use crate::missions::kht2::sect_quest::sumon_daily::{
            plan_sumon_step, reset_sumon_device_state,
        };
        use atfarm_contracts::DIALOG_ID_MSGSEL_BASE;

        let ui_map = UiActionMap::default();

        // 1. Verify full 1, 2, 3, 4, 5, 6+ button layouts in normalized 960x540 space
        assert_eq!(
            resolve_msgsel_option_point(&ui_map, DIALOG_ID_MSGSEL_BASE + 1, 0),
            (303, 400)
        );
        assert_eq!(
            resolve_msgsel_option_point(&ui_map, DIALOG_ID_MSGSEL_BASE + 2, 1),
            (658, 400)
        );
        // 3-button layout (2 rows x 2 cols, compatible with both 2-row [374..427, 433..486] & 3-row [344..397, 403..456])
        let p0 = resolve_msgsel_option_point(&ui_map, DIALOG_ID_MSGSEL_BASE + 3, 0);
        let p1 = resolve_msgsel_option_point(&ui_map, DIALOG_ID_MSGSEL_BASE + 3, 1);
        let p2 = resolve_msgsel_option_point(&ui_map, DIALOG_ID_MSGSEL_BASE + 3, 2);
        assert_eq!(p0, (303, 385));
        assert_eq!(p1, (658, 385));
        assert_eq!(p2, (303, 445));
        assert!((135..=471).contains(&p0.0) && (374..=427).contains(&p0.1));
        assert!((490..=827).contains(&p1.0) && (374..=427).contains(&p1.1));
        assert!((135..=471).contains(&p2.0) && (433..=486).contains(&p2.1));
        // 4-button & 5/6+ button layouts
        assert_eq!(
            resolve_msgsel_option_point(&ui_map, DIALOG_ID_MSGSEL_BASE + 4, 3),
            (658, 459)
        );
        assert_eq!(
            resolve_msgsel_option_point(&ui_map, DIALOG_ID_MSGSEL_BASE + 5, 4),
            (303, 488)
        );
        assert_eq!(
            resolve_msgsel_option_point(&ui_map, DIALOG_ID_MSGSEL_BASE + 6, 5),
            (658, 488)
        );

        // 2. Tử Hạc chân nhân 3-button dialog -> ALWAYS picks index 0 ("cống hiến cho sư môn"), never 1/2
        let dev_id = "ld-u98";
        reset_sumon_device_state(dev_id);
        let prof = mk_profile(dev_id, 1, "LDPlayer-1");
        let mut snap = crate::test_support::snapshot(98001, 0xCB24_D000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 3);
        snap.dialog_text = Some("Tử Hạc chân nhân: Tìm Bần đạo có việc gì?".to_string());
        snap.dialog_options = vec![
            "Ta muốn cống hiến cho sư môn (nhiệm vụ sư môn)".to_string(),
            "Ta muốn tra xem độ cống hiến".to_string(),
            "Ta muốn tìm hiểu độ cống hiến sư môn".to_string(),
        ];

        assert_eq!(
            plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 3,
                option_index: 0,
            }),
            "Must strictly pick index 0 on Tử Hạc chân nhân 3-button dialog"
        );

        // Even if server shuffles order, must NEVER pick "tra xem" or "tìm hiểu độ cống hiến sư môn"
        snap.dialog_options = vec![
            "Ta muốn tìm hiểu độ cống hiến sư môn".to_string(),
            "Ta muốn tra xem độ cống hiến".to_string(),
            "Ta muốn cống hiến cho sư môn (nhiệm vụ sư môn)".to_string(),
        ];
        assert_eq!(
            plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 3,
                option_index: 2,
            }),
            "Must exclude 'tìm hiểu độ cống hiến sư môn' and 'tra xem độ cống hiến'"
        );

        // Unknown foreign pages require attention under AGENTS.md, with zero actions.
        snap.dialog_text = Some("Chủ Dược điếm: Ngươi muốn mua thuốc gì?".to_string());
        snap.dialog_options = vec!["Mua thuốc bổ máu".to_string(), "Xem hàng hóa".to_string()];
        assert!(
            matches!(
                plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
                StepPlan::EscalateUnknown { ref reason_code, .. }
                    if reason_code == "DIALOG_NOT_WHITELISTED"
            ),
            "An unreviewed foreign page must not emit a dismissal or selection"
        );
        reset_sumon_device_state(dev_id);
    }

    #[test]
    fn u99_foreign_dialog_dismissal_on_lv15_handoff() {
        use crate::missions::kht2::main_quest::reset_main_milestone_session_state;
        use crate::missions::kht2::sect_quest::sumon_daily::reset_sumon_device_state;
        use crate::plugins::{MainQuestPlugin, QuestPlugin, SideQuestPlugin, SumonQuestPlugin};
        use crate::scheduler::{PriorityScheduler, ScheduleDecision};
        use atfarm_contracts::{InstanceTaskToggle, DIALOG_ID_MSGSEL_BASE};
        use std::sync::Arc;

        let dev_id = "ld-u99";
        reset_sumon_device_state(dev_id);
        reset_main_milestone_session_state(dev_id);

        let mut prof = mk_profile(dev_id, 1, "LDPlayer-1");
        prof.tasks = vec![
            InstanceTaskToggle {
                task_id: "nv-chinhtuyen".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
            InstanceTaskToggle {
                task_id: "nv-sumon".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
            InstanceTaskToggle {
                task_id: "nv-phu".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
        ];

        let main_plugin = Arc::new(MainQuestPlugin::new());
        let mut sched = PriorityScheduler::new();
        sched.register_plugin(main_plugin.clone());
        sched.register_plugin(Arc::new(SumonQuestPlugin::new()));
        sched.register_plugin(Arc::new(SideQuestPlugin::new()));

        // Exact live snapshot of AutoTinhVippro at Võ Đang (312, 229/207) upon reaching Lv 15
        // while Tử Hạc chân nhân's 3-button dialog is still open
        let mut snap = crate::test_support::snapshot(99001, 0xCB24_D000, true, 120_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.ktask_vars.insert(1, 25);
        snap.ktask_vars.insert(1002, 4);
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 3);
        snap.dialog_text = Some("Tử Hạc chân nhân: Tìm Bần đạo có việc gì?".to_string());
        snap.dialog_options = vec![
            "Ta muốn cống hiến cho sư môn (nhiệm vụ sư môn)".to_string(),
            "Ta muốn tra xem độ cống hiến".to_string(),
            "Ta muốn tìm hiểu độ cống hiến sư môn".to_string(),
        ];

        // PriorityScheduler hands control to MainQuestPlugin (Lv 15 unlocked)
        assert!(matches!(
            sched.schedule(&crate::test_support::with_clear_terrain(&snap), &prof).decision,
            ScheduleDecision::RunTask { ref task_id, .. } if task_id == "nv-chinhtuyen"
        ));

        // Tick 1: MainQuestPlugin MUST emit CloseDialog (0 EscalateUnknown, 0 NpcQuizSolver stall!)
        let tick1 = main_plugin.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert!(
            matches!(
                tick1,
                StepPlan::CloseDialog { dialog_id, .. } if dialog_id == DIALOG_ID_MSGSEL_BASE + 3
            ),
            "Tick 1 must dismiss Tử Hạc dialog via CloseDialog, got {:?}",
            tick1
        );

        // Tick 2: Once dialog closes (`active_dialog_id == None`), routes immediately toward Lv 15 Main Quest NPC (Map 200)
        snap.active_dialog_id = None;
        snap.dialog_text = None;
        snap.dialog_options.clear();
        snap.captured_at_ms += 400;
        let tick2 = main_plugin.plan_next_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert!(
            matches!(tick2, StepPlan::Execute(QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. })),
            "Tick 2 must start routing straight to Lv 15 Main Quest NPC (Map 200 via Mạc Thu Phong), got {:?}",
            tick2
        );

        reset_sumon_device_state(dev_id);
        reset_main_milestone_session_state(dev_id);
    }

    #[test]
    fn u100_sumon_stop_closes_dialog_and_lv15_fallback() {
        use crate::missions::kht2::main_quest::{
            is_main_milestone_unavailable, reset_main_milestone_session_state,
        };
        use crate::missions::kht2::sect_quest::sumon_daily::{
            plan_sumon_step, reset_sumon_device_state,
        };
        use crate::plugins::{MainQuestPlugin, QuestPlugin, SideQuestPlugin, SumonQuestPlugin};
        use crate::scheduler::{PriorityScheduler, ScheduleDecision};
        use atfarm_contracts::{InstanceTaskToggle, DIALOG_ID_MSGSEL_BASE};
        use std::sync::Arc;

        let dev_id = "ld-u100";
        reset_sumon_device_state(dev_id);
        reset_main_milestone_session_state(dev_id);

        // Part A: SumonQuestPlugin hitting stop conditions (stop_at_level / stop_at_contribution / daily_limit)
        // while a dialog is still open MUST emit CloseDialog BEFORE Completed!
        let mut prof = mk_profile(dev_id, 1, "LDPlayer-1");
        prof.tasks = vec![
            InstanceTaskToggle {
                task_id: "nv-chinhtuyen".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
            InstanceTaskToggle {
                task_id: "nv-sumon".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
            InstanceTaskToggle {
                task_id: "nv-phu".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
        ];
        prof.extensions = serde_json::json!({
            "nv_sumon": {
                "stop_at_level_enabled": true,
                "stop_at_level": 15,
                "stop_at_contribution_enabled": true,
                "stop_at_contribution": 30
            }
        });

        let mut stop_snap = crate::test_support::snapshot(100_001, 0xCB24_D000, true, 200_000);
        crate::test_support::allow_sumon_acceptance(&mut stop_snap);
        stop_snap.screen = ScreenState::InGame;
        stop_snap.level = Some(15);
        stop_snap.sect_id = Some(2);
        stop_snap.branch_id = Some(15);
        stop_snap.map_id = Some(312);
        stop_snap.pos_x = Some(229);
        stop_snap.pos_y = Some(207);
        stop_snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 3);
        stop_snap.dialog_text = Some("Tử Hạc chân nhân: Tìm Bần đạo có việc gì?".to_string());
        stop_snap.dialog_options = vec![
            "Ta muốn cống hiến cho sư môn (nhiệm vụ sư môn)".to_string(),
            "Ta muốn tra xem độ cống hiến".to_string(),
            "Ta muốn tìm hiểu độ cống hiến sư môn".to_string(),
        ];

        assert!(
            matches!(
                plan_sumon_step(&crate::test_support::with_clear_terrain(&stop_snap), &prof),
                StepPlan::CloseDialog { dialog_id, .. } if dialog_id == DIALOG_ID_MSGSEL_BASE + 3
            ),
            "SumonQuest hitting stop_at_level with open dialog must close dialog before DONE"
        );
        stop_snap.active_dialog_id = None;
        assert_eq!(plan_sumon_step(&crate::test_support::with_clear_terrain(&stop_snap), &prof), StepPlan::Completed);

        // Part B: Lv 15 MainQuest arrives at target NPC (Map 200, Triệu Diên Niên) but server offers no quest-accept option
        // -> marks 1000015 unavailable for session, closes dialog cleanly, and hands off immediately to Sư Môn!
        prof.extensions = serde_json::json!({});
        let main_plugin = Arc::new(MainQuestPlugin::new());
        let mut sched = PriorityScheduler::new();
        sched.register_plugin(main_plugin.clone());
        sched.register_plugin(Arc::new(SumonQuestPlugin::new()));
        sched.register_plugin(Arc::new(SideQuestPlugin::new()));

        let mut lv15_npc_snap = crate::test_support::snapshot(100_002, 0xCB24_D000, true, 210_000);
        crate::test_support::allow_sumon_acceptance(&mut lv15_npc_snap);
        lv15_npc_snap.screen = ScreenState::InGame;
        lv15_npc_snap.level = Some(15);
        lv15_npc_snap.sect_id = Some(2);
        lv15_npc_snap.branch_id = Some(15);
        lv15_npc_snap.map_id = Some(200);
        lv15_npc_snap.pos_x = Some(161);
        lv15_npc_snap.pos_y = Some(179);
        lv15_npc_snap.ktask_vars.insert(1, 25);
        lv15_npc_snap.ktask_vars.insert(1002, 4);
        lv15_npc_snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 1);
        lv15_npc_snap.dialog_text =
            Some("Triệu Diên Niên: Hiện tại ta chưa có việc gì phiền thiếu hiệp.".to_string());
        lv15_npc_snap.dialog_options = vec!["Kết thúc đối thoại".to_string()];

        let fallback_plan = main_plugin.plan_next_step(&crate::test_support::with_clear_terrain(&lv15_npc_snap), &prof);
        assert!(
            matches!(
                fallback_plan,
                StepPlan::CloseDialog { dialog_id, .. } if dialog_id == DIALOG_ID_MSGSEL_BASE + 1
            ),
            "Unavailable Lv 15 milestone must close NPC dialog cleanly, got {:?}",
            fallback_plan
        );
        assert!(
            is_main_milestone_unavailable(dev_id, 1000015),
            "Milestone 1000015 must be marked unavailable in current session"
        );

        // Next tick: dialog closed -> PriorityScheduler hands off immediately to nv-sumon!
        lv15_npc_snap.active_dialog_id = None;
        lv15_npc_snap.dialog_text = None;
        lv15_npc_snap.dialog_options.clear();
        let next_sched = sched.schedule(&crate::test_support::with_clear_terrain(&lv15_npc_snap), &prof);
        assert!(
            matches!(
                next_sched.decision,
                ScheduleDecision::RunTask { ref task_id, handoff: Some(_) } if task_id == "nv-sumon"
            ),
            "Must hand off cleanly to nv-sumon after Lv 15 milestone is unavailable, got {:?}",
            next_sched.decision
        );

        // And if nv-sumon is exhausted (10/10), hands off cleanly to nv-phu!
        lv15_npc_snap.sumon_daily_completed = Some(10);
        let side_sched = sched.schedule(&crate::test_support::with_clear_terrain(&lv15_npc_snap), &prof);
        assert!(
            matches!(
                side_sched.decision,
                ScheduleDecision::RunTask { ref task_id, handoff: Some(_) } if task_id == "nv-phu"
            ),
            "Must hand off cleanly to nv-phu when nv-sumon is also done, got {:?}",
            side_sched.decision
        );

        reset_sumon_device_state(dev_id);
        reset_main_milestone_session_state(dev_id);
    }

    #[test]
    fn u101_xaphu_fee_cutoff_at_lv15_and_manual_walk() {
        use crate::missions::kht2::common::world_navigator::{
            can_afford_xaphu, is_paid_xaphu_edge, WorldCatalogs, PAID_XAPHU_COST_DONG,
            PAID_XAPHU_MIN_LEVEL,
        };

        assert_eq!(PAID_XAPHU_MIN_LEVEL, 15);
        assert_eq!(PAID_XAPHU_COST_DONG, 300);

        // Lv < 15 free; Lv >= 15 requires gold >= 300 đồng (3 bạc)
        assert!(can_afford_xaphu(Some(14), Some(77)));
        assert!(!can_afford_xaphu(Some(15), Some(77)));
        assert!(!can_afford_xaphu(Some(15), Some(299)));
        assert!(can_afford_xaphu(Some(15), Some(300)));

        let catalogs = WorldCatalogs::global();

        // Tương Dương (350) -> Biện Kinh (200) at Lv 15, gold = 77:
        // Dijkstra MUST exclude all paid xaphu edges and return a pure manual trap_portal path!
        let walk_350_to_200 =
            catalogs.describe_shortest_route(350, 200, Some(15), Some(2), false);
        assert!(
            !walk_350_to_200.is_empty(),
            "Manual walk route 350 -> 200 must exist when allow_paid_xaphu=false"
        );
        assert_eq!(walk_350_to_200.last().map(|(m, _, _)| *m), Some(200));
        assert!(
            walk_350_to_200.iter().all(|(_, _, rt)| rt == "trap_portal"),
            "Manual walk 350 -> 200 must use trap_portal only (0 paid xaphu): {walk_350_to_200:?}"
        );

        // Tương Dương (350) -> Võ Đang (312) at Lv 15, gold = 77 (sect_id = 2):
        // Dijkstra MUST choose free faction_envoy (Sứ giả môn phái) directly!
        let envoy_350_to_312 =
            catalogs.describe_shortest_route(350, 312, Some(15), Some(2), false);
        assert_eq!(envoy_350_to_312.len(), 1);
        assert_eq!(envoy_350_to_312[0].0, 312);
        assert_eq!(envoy_350_to_312[0].2, "faction_envoy");

        // Verify ALL major city & sect pairs are reachable without paid xaphu edges
        let key_maps = [350u32, 200, 300, 100, 150, 312, 202, 303];
        for &src in &[350u32, 312, 200, 300, 100, 150] {
            for &dst in &key_maps {
                if src == dst {
                    continue;
                }
                let (_, first_edge) = catalogs
                    .find_shortest_path_with_budget(src, dst, Some(15), Some(2), false)
                    .unwrap_or_else(|| {
                        panic!("Manual route {src} -> {dst} must exist without paid Xa phu")
                    });
                assert!(
                    !is_paid_xaphu_edge(first_edge, Some(312)),
                    "First edge {src} -> {dst} must never be paid xaphu: {first_edge:?}"
                );
            }
        }
    }

    #[test]
    fn u102_escape_paid_xaphu_dialog_when_broke() {
        use crate::action_driver::{
            msgsel_option_requires_scroll, resolve_msgsel_option_point, UiActionMap,
        };
        use crate::missions::kht2::common::world_navigator::{
            check_xaphu_city_click_stalled, is_paid_xaphu_locked, is_xaphu_paid_dialog,
            navigate_to_npc, plan_xaphu_dialog_escape, record_xaphu_city_click,
            reset_xaphu_budget_lock_for_test,
        };
        use atfarm_contracts::DIALOG_ID_MSGSEL_BASE;

        reset_xaphu_budget_lock_for_test();

        // Exact live hang at Tương Dương (350, 168/189), Lv 15, gold = 77 (< 300)
        // with 6 visible paid city buttons + 7th scrolled button "Không đi đâu cả"
        let pid = 102_001;
        let mut snap = crate::test_support::snapshot(pid, 0xCAEE_7000, true, 300_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.gold = Some(77);
        snap.sect_id = Some(2);
        snap.map_id = Some(350);
        snap.pos_x = Some(168);
        snap.pos_y = Some(189);
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 7);
        snap.dialog_text =
            Some("Lộ phí chỉ có 3 bạc thôi, ngươi muốn đi đâu?".to_string());
        snap.dialog_options = vec![
            "Thành Đô (3 bạc)".to_string(),
            "Tuyền Châu (3 bạc)".to_string(),
            "Biện Kinh (3 bạc)".to_string(),
            "Dương Châu (3 bạc)".to_string(),
            "Đại Lý (3 bạc)".to_string(),
            "Phụng Tường (3 bạc)".to_string(),
            "Không đi đâu cả".to_string(),
        ];

        assert!(is_xaphu_paid_dialog(&crate::test_support::with_clear_terrain(&snap)));
        assert_eq!(
            plan_xaphu_dialog_escape(&crate::test_support::with_clear_terrain(&snap), Some(200)),
            Some(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 7,
                option_index: 6,
            })),
            "Broke Lv 15 character on paid Xa phu dialog must select scrolled option 6 ('Không đi đâu cả')"
        );
        assert!(
            msgsel_option_requires_scroll(DIALOG_ID_MSGSEL_BASE + 7, 6),
            "Option index 6 (7th button) must trigger scroll-to-bottom before tapping"
        );
        assert_eq!(
            resolve_msgsel_option_point(&UiActionMap::default(), DIALOG_ID_MSGSEL_BASE + 7, 6),
            (303, 488),
            "Scrolled option 6 must tap bottom-left slot (303, 488)"
        );

        // Paid xaphu lock remains active while gold < 300, and clears once gold >= 300
        assert!(is_paid_xaphu_locked(pid, Some(77)));
        assert!(!is_paid_xaphu_locked(pid, Some(300)));

        // Re-verify lock + manual walk after dialog closes (active_dialog_id == None):
        // Navigating 350 -> 200 must walk toward trap_portal Linh Bảo sơn (196, 174), NEVER back to Xa phu (168, 189)!
        snap.active_dialog_id = None;
        snap.dialog_text = None;
        snap.dialog_options.clear();
        snap.captured_at_ms += 400;
        let nav = navigate_to_npc(&crate::test_support::with_clear_terrain(&snap), 200, "Triệu Diên Niên(Tống)", Some((161, 179)));
        crate::test_support::assert_nav_walk_towards(&snap,&nav,196,174);

        // Verify 1.5s post-click stall detector locks paid xaphu even if server didn't mention '3 bạc'
        let pid_stall = 102_002;
        record_xaphu_city_click(pid_stall, 350, 500_000);
        assert!(!check_xaphu_city_click_stalled(pid_stall, 350, 501_000));
        assert!(check_xaphu_city_click_stalled(pid_stall, 350, 501_600));
        assert!(is_paid_xaphu_locked(pid_stall, Some(77)));
        reset_xaphu_budget_lock_for_test();
    }

    #[test]
    fn u103_fast_dialog_pipeline_pacing() {
        use crate::engine_hook::action_pacing_duration;
        use crate::missions::kht2::sect_quest::sumon_daily::{
            plan_sumon_step, reset_sumon_device_state,
        };
        use atfarm_contracts::{DIALOG_ID_MSGSEL_BASE, DIALOG_ID_TALK_ADVANCE};
        use std::time::Duration;

        let default_tick = Duration::from_millis(500);
        let sel_pace = action_pacing_duration(
            &QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 3,
                option_index: 0,
            },
            default_tick,
        );
        let close_pace = action_pacing_duration(
            &QuestAction::CloseDialog {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 3,
                attempt: 0,
            },
            default_tick,
        );
        let interact_pace = action_pacing_duration(&QuestAction::NativeInteractNearest, default_tick);

        assert!(
            (150..=250).contains(&sel_pace.as_millis()),
            "SelectDialogOption pacing must be in 150..=250ms, got {:?}",
            sel_pace
        );
        assert!(
            (150..=250).contains(&close_pace.as_millis()),
            "CloseDialog pacing must be in 150..=250ms, got {:?}",
            close_pace
        );
        assert!(
            sel_pace < interact_pace,
            "Dialog pacing ({:?}) must be strictly faster than NPC interact pacing ({:?})",
            sel_pace,
            interact_pace
        );

        // Rapid 3-stage Sư Môn accept chain at Tử Hạc chân nhân (Map 312):
        // Every stage fires SelectDialogOption immediately on Tick 1 with ZERO WaitObserving!
        let dev_id = "ld-u103";
        reset_sumon_device_state(dev_id);
        let prof = mk_profile(dev_id, 1, "LDPlayer-1");
        let mut snap = crate::test_support::snapshot(103_001, 0xCAEE_7000, true, 400_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);

        // Page 1: 3-button menu -> selects index 0 ("cống hiến cho sư môn") immediately
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 3);
        snap.dialog_text = Some("Tử Hạc chân nhân: Tìm Bần đạo có việc gì?".to_string());
        snap.dialog_options = vec![
            "Ta muốn cống hiến cho sư môn (nhiệm vụ sư môn)".to_string(),
            "Ta muốn tra xem độ cống hiến".to_string(),
            "Ta muốn tìm hiểu độ cống hiến sư môn".to_string(),
        ];
        assert_eq!(
            plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 3,
                option_index: 0,
            })
        );

        // Page 2: accept without an unbound teleport while event clearance is unknown.
        snap.captured_at_ms += 200;
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        snap.dialog_text = Some("Tử Hạc chân nhân: Ngươi có đồng ý tiếp nhận nhiệm vụ sư môn?".to_string());
        snap.dialog_options = vec![
            "Đồng ý nhận nhiệm vụ".to_string(),
            "Để ta suy nghĩ lại".to_string(),
        ];
        assert_eq!(
            plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 0,
            })
        );

        // Page 3: Talk advance -> advances immediately
        snap.captured_at_ms += 200;
        snap.active_dialog_id = Some(DIALOG_ID_TALK_ADVANCE);
        snap.dialog_text = Some("Tử Hạc chân nhân: Hãy nhanh đi trừng trị yêu thú!".to_string());
        snap.dialog_options.clear();
        assert_eq!(
            plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_TALK_ADVANCE,
                option_index: 0,
            })
        );

        reset_sumon_device_state(dev_id);
    }

    #[test]
    fn u104_sumon_reaccept_after_handoff_and_regression() {
        use crate::missions::kht2::common::world_navigator::reset_xaphu_budget_lock_for_test;
        use crate::missions::kht2::main_quest::{
            mark_main_milestone_unavailable, reset_main_milestone_session_state,
        };
        use crate::missions::kht2::sect_quest::sumon_daily::{
            plan_sumon_step, reset_sumon_device_state,
        };
        use crate::plugins::{MainQuestPlugin, SideQuestPlugin, SumonQuestPlugin};
        use crate::scheduler::{PriorityScheduler, ScheduleDecision};
        use atfarm_contracts::{
            ActiveMission, InstanceTaskToggle, MonsterSnapshot, DIALOG_ID_MSGSEL_BASE,
        };
        use std::sync::Arc;

        let dev_id = "ld-u104";
        reset_sumon_device_state(dev_id);
        reset_main_milestone_session_state(dev_id);
        reset_xaphu_budget_lock_for_test();

        let mut prof = mk_profile(dev_id, 1, "LDPlayer-1");
        prof.tasks = vec![
            InstanceTaskToggle {
                task_id: "nv-chinhtuyen".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
            InstanceTaskToggle {
                task_id: "nv-sumon".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
            InstanceTaskToggle {
                task_id: "nv-phu".into(),
                enabled: true,
                status: "NOT_STARTED".into(),
            },
        ];

        let mut sched = PriorityScheduler::new();
        sched.register_plugin(Arc::new(MainQuestPlugin::new()));
        sched.register_plugin(Arc::new(SumonQuestPlugin::new()));
        sched.register_plugin(Arc::new(SideQuestPlugin::new()));

        // MainQuest Lv 15 milestone marked unavailable -> handoff at Tương Dương (350), Lv 15, gold = 77
        mark_main_milestone_unavailable(dev_id, 1000015);
        let mut snap = crate::test_support::snapshot(104_001, 0xCAEE_7000, true, 500_000);
        crate::test_support::allow_sumon_acceptance(&mut snap);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.gold = Some(77);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(350);
        snap.pos_x = Some(168);
        snap.pos_y = Some(189);
        snap.ktask_vars.insert(1, 25);
        snap.ktask_vars.insert(1002, 4);
        snap.sumon_daily_completed = Some(3);

        // 1. Scheduler hands off immediately to nv-sumon
        crate::test_support::allow_sumon_acceptance(&mut snap);
        let decision = sched.schedule(&crate::test_support::with_clear_terrain(&snap), &prof).decision;
        assert!(
            matches!(
                decision,
                ScheduleDecision::RunTask { ref task_id, handoff: Some(_) } if task_id == "nv-sumon"
            ),
            "Must hand off to nv-sumon after Lv 15 MainQuest unavailable, got {:?}",
            decision
        );

        // 2. At Tương Dương (350), nv-sumon walks straight to free Sứ giả môn phái (179, 185) — NEVER Xa phu!
        crate::test_support::assert_walk_towards(&snap,
            &plan_sumon_step(&crate::test_support::with_clear_terrain(&snap),&prof),179,185);

        // 3. Arrives at Võ Đang landing (312, 214/216) -> steps through staircase (218, 213) -> (222, 207) -> interacts with Tử Hạc chân nhân (229, 207)
        snap.map_id = Some(312);
        snap.pos_x = Some(214);
        snap.pos_y = Some(216);
        snap.captured_at_ms += 1_000;
        crate::test_support::assert_walk_towards(&snap,
            &plan_sumon_step(&crate::test_support::with_clear_terrain(&snap),&prof),229,207);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.captured_at_ms += 1_000;
        assert!(matches!(plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::EscalateUnknown { reason_code, .. } if reason_code == "NAV_EXACT_NPC_IDENTITY_MISSING"),
            "B8: coordinates alone cannot authorize NPC interaction; kind-6 dwID is required");

        // 4. Accept without teleport; event safety owns any subsequent movement.
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        snap.dialog_text = Some("Tử Hạc chân nhân: Nhận nhiệm vụ mới?".to_string());
        snap.dialog_options = vec![
            "Đồng ý nhận nhiệm vụ".to_string(),
            "Suy nghĩ lại".to_string(),
        ];
        assert_eq!(
            plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 0,
            })
        );

        // 5. SPEC_18 regression: Sư Môn #1713 (Độc Giáp Trùng trên Thúy Yên 404, spawn=null)
        // với KTask[2951]=6 cũ KHÔNG được bỏ Map 404 đi Map 202 (Thiết Giáp Trùng),
        // mà phải giữ đúng Map 404 và tuần tra/đánh ngay Độc Giáp Trùng!
        snap.active_dialog_id = None;
        snap.dialog_text = None;
        snap.dialog_options.clear();
        snap.map_id = Some(404);
        snap.pos_x = Some(192);
        snap.pos_y = Some(192);
        snap.ktask_vars.insert(2951, 6);
        snap.target_monster_name = Some("Độc Giáp Trùng".to_string());
        snap.active_missions = vec![ActiveMission {
            mission_id: 1713,
            step_id: Some(0),
            progress_current: 0,
            progress_target: 30,
            hyperlink_payload: None,
        }];
        snap.nearby_monsters.clear();
        let patrol_1713 = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        let patrol_point = crate::test_support::walk_point(&snap,&patrol_1713);
        assert!(patrol_point.map_cell().x_map > 10 && patrol_point.map_cell().y_map > 10);
        snap.nearby_monsters = vec![MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_index: 55,
            npc_id: 0x5678,
            name: "Độc Giáp Trùng".to_string(),
            map_id: 404,
            pos_x: 193,
            pos_y: 192,
            hp: 500,
            hp_max: 500,
            kind: 0,
        }];
        snap.captured_at_ms += 200;
        let combat_step = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert!(
            matches!(
                combat_step,
                StepPlan::Execute(
                    QuestAction::NativeSelectNpc { npc_index: 55, .. }
                        | QuestAction::NativeBasicAttack
                        | QuestAction::NativeAttackBurst { .. }
                )
            ),
            "After spotting Độc Giáp Trùng on Map 404, must immediately engage target monster, got {:?}",
            combat_step
        );

        reset_sumon_device_state(dev_id);
        reset_main_milestone_session_state(dev_id);
        reset_xaphu_budget_lock_for_test();
    }

    #[test]
    fn u105_auto_dismiss_map_and_bag_overlays_and_zero_blind_tap() {
        use crate::action_driver::{is_safe_non_hud_tap_point, UiActionMap};
        use crate::engine_hook::guard_zero_blind_tap;
        use crate::guards::GuardPipeline;
        use atfarm_contracts::{
            GuardKind, InstanceUtilityConfig, DIALOG_ID_MSGSEL_BASE,
        };

        let mut guards = GuardPipeline::new();
        let util = InstanceUtilityConfig::default();
        let mut snap = crate::test_support::snapshot(105_001, 0xCAEE_7000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.hp = Some(1600);
        snap.hp_max = Some(1663);
        snap.map_id = Some(407);
        snap.pos_x = Some(196);
        snap.pos_y = Some(206);

        // 1. Big Map overlay open -> G0OverlayDismissal emits CloseMapOverlay in 1 tick
        snap.is_map_overlay_open = true;
        let trig_map = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 100_000)
            .expect("Map overlay must trigger G0OverlayDismissal");
        assert_eq!(trig_map.kind, GuardKind::G0OverlayDismissal);
        assert_eq!(trig_map.action, Some(QuestAction::CloseMapOverlay));
        assert!(guard_zero_blind_tap(&crate::test_support::with_clear_terrain(&snap), &QuestAction::CloseMapOverlay).is_none());

        // 2. Map closed, Bag open (no shop/storebox) -> G0OverlayDismissal emits CloseBagOverlay in 1 tick
        snap.is_map_overlay_open = false;
        snap.is_bag_open = true;
        let trig_bag = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 100_200)
            .expect("Bag overlay must trigger G0OverlayDismissal");
        assert_eq!(trig_bag.kind, GuardKind::G0OverlayDismissal);
        assert_eq!(trig_bag.action, Some(QuestAction::CloseBagOverlay));
        assert!(guard_zero_blind_tap(&crate::test_support::with_clear_terrain(&snap), &QuestAction::CloseBagOverlay).is_none());

        // 3. When shop is open, Bag is legitimate -> G0OverlayDismissal does NOT fire CloseBagOverlay
        snap.ui_shop_open = true;
        let trig_shop = guards.evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 100_400);
        assert!(
            !matches!(
                trig_shop.as_ref().map(|t| (t.kind, t.action.as_ref())),
                Some((GuardKind::G0OverlayDismissal, Some(QuestAction::CloseBagOverlay)))
            ),
            "Must not dismiss bag while shop is legitimately open"
        );

        // 4. Zero-Blind-Tap Guard blocks SelectDialogOption & CloseDialog whenever active_dialog_id == None
        snap.ui_shop_open = false;
        snap.is_bag_open = false;
        snap.active_dialog_id = None;
        assert!(
            guard_zero_blind_tap(
                &crate::test_support::with_clear_terrain(&snap),
                &QuestAction::SelectDialogOption {
                    dialog_id: DIALOG_ID_MSGSEL_BASE + 3,
                    option_index: 0,
                }
            )
            .is_some(),
            "Zero-Blind-Tap must block SelectDialogOption when active_dialog_id is None"
        );
        assert!(
            guard_zero_blind_tap(
                &crate::test_support::with_clear_terrain(&snap),
                &QuestAction::CloseDialog {
                    dialog_id: DIALOG_ID_MSGSEL_BASE + 3,
                    attempt: 0,
                }
            )
            .is_some(),
            "Zero-Blind-Tap must block CloseDialog when active_dialog_id is None"
        );
        assert!(
            guard_zero_blind_tap(&crate::test_support::with_clear_terrain(&snap), &QuestAction::CloseMapOverlay).is_some(),
            "Zero-Blind-Tap must block CloseMapOverlay when map overlay is already closed"
        );
        assert!(
            guard_zero_blind_tap(&crate::test_support::with_clear_terrain(&snap), &QuestAction::CloseBagOverlay).is_some(),
            "Zero-Blind-Tap must block CloseBagOverlay when bag is already closed"
        );

        // 5. Fallback close points stay strictly outside fixed HUD zones (minimap, bag, top-right icons)
        let ui = UiActionMap::default();
        let outside = ui.points.get("dialog_close_outside").unwrap();
        let fallback = ui.points.get("dialog_close_fallback").unwrap();
        assert!(is_safe_non_hud_tap_point(outside.x, outside.y));
        assert!(is_safe_non_hud_tap_point(fallback.x, fallback.y));
        assert!(!is_safe_non_hud_tap_point(855, 112)); // minimap
        assert!(!is_safe_non_hud_tap_point(620, 500)); // bag / bottom-right HUD
        assert!(!is_safe_non_hud_tap_point(600, 50)); // top-right Tài khoản / Ngự các
    }

    #[test]
    fn u106_muoi_doc_decode_and_target_match() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker, MonsterSpawnsCatalog,
        };
        use crate::missions::kht2::common::universal_quest_resolver::{
            fold_vietnamese_ascii, match_target_monster_name,
        };
        use atfarm_contracts::{ActiveMission, InstanceUtilityConfig, MonsterSnapshot};

        // 1. All Vietnamese case/diacritic/NFD variants of "Muỗi độc" must match 100%
        assert_eq!(fold_vietnamese_ascii("Muỗi độc"), "muoi doc");
        assert_eq!(fold_vietnamese_ascii("Muỗi Độc"), "muoi doc");
        assert_eq!(fold_vietnamese_ascii("Muo\u{0302}\u{0303}i đo\u{0323}c"), "muoi doc");
        assert!(match_target_monster_name("Muỗi độc", "Muỗi độc"));
        assert!(match_target_monster_name("Muỗi Độc", "Muỗi độc"));
        assert!(match_target_monster_name("muoi doc", "Muỗi độc"));
        assert!(match_target_monster_name("Muo\u{0302}\u{0303}i đo\u{0323}c", "Muỗi độc"));

        // 2. Catalog resolves Sư Môn #1702 ("Muỗi độc") to Ngũ Độc Giáo (407) with valid spawn coords
        let kb = MonsterSpawnsCatalog::global();
        let resolved = kb
            .find_combat_target(1702, Some("Muỗi độc"), None, Some(407))
            .expect("#1702 Muỗi độc must resolve in MonsterSpawnsCatalog");
        assert_eq!(resolved.0, "Muỗi độc");
        assert_eq!(resolved.1, 407);
        assert!(resolved.2 > 0 && resolved.3 > 0);

        // 3. On Map 407 with live Muỗi độc in NpcPool -> locks nearest target immediately (0 blind clicks)
        let mut snap = crate::test_support::snapshot(106_001, 0xCAEE_7000, true, 200_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.sect_id = Some(2);
        snap.map_id = Some(407);
        snap.pos_x = Some(196);
        snap.pos_y = Some(206);
        snap.target_monster_name = Some("Muỗi độc".to_string());
        snap.nearby_monsters = vec![
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_index: 31,
                npc_id: 0xAA01,
                name: "Muỗi Độc".to_string(),
                map_id: 407,
                pos_x: 197,
                pos_y: 207,
                hp: 600,
                hp_max: 600,
                kind: 0,
            },
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_index: 32,
                npc_id: 0xAA02,
                name: "Rết độc".to_string(),
                map_id: 407,
                pos_x: 196,
                pos_y: 206,
                hp: 600,
                hp_max: 600,
                kind: 0,
            },
        ];
        let mission = ActiveMission {
            mission_id: 1702,
            step_id: Some(25),
            progress_current: 0,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let mut tracker = CombatTracker::new();
        let step = plan_combat_progress_with_tracker(
            &crate::test_support::with_clear_terrain(&snap),
            &InstanceUtilityConfig::default(),
            &mission,
            "Sư Môn #1702",
            &mut tracker,
        );
        assert_eq!(
            step,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 0xAA01,
                npc_index: 31,
            }),
            "Must immediately lock living Muỗi độc (npc_id=0xAA01), never unrelated Rết độc"
        );
    }

    #[test]
    fn u107_no_accidental_sumon_cancel_and_forbidden_keywords() {
        use crate::engine_hook::{compute_dialog_signature, DialogSignatureGuard};
        use crate::missions::kht2::common::npc_quiz_solver::{
            is_hard_forbidden_dialog_option, NpcQuizSolver,
        };
        use crate::missions::kht2::common::world_navigator::find_safe_dismiss_option;
        use crate::missions::kht2::sect_quest::sumon_daily::{
            evaluate_cancel_reason_for_device, plan_sumon_step, reset_sumon_device_state,
            sync_sumon_mission,
        };
        use atfarm_contracts::{ActiveMission, SumonQuestConfig, DIALOG_ID_MSGSEL_BASE};

        // 1. cancel_on_missing_task MUST default to false
        let def_cfg = SumonQuestConfig::default();
        assert!(!def_cfg.cancel_on_missing_task);

        // 2. Even if cancel_on_missing_task == true, missing target must persist >= 15s continuously
        let dev_id = "ld-u107";
        reset_sumon_device_state(dev_id);
        let cfg_missing = SumonQuestConfig {
            cancel_on_missing_task: true,
            ..SumonQuestConfig::default()
        };

        let active_unknown = ActiveMission {
            mission_id: 20149999,
            step_id: Some(0),
            progress_current: 0,
            progress_target: 20,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(107_001, 0xCAEE_7000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.sect_id = Some(2);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.active_missions = vec![active_unknown.clone()];

        let st = sync_sumon_mission(dev_id, Some(20149999));
        assert!(
            evaluate_cancel_reason_for_device(dev_id, &crate::test_support::with_clear_terrain(&snap), &active_unknown, &cfg_missing, &st)
                .is_none(),
            "Must NOT cancel immediately at t=0s"
        );
        snap.captured_at_ms = 114_999; // 14.999s
        assert!(
            evaluate_cancel_reason_for_device(dev_id, &crate::test_support::with_clear_terrain(&snap), &active_unknown, &cfg_missing, &st)
                .is_none(),
            "Must NOT cancel at 14.999s (< 15s)"
        );
        snap.captured_at_ms = 115_000; // 15.000s continuous
        assert!(
            evaluate_cancel_reason_for_device(dev_id, &crate::test_support::with_clear_terrain(&snap), &active_unknown, &cfg_missing, &st)
                .is_some(),
            "May cancel only after >= 15s continuous missing task when explicitly enabled"
        );

        // 3. HARD_FORBIDDEN_OPTION_KEYWORDS blocks all dangerous options
        for bad in [
            "Muốn hủy nhiệm vụ sư môn hiện tại",
            "Huỷ bỏ nhiệm vụ",
            "Xin từ chối nhiệm vụ này",
            "Từ chối",
            "Bỏ nhiệm vụ",
            "Dùng 10 Kim Phiếu hoàn thành nhanh",
        ] {
            assert!(
                is_hard_forbidden_dialog_option(bad),
                "Option '{bad}' must be hard-forbidden"
            );
        }

        // 4. find_safe_dismiss_option & normal plan_sumon_step NEVER select cancel/refuse/kim phieu
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 3);
        snap.dialog_text = Some("Tử Hạc chân nhân: Tìm Bần đạo có việc gì?".to_string());
        snap.dialog_options = vec![
            "Muốn hủy nhiệm vụ sư môn hiện tại".to_string(),
            "Xin từ chối".to_string(),
            "Dùng Kim Phiếu hoàn thành nhanh".to_string(),
        ];
        assert_eq!(
            find_safe_dismiss_option(&crate::test_support::with_clear_terrain(&snap)),
            None,
            "find_safe_dismiss_option must NEVER return a cancel/refuse/kim-phieu option"
        );
        let solver = NpcQuizSolver::load_default_kht2();
        assert!(
            !matches!(
                solver.solve(&crate::test_support::with_clear_terrain(&snap), false),
                crate::missions::kht2::common::npc_quiz_solver::QuizSolveOutcome::Matched { .. }
            ),
            "NpcQuizSolver must never match forbidden cancel options"
        );

        let prof = mk_profile(dev_id, 1, "LDPlayer-1");
        snap.active_missions = vec![ActiveMission {
            mission_id: 1702,
            step_id: Some(25),
            progress_current: 0,
            progress_target: 30,
            hyperlink_payload: None,
        }];
        snap.target_monster_name = Some("Muỗi độc".to_string());
        let plan_muoi_doc = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert!(
            !matches!(
                plan_muoi_doc,
                StepPlan::Execute(QuestAction::SelectDialogOption { option_index: 0..=2, .. })
            ),
            "Normal Sư Môn flow for Muỗi độc must NEVER click hủy/từ chối/Kim Phiếu, got {:?}",
            plan_muoi_doc
        );

        // 5. DialogSignatureGuard blocks double-clicking the exact same accept page signature
        let mut sig_guard = DialogSignatureGuard::new();
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        snap.dialog_text = Some("Tử Hạc chân nhân: Ngươi có đồng ý nhận nhiệm vụ Muỗi độc?".to_string());
        snap.dialog_options = vec![
            "Đồng ý nhận và đưa đến nơi làm nhiệm vụ".to_string(),
            "Để ta suy nghĩ lại".to_string(),
        ];
        let sig1 = compute_dialog_signature(&crate::test_support::with_clear_terrain(&snap));
        assert!(sig_guard.should_allow_select(&crate::test_support::with_clear_terrain(&snap), 0));
        assert!(
            !sig_guard.should_allow_select(&crate::test_support::with_clear_terrain(&snap), 0),
            "Must block second click while dialog_signature is unchanged"
        );
        // Once dialog_signature changes to a new page, selection is allowed again
        snap.dialog_text = Some("Tử Hạc chân nhân: Lên đường đi!".to_string());
        let sig2 = compute_dialog_signature(&crate::test_support::with_clear_terrain(&snap));
        assert_ne!(sig1, sig2);
        sig_guard.observe_snapshot(&crate::test_support::with_clear_terrain(&snap));
        assert!(sig_guard.should_allow_select(&crate::test_support::with_clear_terrain(&snap), 0));

        reset_sumon_device_state(dev_id);
    }

    #[test]
    fn u109_disconnect_and_sumon_cancel_per_device_isolation_and_regression() {
        use atfarm_contracts::{InstanceUtilityConfig, SumonQuestConfig};

        let prof_ld0 = InstanceProfile {
            schema_version: 1,
            app_id: "kht2".to_string(),
            device_id: "ld-0".to_string(),
            ld_index: 0,
            display_name: "LDPlayer".to_string(),
            enabled: true,
            tasks: vec![],
            extensions: serde_json::json!({
                "utilities": {
                    "page1": {
                        "auto_restart_on_disconnect": false,
                        "disconnect_retry_limit": 5,
                        "relogin_character_slot": 2,
                        "relogin_server_name": "S1. Thái Sơn"
                    }
                },
                "nv_sumon": {
                    "cancel_on_missing_task": true
                }
            }),
        };
        let prof_ld1 = InstanceProfile {
            schema_version: 1,
            app_id: "kht2".to_string(),
            device_id: "ld-1".to_string(),
            ld_index: 1,
            display_name: "LDPlayer-1".to_string(),
            enabled: true,
            tasks: vec![],
            extensions: serde_json::json!({}),
        };

        let util0 = InstanceUtilityConfig::from_extensions(&prof_ld0.extensions);
        let util1 = InstanceUtilityConfig::from_extensions(&prof_ld1.extensions);
        let sumon0 = SumonQuestConfig::from_extensions(&prof_ld0.extensions);
        let sumon1 = SumonQuestConfig::from_extensions(&prof_ld1.extensions);

        assert!(!util0.auto_restart_on_disconnect);
        assert_eq!(util0.disconnect_retry_limit, 5);
        assert_eq!(util0.relogin_character_slot, 2);
        assert_eq!(util0.relogin_server_name.as_deref(), Some("S1. Thái Sơn"));
        assert!(sumon0.cancel_on_missing_task);

        // ld-1 stays completely isolated with SPEC_19 defaults
        assert!(util1.auto_restart_on_disconnect);
        assert_eq!(util1.disconnect_retry_limit, 3);
        assert_eq!(util1.relogin_character_slot, 0);
        assert_eq!(util1.relogin_server_name, None);
        assert!(!sumon1.cancel_on_missing_task);
    }

    #[test]
    fn u110_strict_sticky_target_lock_ignores_closer_mob() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{ActiveMission, InstanceUtilityConfig, MonsterSnapshot};

        let mut tracker = CombatTracker::new();
        let util = InstanceUtilityConfig {
            auto_bind_basic_skill: false,
            ..InstanceUtilityConfig::default()
        };
        let mission = ActiveMission {
            mission_id: 1702,
            step_id: Some(25),
            progress_current: 0,
            progress_target: 30,
            hyperlink_payload: None,
        };

        let mut snap = crate::test_support::snapshot(110_001, 0xCAEE_7000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.map_id = Some(407);
        snap.pos_x = Some(199);
        snap.pos_y = Some(206);
        snap.target_monster_name = Some("Muỗi độc".to_string());
        snap.nearby_monsters = vec![MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 101,
            npc_index: 21,
            kind: 0,
            name: "Muỗi độc".to_string(),
            map_id: 407,
            pos_x: 202, // dist = 3
            pos_y: 206,
            hp: 60,
            hp_max: 100,
        }];

        // Tick 1: lock npc_id = 101
        let s1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        assert!(matches!(
            s1,
            StepPlan::Execute(QuestAction::NativeSelectNpc { npc_id: 101, .. })
        ));
        assert_eq!(tracker.locked_target_id(), Some(101));

        // Tick 2: closer mob npc_id = 102 (hp=100%, dist=1) appears while 101 is still at hp=60%, dist=3
        // AND even if 101 steps to dist=7 (> ATTACK_RANGE), MUST NOT switch to 102!
        snap.captured_at_ms = 100_500;
        snap.nearby_monsters = vec![
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 101,
                npc_index: 21,
                kind: 0,
                name: "Muỗi độc".to_string(),
                map_id: 407,
                pos_x: 202,
                pos_y: 206,
                hp: 60,
                hp_max: 100,
            },
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 102,
                npc_index: 22,
                kind: 0,
                name: "Muỗi độc".to_string(),
                map_id: 407,
                pos_x: 200, // dist = 1 (closer!)
                pos_y: 206,
                hp: 100,
                hp_max: 100,
            },
        ];
        let s2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        assert!(matches!(s2, StepPlan::Execute(QuestAction::NativeAttackBurst { .. })));
        assert_eq!(tracker.locked_target_id(), Some(101));

        // Even when 101 moves to dist=7 (> ATTACK_RANGE), keep chasing 101 — NEVER switch to 102!
        snap.captured_at_ms = 101_000;
        snap.nearby_monsters[0].pos_x = 206; // dist = 7
        let s3 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        crate::test_support::assert_walk_towards(&snap,&s3,206,206);
        assert_eq!(tracker.locked_target_id(), Some(101));

        // Only when 101 reaches hp == 0 -> release cleanly and switch to 102!
        snap.captured_at_ms = 101_500;
        snap.nearby_monsters[0].hp = 0;
        let s4 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        // SPEC_25: observe a fresh drop window before acquiring the next target.
        assert!(matches!(s4, StepPlan::WaitObserving { .. }));
        snap.captured_at_ms += 1_000;
        let s5 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        assert!(matches!(s5, StepPlan::Execute(QuestAction::NativeSelectNpc { npc_id: 102, .. })));
        assert_eq!(tracker.locked_target_id(), Some(102));
    }

    #[test]
    fn u111_sticky_target_survives_one_tick_drop_and_potion_guard() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{ActiveMission, InstanceUtilityConfig, MonsterSnapshot};

        let mut tracker = CombatTracker::new();
        let util = InstanceUtilityConfig {
            auto_bind_basic_skill: false,
            ..InstanceUtilityConfig::default()
        };
        let mission = ActiveMission {
            mission_id: 1702,
            step_id: Some(25),
            progress_current: 0,
            progress_target: 30,
            hyperlink_payload: None,
        };

        let mut snap = crate::test_support::snapshot(111_001, 0xCAEE_7000, true, 200_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.map_id = Some(407);
        snap.pos_x = Some(199);
        snap.pos_y = Some(206);
        snap.target_monster_name = Some("Muỗi độc".to_string());
        snap.nearby_monsters = vec![
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 101,
                npc_index: 21,
                kind: 0,
                name: "Muỗi độc".to_string(),
                map_id: 407,
                pos_x: 200,
                pos_y: 206,
                hp: 100,
                hp_max: 100,
            },
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 102,
                npc_index: 22,
                kind: 0,
                name: "Muỗi độc".to_string(),
                map_id: 407,
                pos_x: 201,
                pos_y: 206,
                hp: 100,
                hp_max: 100,
            },
        ];

        // Lock 101 (nearest full-HP) then damage it to 70%
        let _ = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        snap.nearby_monsters[0].hp = 70;
        snap.captured_at_ms = 200_300;
        let _ = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        assert_eq!(tracker.locked_target_id(), Some(101));

        // 1-2 tick NpcPool drop: 101 disappears for 2 ticks while 102 is still visible -> MUST HOLD LOCK on 101!
        let saved_101 = snap.nearby_monsters.remove(0);
        snap.captured_at_ms = 200_600;
        let drop1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        assert!(matches!(drop1, StepPlan::WaitObserving { .. }));
        assert_eq!(tracker.locked_target_id(), Some(101));

        snap.captured_at_ms = 200_800;
        let drop2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        assert!(matches!(drop2, StepPlan::WaitObserving { .. }));
        assert_eq!(tracker.locked_target_id(), Some(101));

        // 101 reappears on tick 3 -> resumes attacking 101 without re-selecting 102!
        snap.nearby_monsters.insert(0, saved_101);
        snap.captured_at_ms = 201_000;
        let back = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        assert!(matches!(back, StepPlan::Execute(QuestAction::NativeAttackBurst { .. })));
        assert_eq!(tracker.locked_target_id(), Some(101));

        // Simulate G1EmergencyPotion guard interrupting for 2_500 ms + 4s wait (total 6.5s < 8.0s damaged watchdog + guard pause)
        tracker.pause_watchdog_for_guard(2_500);
        snap.captured_at_ms = 207_500;
        let after_guard =
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "NV Sư Môn", &mut tracker);
        assert!(matches!(
            after_guard,
            StepPlan::Execute(QuestAction::NativeAttackBurst { .. })
        ));
        assert_eq!(tracker.locked_target_id(), Some(101));
        assert!(!tracker.is_blacklisted(101, snap.captured_at_ms));
    }

    #[test]
    fn u112_zero_vendor_closed_spam_and_player_stall_filter() {
        use crate::engine_hook::{guard_zero_blind_tap, project_combat_target_point};
        use crate::missions::kht2::common::loot_collector::{
            should_loot_ground_item, ActionRejectBackoff, INTERACT_REJECT_BACKOFF_ATTEMPTS,
        };
        use atfarm_contracts::{
            GroundItemSnapshot, InstanceUtilityConfig, MonsterSnapshot, NearbyPlayerSnapshot,
        };

        let mut snap = crate::test_support::snapshot(112_001, 0xCAEE_7000, true, 300_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(407);
        snap.pos_x = Some(199);
        snap.pos_y = Some(206);
        snap.ui_shop_open = false;
        snap.ui_storebox_open = false;
        snap.nearby_players = vec![NearbyPlayerSnapshot {
            npc_id: 5555,
            npc_index: 2,
            name: "ShopSau123".to_string(),
            map_id: 407,
            pos_x: 200,
            pos_y: 206,
            level: 30,
            in_team: false,
            refuse_team: false,
            pk_mode: Some(atfarm_contracts::PkMode::LuyenCong),
        }];
        snap.nearby_monsters = vec![MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 9999,
            npc_index: 56,
            kind: 0,
            name: "Muỗi độc".to_string(),
            map_id: 407,
            pos_x: 201,
            pos_y: 207,
            hp: 100,
            hp_max: 100,
        }];

        // 1. Must block close_shop / close_storebox when shop/storebox are not open
        assert!(guard_zero_blind_tap(
            &crate::test_support::with_clear_terrain(&snap),
            &QuestAction::TriggerQuestHyperlink {
                mission_id: 0,
                payload: "close_shop".to_string(),
            }
        )
        .is_some());
        assert!(guard_zero_blind_tap(
            &crate::test_support::with_clear_terrain(&snap),
            &QuestAction::TriggerQuestHyperlink {
                mission_id: 0,
                payload: "close_storebox".to_string(),
            }
        )
        .is_some());

        // 2. Must block NativeSelectNpc targeting a Player / Vendor Stall (m_Kind == Player)
        assert!(guard_zero_blind_tap(
            &crate::test_support::with_clear_terrain(&snap),
            &QuestAction::NativeSelectNpc {
                npc_id: 5555,
                npc_index: 2,
            }
        )
        .is_some());
        // Valid monster passes guard & projects cleanly inside safe playfield outside HUD
        assert!(guard_zero_blind_tap(
            &crate::test_support::with_clear_terrain(&snap),
            &QuestAction::NativeSelectNpc {
                npc_id: 9999,
                npc_index: 56,
            }
        )
        .is_none());
        // When a player/stall is within <= 8 cells, playfield tap is suppressed to prevent opening Cửa hiệu
        assert!(project_combat_target_point(&crate::test_support::with_clear_terrain(&snap), 9999).is_none());
        let mut snap_clear = snap.clone();
        snap_clear.nearby_players.clear();
        let proj = project_combat_target_point(&crate::test_support::with_clear_terrain(&snap_clear), 9999);
        assert!(proj.is_some());

        // 3. Loot collector filters out player/stall entities AND ActionRejectBackoff backs off after 2 unchanged attempts
        let util = InstanceUtilityConfig::default();
        let stall_obj = GroundItemSnapshot {
            obj_index: 12,
            obj_id: 5555,
            kind: 5,
            name: "Sạp hàng ShopSau123".to_string(),
            map_id: 407,
            pos_x: 200,
            pos_y: 206,
            ..Default::default()
        };
        assert!(!should_loot_ground_item(&stall_obj, &crate::test_support::with_clear_terrain(&snap), &util));

        let mut backoff = ActionRejectBackoff::new();
        assert_eq!(INTERACT_REJECT_BACKOFF_ATTEMPTS, 2);
        assert!(!backoff.is_backing_off("pickup:8888", 300_000));
        assert!(!backoff.record_unchanged("pickup:8888", 300_200));
        assert!(backoff.record_unchanged("pickup:8888", 300_500));
        assert!(backoff.is_backing_off("pickup:8888", 301_000));
        assert!(!backoff.is_backing_off("pickup:8888", 304_000));
        backoff.record_state_changed("pickup:8888");
        assert!(!backoff.is_backing_off("pickup:8888", 304_100));
    }

    #[test]
    fn u113_spec20_regression_preserves_quest_first_overlays_and_fast_dialog() {
        use crate::engine_hook::action_pacing_duration;
        use crate::guards::GuardPipeline;
        use atfarm_contracts::{GuardKind, InstanceUtilityConfig};
        use std::time::Duration;

        // Overlays still trigger G0OverlayDismissal cleanly
        let mut snap = crate::test_support::snapshot(113_001, 0xCAEE_7000, true, 400_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(407);
        snap.hp = Some(1663);
        snap.hp_max = Some(1663);
        snap.mp = Some(87);
        snap.mp_max = Some(87);
        snap.is_map_overlay_open = true;
        let util = InstanceUtilityConfig::default();
        let mut guards = GuardPipeline::new();
        let trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 400_000)
            .expect("G0OverlayDismissal");
        assert_eq!(trig.kind, GuardKind::G0OverlayDismissal);
        assert_eq!(trig.action, Some(QuestAction::CloseMapOverlay));

        // Fast pacing preserved for ToggleSkillWheel / TapCombatTarget / SelectDialogOption
        assert_eq!(
            action_pacing_duration(&QuestAction::ToggleSkillWheel, Duration::from_secs(1)),
            Duration::from_millis(180)
        );
        assert_eq!(
            action_pacing_duration(
                &QuestAction::TapCombatTarget {
                    norm_x: 480,
                    norm_y: 245,
                },
                Duration::from_secs(1)
            ),
            Duration::from_millis(140)
        );
    }

    #[test]
    fn u114_atomic_weapon_sell_rebuy_and_empty_slot_recovery() {
        use crate::missions::kht2::common::weapon_manager::{
            can_safely_sell_broken_weapon, plan_weapon_guard, SectWeaponsCatalog,
        };
        use atfarm_contracts::{
            BagItemSnapshot, GuardKind, InstanceUtilityConfig, QuestAction, ShopItemSnapshot,
        };

        let util = InstanceUtilityConfig {
            auto_equip_buy_weapon: true,
            sell_broken_equip: true,
            ..Default::default()
        };
        let spec = SectWeaponsCatalog::global()
            .find_branch(2, Some(15)) // Võ Đang Tục Gia (Bút, detail=9)
            .expect("Võ Đang Tục Gia spec");

        // 1. Atomic Guard: broken weapon 0/60 + only 37 đồng (cannot afford 1124 xu Phán Quan bút) -> FORBID selling!
        let mut snap = crate::test_support::snapshot(114_001, 0xCB25_C000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(350);
        snap.pos_x = Some(180);
        snap.pos_y = Some(180);
        snap.gold = Some(37);
        snap.ui_shop_open = true;
        snap.bag_items = vec![BagItemSnapshot {
            n_idx: 7,
            place: 1,
            genre: 0,
            detail: 9,
            particular: 1,
            count: 0,
            max_count: 60,
            level_req: 10,
            name: "Phán Quan bút (hỏng)".to_string(),
            ..Default::default()
        }];
        snap.shop_items = vec![ShopItemSnapshot {
            n_idx: 20,
            genre: 0,
            detail: 9,
            particular: 1,
            level_req: 10,
            price_xu: 1124,
            name: "Phán Quan bút".to_string(),
        }];
        assert!(!can_safely_sell_broken_weapon(
            &crate::test_support::with_clear_terrain(&snap),
            spec,
            15,
            &util,
            snap.bag_items.first()
        ));
        let guard_low_gold = plan_weapon_guard(&crate::test_support::with_clear_terrain(&snap), &util).expect("must close shop safely");
        assert_eq!(guard_low_gold.kind, GuardKind::G9WeaponCheck);
        assert_eq!(
            guard_low_gold.action,
            Some(QuestAction::TriggerQuestHyperlink {
                mission_id: 0,
                payload: "close_shop".to_string(),
            })
        );

        // 2. Sufficient gold (1500 >= 1124) inside Weapon Shop -> sells broken weapon -> buys Phán Quan bút -> equips immediately
        snap.gold = Some(1500);
        assert!(can_safely_sell_broken_weapon(
            &crate::test_support::with_clear_terrain(&snap),
            spec,
            15,
            &util,
            snap.bag_items.first()
        ));
        let unequip_step = plan_weapon_guard(&crate::test_support::with_clear_terrain(&snap), &util).expect("unequip broken weapon");
        assert!(matches!(
            unequip_step.action,
            Some(QuestAction::NativeEquipItem { n_idx: 7, .. })
        ));
        snap.bag_items[0].place = 2;
        let sell_step = plan_weapon_guard(&crate::test_support::with_clear_terrain(&snap), &util).expect("sell broken weapon");
        assert_eq!(
            sell_step.action,
            Some(QuestAction::NativeSellItem { n_idx: 7 })
        );
        snap.bag_items.clear();
        let buy_step = plan_weapon_guard(&crate::test_support::with_clear_terrain(&snap), &util).expect("buy Phán Quan bút");
        assert_eq!(
            buy_step.action,
            Some(QuestAction::NativeBuyItem {
                shop_n_idx: 20,
                count: 1,
            })
        );
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 99,
            place: 2,
            genre: 0,
            detail: 9,
            particular: 1,
            count: 60,
            max_count: 60,
            level_req: 10,
            name: "Phán Quan bút".to_string(),
            ..Default::default()
        });
        let equip_new = plan_weapon_guard(&crate::test_support::with_clear_terrain(&snap), &util).expect("equip newly bought weapon");
        assert!(matches!(
            equip_new.action,
            Some(QuestAction::NativeEquipItem { n_idx: 99, .. })
        ));

        // 3. Empty weapon slot & low gold (37 đồng) + 1 spare white pants (durability 60/60) outside shop -> NO ping-pong to shop!
        snap.ui_shop_open = false;
        snap.bag_items = vec![BagItemSnapshot {
            n_idx: 88,
            place: 2,
            genre: 0,
            detail: 101,
            particular: 12,
            count: 60, // durability 60/60, NOT 60 stacked items!
            max_count: 60,
            level_req: 10,
            name: "Quần vải trắng".to_string(),
            ..Default::default()
        }];
        snap.gold = Some(37);
        assert!(
            plan_weapon_guard(&crate::test_support::with_clear_terrain(&snap), &util).is_none(),
            "empty weapon slot with 37 đồng + 1 spare pants must NOT ping-pong to shop"
        );
    }

    #[test]
    fn u115_bag_auto_sell_filter_and_auto_sort() {
        use crate::guards::GuardPipeline;
        use crate::missions::kht2::common::inventory_bank::{
            is_item_sellable, select_sellable_bag_items, should_trigger_sell_bag,
        };
        use atfarm_contracts::{
            BagItemSnapshot, BagSellConfig, GuardKind, InstanceUtilityConfig, ItemQuality,
            QuestAction, SellItemCategory, SellLocationPriority,
        };

        let util = InstanceUtilityConfig {
            auto_sell_when_full: true,
            sell_bag_trigger_free_slots: 2,
            auto_equip_buy_weapon: false,
            auto_equip_best_gear: false,
            auto_buy_hp_potion: false,
            auto_buy_mp_potion: false,
            buy_dai_hoan_don: false,
            buy_bach_van_tan: false,
            buy_ngoc_linh_tan: false,
            bag_sell: BagSellConfig {
                sell_on_bag_full_or_heavy: true,
                sell_location_priority: SellLocationPriority::NearestLocation,
                sell_categories: vec![SellItemCategory::Equipment, SellItemCategory::Gathering],
                keep_custom_gear_enabled: true,
                keep_gear_min_level: 10,
                keep_gear_min_quality: ItemQuality::Green,
                ..Default::default()
            },
            ..Default::default()
        };

        let white_junk_eq = BagItemSnapshot {
            n_idx: 10,
            place: 2,
            genre: 0,
            detail: 100,
            level_req: 5,
            quality_tier: 0,
            count: 1,
            name: "Áo vải trắng".to_string(),
            ..Default::default()
        };
        let green_keep_eq = BagItemSnapshot {
            n_idx: 11,
            place: 2,
            genre: 0,
            detail: 100,
            level_req: 15,
            quality_tier: 2, // Green >= Green && Lv 15 >= 10 -> MUST KEEP!
            count: 1,
            name: "Thanh Y xanh lá".to_string(),
            ..Default::default()
        };
        let quest_item = BagItemSnapshot {
            n_idx: 12,
            place: 2,
            genre: 2,
            detail: 0,
            count: 1,
            name: "Vật phẩm nhiệm vụ".to_string(),
            ..Default::default()
        };
        let hp_pot = BagItemSnapshot {
            n_idx: 13,
            place: 2,
            genre: 1,
            detail: 0,
            count: 20,
            name: "Bạch Vân tán".to_string(),
            ..Default::default()
        };
        let charm = BagItemSnapshot {
            n_idx: 14,
            place: 2,
            genre: 2,
            detail: 5,
            count: 20,
            name: "Thổ Địa Phù".to_string(),
            ..Default::default()
        };

        assert!(is_item_sellable(&white_junk_eq, &util));
        assert!(!is_item_sellable(&green_keep_eq, &util));
        assert!(!is_item_sellable(&quest_item, &util));
        assert!(!is_item_sellable(&hp_pot, &util));
        assert!(!is_item_sellable(&charm, &util));

        // Heavy bag (>= 85% weight) triggers auto-sell even when free slots > 2
        let mut snap = crate::test_support::snapshot(115_001, 0xCB25_C000, true, 20_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(350);
        snap.pos_x = Some(180);
        snap.pos_y = Some(180);
        snap.hp = Some(1000);
        snap.hp_max = Some(1000);
        snap.mp = Some(100);
        snap.mp_max = Some(100);
        snap.gold = Some(100);
        snap.free_bag_slots = Some(20);
        snap.bag_weight = Some(2300);
        snap.bag_weight_max = Some(2592); // 88.7% >= 85%
        snap.ui_shop_open = true;
        snap.bag_items = vec![
            white_junk_eq.clone(),
            green_keep_eq.clone(),
            quest_item.clone(),
            hp_pot.clone(),
            charm.clone(),
        ];
        assert!(should_trigger_sell_bag(&crate::test_support::with_clear_terrain(&snap), &util));
        assert_eq!(select_sellable_bag_items(&snap, &util).len(), 1);

        // Guard pipeline sells white junk then IMMEDIATELY triggers ClickSortBagButton (Sắp xếp)!
        let mut guards = GuardPipeline::new();
        let sell_trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 20_000)
            .expect("sell white junk");
        assert_eq!(sell_trig.kind, GuardKind::G5BagFull);
        assert_eq!(
            sell_trig.action,
            Some(QuestAction::NativeSellItem { n_idx: 10 })
        );

        // Item sold -> next tick MUST immediately trigger auto-sort (`ClickSortBagButton`)!
        snap.bag_items.retain(|it| it.n_idx != 10);
        snap.gold = Some(150);
        let sort_trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), 21_000)
            .expect("auto sort after sell");
        assert_eq!(sort_trig.kind, GuardKind::G8BagSort);
        assert_eq!(sort_trig.action, Some(QuestAction::ClickSortBagButton));
        assert!(sort_trig.reason.contains("+50 xu"));
    }

    #[test]
    fn u116_per_device_custom_stat_allocation_and_level_up_caps() {
        use crate::missions::kht2::common::stat_levelup::{
            plan_levelup_with_config, plan_stat_allocation_if_needed, zero_pct_stat_warning,
        };
        use atfarm_contracts::InstanceProfile;

        let make_profile = |dev: &str, ch: serde_json::Value| InstanceProfile {
            schema_version: 1,
            app_id: "kht2".to_string(),
            device_id: dev.to_string(),
            ld_index: 1,
            display_name: dev.to_string(),
            enabled: true,
            tasks: vec![],
            extensions: serde_json::json!({
                "utilities": { "page2": { "character": ch } }
            }),
        };

        // 1. Custom 15% Thân pháp + 85% Linh hoạt (ld-1) with 5 free points -> [0, 1, 0, 0, 4] (0 Str, 0 Vit!)
        let p_ld1 = make_profile(
            "ld-1",
            serde_json::json!({
                "auto_level_up_enabled": true,
                "auto_level_up_max_level": 80,
                "level_up_require_sect_contrib_enabled": true,
                "level_up_min_sect_contrib": 30,
                "auto_allocate_stats_enabled": true,
                "stat_strength_pct": 0,
                "stat_agility_pct": 15,
                "stat_energy_pct": 0,
                "stat_vitality_pct": 0,
                "stat_dexterity_pct": 85
            }),
        );
        let mut snap = crate::test_support::snapshot(116_001, 0xCB25_C000, true, 30_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.exp = Some(6415);
        snap.exp_next_level = Some(6000);
        snap.can_level_up = true;
        snap.stat_points_free = Some(5);
        snap.sect_contribution = Some(10); // < 30 -> level up MUST wait!
        assert!(plan_levelup_with_config(&crate::test_support::with_clear_terrain(&snap), &p_ld1).is_none());

        snap.sect_contribution = Some(30); // >= 30 -> level up fires!
        assert_eq!(
            plan_levelup_with_config(&crate::test_support::with_clear_terrain(&snap), &p_ld1),
            Some(StepPlan::Execute(QuestAction::NativeLevelUp))
        );

        // At cap Lv.80 -> stops leveling up!
        snap.level = Some(80);
        assert!(plan_levelup_with_config(&crate::test_support::with_clear_terrain(&snap), &p_ld1).is_none());

        // Stat allocation strictly follows 15% Agi + 85% Dex -> 0 Str, 0 Vit!
        assert_eq!(
            plan_stat_allocation_if_needed(&crate::test_support::with_clear_terrain(&snap), &p_ld1),
            Some(StepPlan::Execute(QuestAction::NativeAllocateStat {
                strength: 0,
                agility: 1,
                energy: 0,
                vitality: 0,
                dexterity: 4,
            }))
        );

        // 2. All 5 sliders = 0% on ld-2 -> allocates 0 points & returns gentle warning (NEVER hardcoded Str+Vit!)
        let p_ld2 = make_profile(
            "ld-2",
            serde_json::json!({
                "auto_allocate_stats_enabled": true,
                "stat_strength_pct": 0,
                "stat_agility_pct": 0,
                "stat_energy_pct": 0,
                "stat_vitality_pct": 0,
                "stat_dexterity_pct": 0
            }),
        );
        assert!(plan_stat_allocation_if_needed(&crate::test_support::with_clear_terrain(&snap), &p_ld2).is_none());
        assert!(zero_pct_stat_warning(&crate::test_support::with_clear_terrain(&snap), &p_ld2).is_some());
    }

    #[test]
    fn u117_ram_verified_side_quest_30_of_30_and_stop_first_policy() {
        use crate::missions::kht2::sect_quest::sumon_daily::{
            record_sumon_death, reset_sumon_device_state, SumonDeathOutcome,
        };
        use crate::missions::kht2::side_quest::side_quest_runner::{
            plan_next_side_quest, SideQuestCatalogEntry,
        };
        use crate::plugins::side_quest::{
            record_side_death, reset_side_device_state, SideDeathOutcome,
        };
        use atfarm_contracts::{
            ActiveMission, MonsterSnapshot, SideQuestConfig, SumonQuestConfig,
        };
        use std::collections::{HashMap, HashSet};

        // 1. Default death_limit_action for BOTH Sumon & SideQuest MUST be "stop_task" (Dừng chức năng)
        let sumon_def = SumonQuestConfig::default();
        let side_def = SideQuestConfig::default();
        assert_eq!(sumon_def.normalized_death_action(), "stop_task");
        assert!(!sumon_def.cancel_on_missing_task);
        assert_eq!(side_def.normalized_death_action(), "stop_task");
        assert!(!side_def.cancel_on_missing_task);

        // 2. After 3 deaths under default Stop-First policy -> StopSumonTask / StopSideTask (0 accidental cancels!)
        reset_sumon_device_state("u117-dev");
        reset_side_device_state("u117-dev");
        for _ in 0..2 {
            assert!(matches!(
                record_sumon_death("u117-dev", Some(1702), &sumon_def),
                SumonDeathOutcome::ContinueRespawn { .. }
            ));
            crate::missions::kht2::sect_quest::sumon_daily::on_sumon_alive("u117-dev");
            assert!(matches!(
                record_side_death("u117-dev", Some(2003), &side_def),
                SideDeathOutcome::ContinueRespawn { .. }
            ));
            crate::plugins::side_quest::on_side_alive("u117-dev");
        }
        assert_eq!(
            record_sumon_death("u117-dev", Some(1702), &sumon_def),
            SumonDeathOutcome::StopSumonTask { deaths: 3, limit: 3 }
        );
        assert_eq!(
            record_side_death("u117-dev", Some(2003), &side_def),
            SideDeathOutcome::StopSideTask { deaths: 3, limit: 3 }
        );

        // 3. Side quest 29/30 MUST keep fighting; 30/30 MUST switch to turn-in navigation!
        let catalog = vec![SideQuestCatalogEntry {
            id: "trung_tri_tho_xam".to_string(),
            name: "Trừng trị Thỏ xám".to_string(),
            mission_id: 2003,
            min_level: 5,
            dialog_options: HashMap::new(),
        }];
        let mut snap = crate::test_support::snapshot(117_001, 0xCB25_C000, true, 40_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(15);
        snap.map_id = Some(102);
        snap.pos_x = Some(180);
        snap.pos_y = Some(180);
        snap.nearby_monsters = vec![MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 42,
            npc_index: 5,
            kind: 0,
            name: "Thỏ xám".to_string(),
            map_id: 102,
            pos_x: 181,
            pos_y: 180,
            hp: 100,
            hp_max: 100,
        }];
        snap.active_missions = vec![ActiveMission {
            mission_id: 2003,
            step_id: Some(1),
            progress_current: 29,
            progress_target: 30,
            hyperlink_payload: Some("turnin:2003".to_string()),
        }];
        let step_29 = plan_next_side_quest(&crate::test_support::with_clear_terrain(&snap), &catalog, &HashSet::new());
        assert!(
            !matches!(
                step_29,
                StepPlan::Execute(QuestAction::TriggerQuestHyperlink { .. })
            ),
            "at 29/30 side quest must stay in combat, got {step_29:?}"
        );

        snap.active_missions[0].progress_current = 30;
        let step_30 = plan_next_side_quest(&crate::test_support::with_clear_terrain(&snap), &catalog, &HashSet::new());
        assert_eq!(
            step_30,
            StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
                mission_id: 2003,
                payload: "turnin:2003".to_string(),
            })
        );
    }

    #[test]
    fn u118_spec21_regression_preserves_u01_to_u113_sticky_lock_and_zero_vendor_spam() {
        use crate::missions::kht2::common::combat_and_loot::plan_combat_progress;
        use atfarm_contracts::{ActiveMission, MonsterSnapshot, TaskRuntimeStatus};

        // TaskRuntimeStatus::Stopped renders Vietnamese label "Dừng chức năng"
        assert_eq!(TaskRuntimeStatus::Stopped.label_vi(), "Dừng chức năng");

        // Strict Sticky Target Lock still holds wounded monster #8001 over closer healthy #8002
        let mut snap = crate::test_support::snapshot(118_001, 0xCB25_C000, true, 50_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(407);
        snap.pos_x = Some(200);
        snap.pos_y = Some(200);
        snap.target_monster_name = Some("Muỗi độc".to_string());
        snap.nearby_monsters = vec![
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 8001,
                npc_index: 10,
                kind: 0,
                name: "Muỗi độc".to_string(),
                map_id: 407,
                pos_x: 201,
                pos_y: 200,
                hp: 100,
                hp_max: 100,
            },
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 8002,
                npc_index: 11,
                kind: 0,
                name: "Muỗi độc".to_string(),
                map_id: 407,
                pos_x: 204,
                pos_y: 200,
                hp: 100,
                hp_max: 100,
            },
        ];
        let mission = ActiveMission {
            mission_id: 1702,
            step_id: Some(1),
            progress_current: 5,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let s1 = plan_combat_progress(&crate::test_support::with_clear_terrain(&snap), &mission, "Sư Môn");
        assert!(matches!(
            s1,
            StepPlan::Execute(QuestAction::NativeSelectNpc { npc_id: 8001, .. })
        ));
        // Wounded #8001 moves slightly further than healthy #8002 -> MUST stay locked on #8001!
        snap.captured_at_ms = 51_000;
        snap.nearby_monsters[0].hp = 45;
        snap.nearby_monsters[0].pos_x = 202;
        snap.nearby_monsters[1].pos_x = 201;
        let s2 = plan_combat_progress(&crate::test_support::with_clear_terrain(&snap), &mission, "Sư Môn");
        assert!(matches!(
            s2,
            StepPlan::Execute(QuestAction::NativeAttackBurst { .. })
        ));
    }

    #[test]
    fn u119_unwalkable_target_recovery_escapes_blocked_coord() {
        use crate::missions::kht2::common::world_navigator::{
            navigate_to_npc, reset_anti_stuck_walker_for_test, AntiStuckWalker,
            UNWALKABLE_POINT_TTL_MS, UNWALKABLE_STALL_DETECT_MS,
        };

        reset_anti_stuck_walker_for_test();
        let mut walker = AntiStuckWalker::new();

        // 1. First command sends NativeWalkTo(186, 174) from Tây Biện Kinh (175, 175)
        let p0 = walker.plan_native_step_with_recovery(203, 175, 175, 186, 174, false, 10_000);
        assert_eq!(
            p0,
            StepPlan::Execute(QuestAction::NativeWalkTo {
                x_map: 186,
                y_map: 174,
            })
        );

        // 2. Within grace period (< 1.2s), MUST wait cleanly instead of spamming (186, 174)!
        let p_wait = walker.plan_native_step_with_recovery(203, 175, 175, 186, 174, false, 10_500);
        assert!(
            matches!(p_wait, StepPlan::WaitObserving { .. }),
            "Must NOT spam NativeWalkTo(186, 174) during grace period, got {p_wait:?}"
        );

        // 3. After >= 1.2s with !is_moving and < 2 tiles moved:
        //    - (203, 186, 174) is cached unwalkable for 90s
        //    - emits cliff-escape NudgeMove(700ms) + diagnostic message
        let t_detect = 10_000 + UNWALKABLE_STALL_DETECT_MS;
        let p_nudge =
            walker.plan_native_step_with_recovery(203, 175, 175, 186, 174, false, t_detect);
        assert!(
            matches!(
                p_nudge,
                StepPlan::Execute(QuestAction::NudgeMove {
                    duration_ms: 700,
                    ..
                })
            ),
            "Expected cliff-escape NudgeMove(700ms) after blocked coord, got {p_nudge:?}"
        );
        assert!(walker.is_point_unwalkable(203, 186, 174, t_detect + 1_000));
        assert!(walker.is_point_unwalkable(203, 186, 174, t_detect + UNWALKABLE_POINT_TTL_MS - 1));
        assert!(!walker.is_point_unwalkable(203, 186, 174, t_detect + UNWALKABLE_POINT_TTL_MS + 1));
        assert!(
            walker
                .take_diagnostic()
                .is_some_and(|msg| msg.contains("186,174")),
            "Expected diagnostic message naming blocked coord (186,174)"
        );

        // 4. Subsequent step MUST pick a spiral fallback coordinate biased toward (175, 175),
        //    NEVER repeating the blacklisted (186, 174)!
        let p_spiral =
            walker.plan_native_step_with_recovery(203, 175, 175, 186, 174, false, t_detect + 800);
        match p_spiral {
            StepPlan::Execute(QuestAction::NativeWalkTo { x_map, y_map }) => {
                assert_ne!((x_map, y_map), (186, 174));
                assert!(
                    (x_map - 186).abs().max((y_map - 174).abs()) <= 6,
                    "Spiral fallback ({x_map},{y_map}) must stay within radius 6 of (186,174)"
                );
                assert!(
                    x_map <= 186,
                    "Spiral fallback ({x_map},{y_map}) should be biased toward player at x=175"
                );
            }
            other => panic!("Expected spiral NativeWalkTo fallback, got {other:?}"),
        }

        // 5. Real Tây Biện Kinh (175, 175) -> Thiếu Lâm (204) routes smoothly around the cliff via (179, 173)!
        let mut snap = crate::test_support::snapshot(119_001, 0xCB25_C000, true, 50_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(16);
        snap.gold = Some(37);
        snap.sect_id = Some(2);
        snap.map_id = Some(203);
        snap.pos_x = Some(175);
        snap.pos_y = Some(175);
        snap.is_moving = false;
        crate::test_support::assert_nav_walk_towards(&snap,
            &navigate_to_npc(&crate::test_support::with_clear_terrain(&snap),204,"Thiếu Lâm",Some((200,200))),171,171);
        crate::test_support::assert_nav_walk_towards(&snap,
            &navigate_to_npc(&crate::test_support::with_clear_terrain(&snap),327,"Thiếu nữ Ô Mông Bộ",Some((167,174))),171,171);
    }

    #[test]
    fn u120_persistent_monster_spawn_save_and_direct_routing() {
        use crate::missions::kht2::common::spawn_memory::PersistentSpawnStore;

        let tmp_dir = std::env::temp_dir().join(format!(
            "atfarm_u120_spawns_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let store_path = tmp_dir.join("learned_monster_spawns.json");

        // 1. Learn a verified clean kill spot & flush atomically (.tmp -> rename)
        let mut store = PersistentSpawnStore::load_from_path(&store_path);
        store.record_verified_spawn(
            327,
            "Thiếu nữ Ô Mông Bộ",
            Some((1607, 0)),
            164,
            187,
            1_796_660_000_000,
            true,
            true,
        );
        // Cluster merge within <= 8 tiles increments confirmations instead of duplicating
        store.record_verified_spawn(
            327,
            "Thieu nu O Mong Bo",
            Some((1607, 0)),
            166,
            185,
            1_796_660_012_000,
            true,
            true,
        );
        assert!(store_path.exists(), "learned_monster_spawns.json must be written to disk");
        assert!(!store_path.with_extension("json.tmp").exists());

        // 2. Reload fresh store from disk (simulates app restart!)
        let reloaded = PersistentSpawnStore::load_from_path(&store_path);
        let best = reloaded
            .best_clean_spot(327, "thieu nu o mong bo", Some((1607, 0)))
            .expect("Reloaded store must resolve accent-tolerant monster name");
        assert_eq!((best.x, best.y), (164, 187));
        assert_eq!(best.confirmations, 2);
        assert_eq!(best.boss_risk_hits, 0);

        // 3. Direct quest lookup routes straight to Map 327 (164, 187)
        let quest_target = reloaded
            .lookup_quest_target(1607, 0)
            .expect("Quest target (1607, 0) must be directly resolvable after reload");
        assert_eq!(quest_target.1, 327);
        assert_eq!((quest_target.2, quest_target.3), (164, 187));

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn u121_boss_risk_avoidance_selects_clean_spawn_spot() {
        use crate::missions::kht2::common::combat_and_loot::{
            detect_nearby_boss, is_hostile_boss_npc, plan_combat_progress, BOSS_AVOID_RADIUS_TILES,
        };
        use crate::missions::kht2::common::spawn_memory::PersistentSpawnStore;
        use atfarm_contracts::{ActiveMission, MonsterSnapshot};

        let tmp_dir = std::env::temp_dir().join(format!(
            "atfarm_u121_boss_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let store_path = tmp_dir.join("learned_monster_spawns.json");

        // 1. Seed 2 spots for Thiếu nữ Ô Mông Bộ: Spot A (167, 174) and Spot B (163, 186)
        let mut store = PersistentSpawnStore::load_from_path(&store_path);
        store.record_verified_spawn(327, "Thiếu nữ Ô Mông Bộ", Some((1607, 0)), 167, 174, 1000, true, false);
        store.record_verified_spawn(327, "Thiếu nữ Ô Mông Bộ", Some((1607, 0)), 167, 174, 2000, true, false);
        store.record_verified_spawn(327, "Thiếu nữ Ô Mông Bộ", Some((1607, 0)), 163, 186, 3000, true, true);
        // Initially Spot A has more confirmations (2 vs 1)
        assert_eq!(
            store.best_clean_spot(327, "Thiếu nữ Ô Mông Bộ", Some((1607, 0))).map(|s| (s.x, s.y)),
            Some((167, 174))
        );

        // 2. Boss appears at Spot A -> record_boss_risk tags Spot A and best_clean_spot shifts to Spot B!
        store.record_boss_risk(327, "Thiếu nữ Ô Mông Bộ", Some((1607, 0)), 168, 175, 4000, true);
        let shifted = store
            .best_clean_spot(327, "Thiếu nữ Ô Mông Bộ", Some((1607, 0)))
            .expect("Clean fallback spot B must be selected");
        assert_eq!((shifted.x, shifted.y), (163, 186));
        assert_eq!(shifted.boss_risk_hits, 0);

        // 3. Live combat planner detects nearby hostile Boss (kind == 8) within <= 10 tiles & walks away instead of engaging!
        let mut snap = crate::test_support::snapshot(121_001, 0xCB25_C000, true, 60_000);
        snap.screen = ScreenState::InGame;
        snap.map_id = Some(327);
        snap.pos_x = Some(167);
        snap.pos_y = Some(174);
        snap.target_monster_name = Some("Thiếu nữ Ô Mông Bộ".to_string());
        snap.nearby_monsters = vec![
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 9901,
                npc_index: 5,
                kind: 0,
                name: "Thủ lĩnh Ô Mông".to_string(),
                map_id: 327,
                pos_x: 169,
                pos_y: 175,
                hp: 120_000,
                hp_max: 120_000,
            },
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 9902,
                npc_index: 6,
                kind: 0,
                name: "Thiếu nữ Ô Mông Bộ".to_string(),
                map_id: 327,
                pos_x: 168,
                pos_y: 174,
                hp: 400,
                hp_max: 400,
            },
        ];
        assert!(is_hostile_boss_npc(&snap.nearby_monsters[0], "Thiếu nữ Ô Mông Bộ", Some(400)));
        assert!(!is_hostile_boss_npc(&snap.nearby_monsters[1], "Thiếu nữ Ô Mông Bộ", Some(400)));
        assert_eq!(
            detect_nearby_boss(&crate::test_support::with_clear_terrain(&snap), "Thiếu nữ Ô Mông Bộ", BOSS_AVOID_RADIUS_TILES)
                .map(|m| m.npc_id),
            Some(9901)
        );
        let mission = ActiveMission {
            mission_id: 1607,
            step_id: Some(0),
            progress_current: 0,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let plan = plan_combat_progress(&crate::test_support::with_clear_terrain(&snap), &mission, "Sư Môn");
        let point = crate::test_support::walk_point(&snap,&plan);
        let boss = atfarm_contracts::MapCellCoord { x_map:169,y_map:175 }.mps().unwrap();
        let from = crate::test_support::with_clear_terrain(&snap).position_mps.unwrap();
        let distance = |p:atfarm_contracts::MpsCoord| (i64::from(p.x)-i64::from(boss.x)).pow(2)
            +(i64::from(p.y)-i64::from(boss.y)).pow(2);
        assert!(distance(point) > distance(from),"Bounded escape must increase distance from the boss");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn u122_spec22_regression_preserves_u01_to_u118() {
        use crate::missions::kht2::common::spawn_memory::lookup_best_clean_spawn;
        use crate::missions::kht2::common::world_navigator::{
            is_paid_xaphu_edge, WorldCatalogs,
        };

        // 1. Pre-seeded learned_monster_spawns.json provides clean walkable spots for key mobs
        let omong = lookup_best_clean_spawn(327, "Thiếu nữ Ô Mông Bộ", Some((1607, 0)))
            .expect("Pre-seeded Thiếu nữ Ô Mông Bộ spot must exist");
        assert_eq!(omong.boss_risk_hits, 0);
        assert!(omong.confirmations >= 1);

        let muoi = lookup_best_clean_spawn(407, "Muỗi độc", None)
            .expect("Pre-seeded Muỗi độc spot must exist");
        assert_eq!((muoi.x, muoi.y), (199, 206));

        // 2. Unpaid route Tây Biện Kinh (203) -> Ô Mông Bộ (327) exists with 0 paid Xa phu edges
        let catalogs = WorldCatalogs::global();
        let hops = catalogs.describe_shortest_route(203, 327, Some(16), Some(2), false);
        assert!(!hops.is_empty(), "Unpaid route 203 -> 327 must exist");
        assert_eq!(hops.last().map(|(m, _, _)| *m), Some(327));
        let (_, first_edge) = catalogs
            .find_shortest_path_with_budget(203, 327, Some(16), Some(2), false)
            .expect("First hop 203 -> 327 must exist");
        assert!(!is_paid_xaphu_edge(first_edge, Some(312)));

        // 3. Cross-school envoy edges lack native authorization. The enabled book
        // is the bounded alternative to the longer authorized walking route.
        let mut th_snap = crate::test_support::snapshot(122_001, 0xCB25_C000, true, 90_000);
        th_snap.screen = ScreenState::InGame;
        th_snap.level = Some(16);
        th_snap.gold = Some(213);
        th_snap.sect_id = Some(2);
        th_snap.map_id = Some(203);
        th_snap.pos_x = Some(176);
        th_snap.pos_y = Some(180);
        th_snap.bag_items.push(atfarm_contracts::BagItemSnapshot {
            n_idx: 7,
            place: 2,
            genre: 2,
            detail: 1,
            particular: 1,
            name: "Thần Hành bảo điển".to_string(),
            ..Default::default()
        });
        let ld1_raw = std::fs::read_to_string("../../profiles/kht2/instances/ld-1.json")
            .or_else(|_| std::fs::read_to_string("profiles/kht2/instances/ld-1.json"))
            .unwrap();
        let ld1_val: serde_json::Value = serde_json::from_str(&ld1_raw).unwrap();
        let util = atfarm_contracts::InstanceUtilityConfig::from_extensions(&ld1_val["extensions"]);
        assert!(util.use_than_hanh_bao_dien, "ld-1.json must enable use_than_hanh_bao_dien");
        let nav = crate::missions::kht2::common::world_navigator::navigate_to_npc_with_util(
            &crate::test_support::with_clear_terrain(&th_snap),
            327,
            "Thiếu nữ Ô Mông Bộ",
            Some((167, 174)),
            Some(&util),
        );
        let (cost,_) = catalogs.find_shortest_path_with_budget(203,327,Some(16),Some(2),false).unwrap();
        assert!(cost < 24);
        assert!(matches!(nav,crate::missions::kht2::common::world_navigator::NavOutcome::Plan(
            StepPlan::Execute(QuestAction::NativeUseItem { n_idx: 7 }))), "{nav:?}");
    }

    #[test]
    fn u123_deterministic_dismount_only_when_mounted() {
        use crate::action_driver::is_safe_non_hud_tap_point;
        use crate::missions::kht2::common::auto_equip::is_equip_compatible_with_util;
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{
            ActiveMission, BagItemSnapshot, InstanceUtilityConfig, MonsterSnapshot,
        };

        let util = InstanceUtilityConfig::default();
        let mission = ActiveMission {
            mission_id: 1607,
            step_id: Some(25),
            progress_current: 18,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(123_001, 0xCB25_C000, true, 10_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(16);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(327);
        snap.pos_x = Some(178);
        snap.pos_y = Some(178);
        snap.hp = Some(1900);
        snap.hp_max = Some(1900);
        snap.mp = Some(88);
        snap.mp_max = Some(88);
        snap.right_skill_id = Some(46);
        snap.target_monster_name = Some("Thiếu nữ Ô Mông Bộ".to_string());
        snap.active_missions.push(mission.clone());
        let horse = BagItemSnapshot {
            n_idx: 9,
            place: 2,
            genre: 0,
            detail: 105,
            particular: 1,
            name: "Hoàng Ký".to_string(),
            level_req: 1,
            ..Default::default()
        };
        snap.bag_items.push(horse.clone());
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 15801,
            npc_index: 21,
            kind: 0,
            name: "Thiếu nữ Ô Mông Bộ".to_string(),
            map_id: 327,
            pos_x: 179,
            pos_y: 178,
            hp: 100,
            hp_max: 100,
        });
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 15802,
            npc_index: 22,
            kind: 0,
            name: "Thiếu nữ Ô Mông Bộ".to_string(),
            map_id: 327,
            pos_x: 178,
            pos_y: 179,
            hp: 100,
            hp_max: 100,
        });

        // 1. Mounted (`is_mounted == true`) -> MUST emit `ToggleHorse` immediately, then wait 1.2s cooldown
        snap.is_mounted = true;
        let mut tracker = CombatTracker::new();
        assert_eq!(
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U123", &mut tracker),
            StepPlan::Execute(QuestAction::ToggleHorse)
        );
        snap.captured_at_ms = 10_500;
        assert!(matches!(
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U123", &mut tracker),
            StepPlan::WaitObserving { .. }
        ));

        // 2. Unmounted (`is_mounted == false`) -> even after 2 consecutive zero-damage watchdog_stuck releases,
        //    MUST NEVER emit `ToggleHorse` (no accidental self-mount!)
        snap.is_mounted = false;
        snap.captured_at_ms = 12_000;
        let mut t2 = CombatTracker::new();
        for step_ms in [
            12_000u64, 12_500, 16_000, // lock mob 1 -> attack -> watchdog_stuck #1
            16_500, 17_000, 20_500, // lock mob 2 -> attack -> watchdog_stuck #2
        ] {
            snap.captured_at_ms = step_ms;
            let plan = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U123", &mut t2);
            assert_ne!(
                plan,
                StepPlan::Execute(QuestAction::ToggleHorse),
                "NEVER emit ToggleHorse when is_mounted == false (at {step_ms}ms): {plan:?}"
            );
        }

        // 3. `horse_toggle_btn` (912, 245) is protected in HUD exclusion zones & `Hoàng Ký` skipped for Võ Đang
        assert!(!is_safe_non_hud_tap_point(912, 245));
        assert!(!is_equip_compatible_with_util(&horse, &crate::test_support::with_clear_terrain(&snap), false));
        snap.sect_id = Some(6);
        assert!(is_equip_compatible_with_util(&horse, &crate::test_support::with_clear_terrain(&snap), true));
    }

    #[test]
    fn u124_fence_obstacle_reposition_and_portal_buffer() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use crate::missions::kht2::common::world_navigator::is_near_exit_portal;
        use atfarm_contracts::{ActiveMission, InstanceUtilityConfig, MonsterSnapshot};

        let util = InstanceUtilityConfig::default();
        let mission = ActiveMission {
            mission_id: 1607,
            step_id: Some(25),
            progress_current: 18,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(124_001, 0xCB25_C000, true, 50_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(16);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(327);
        snap.pos_x = Some(167);
        snap.pos_y = Some(178);
        snap.hp = Some(1900);
        snap.hp_max = Some(1900);
        snap.mp = Some(88);
        snap.mp_max = Some(88);
        snap.is_mounted = false;
        snap.right_skill_id = Some(46);
        snap.target_monster_name = Some("Thiếu nữ Ô Mông Bộ".to_string());
        snap.active_missions.push(mission.clone());
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 15874,
            npc_index: 30,
            kind: 0,
            name: "Thiếu nữ Ô Mông Bộ".to_string(),
            map_id: 327,
            pos_x: 166,
            pos_y: 178,
            hp: 100,
            hp_max: 100,
        });
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 15875,
            npc_index: 31,
            kind: 0,
            name: "Thiếu nữ Ô Mông Bộ".to_string(),
            map_id: 327,
            pos_x: 168,
            pos_y: 178,
            hp: 100,
            hp_max: 100,
        });

        let mut tracker = CombatTracker::new();
        // Mob #1 stuck behind fence (select -> attack -> watchdog_stuck after >= 5.0s)
        let _ = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U124", &mut tracker);
        snap.captured_at_ms = 50_500;
        let _ = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U124", &mut tracker);
        snap.captured_at_ms = 55_600;
        let _ = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U124", &mut tracker);
        assert_eq!(tracker.locked_target_id(), None);
        assert!(tracker.is_blacklisted(15874,55_600));

        // Mob #2 stuck in same fence cluster (<= 5 tiles) -> MUST mark blocked_combat_spot & walk to open meadow >= 8 tiles from portal (165, 171)
        snap.captured_at_ms = 56_000;
        let _ = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U124", &mut tracker);
        snap.captured_at_ms = 56_100;
        let _ = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U124", &mut tracker);
        snap.captured_at_ms = 61_200;
        let reposition =
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U124", &mut tracker);
        assert!(tracker.has_blocked_combat_spot_near(327, 167, 178, 62_000));
        assert_eq!(tracker.locked_target_id(), None);
        match reposition {
            StepPlan::EscalateUnknown { reason_code,.. } => assert_eq!(reason_code,"NAV_TERRAIN_NO_PROGRESS"),
            other => {
                let point = crate::test_support::walk_point(&snap,&other).map_cell();
                assert!(!is_near_exit_portal(327,point.x_map,point.y_map,8));
            }
        }
    }

    #[test]
    fn u125_post_kill_auto_loot_all_indiscriminate() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
            POST_KILL_LOOT_RADIUS_TILES, POST_KILL_LOOT_WINDOW_MS,
        };
        use atfarm_contracts::{
            ActiveMission, GroundItemSnapshot, InstanceUtilityConfig, MonsterSnapshot,
        };

        let util = InstanceUtilityConfig::default();
        assert!(util.auto_loot_enabled);
        assert!(util.loot_all_indiscriminate);
        assert_eq!(POST_KILL_LOOT_RADIUS_TILES, 8);
        assert_eq!(POST_KILL_LOOT_WINDOW_MS, 3_500);

        let mut mission = ActiveMission {
            mission_id: 1607,
            step_id: Some(25),
            progress_current: 18,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(125_001, 0xCB25_C000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(16);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(327);
        snap.pos_x = Some(178);
        snap.pos_y = Some(178);
        snap.hp = Some(1900);
        snap.hp_max = Some(1900);
        snap.mp = Some(88);
        snap.mp_max = Some(88);
        snap.right_skill_id = Some(46);
        snap.target_monster_name = Some("Thiếu nữ Ô Mông Bộ".to_string());
        snap.active_missions.push(mission.clone());
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 15910,
            npc_index: 40,
            kind: 0,
            name: "Thiếu nữ Ô Mông Bộ".to_string(),
            map_id: 327,
            pos_x: 179,
            pos_y: 178,
            hp: 100,
            hp_max: 100,
        });
        snap.ground_items.push(GroundItemSnapshot {
            obj_index: 12,
            obj_id: 95001,
            kind: 2,
            name: "Bát Mộc Bài".to_string(),
            map_id: 327,
            pos_x: 179,
            pos_y: 179,
            genre: 2,
            detail: 1,
            ..Default::default()
        });
        snap.ground_items.push(GroundItemSnapshot {
            obj_index: 13,
            obj_id: 95002,
            kind: 2,
            name: "Ngũ sắc tơ".to_string(),
            map_id: 327,
            pos_x: 184, // dist = 6 (within <= 8 tiles)
            pos_y: 178,
            genre: 2,
            detail: 1,
            ..Default::default()
        });

        let mut tracker = CombatTracker::new();
        // Before kill -> locks target first
        let pre = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U125", &mut tracker);
        assert!(matches!(pre, StepPlan::Execute(QuestAction::NativeSelectNpc { npc_id: 15910, .. })));

        // Kill confirmed (18 -> 19) -> loots Bát Mộc Bài (dist 2) then walks/loots Ngũ sắc tơ (dist 6 <= 8)
        mission.progress_current = 19;
        snap.nearby_monsters[0].hp = 0; // SPEC_25 requires independently observed death.
        snap.captured_at_ms = 100_500;
        let pick1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U125", &mut tracker);
        assert!(
            matches!(pick1, StepPlan::Execute(QuestAction::NativePickupBurst { obj_id: 95001, .. })),
            "Must loot Bát Mộc Bài right after kill: got {pick1:?}"
        );
        // Remove picked item #1 -> next tick walks toward Ngũ sắc tơ at dist 6 (<= 8)
        snap.ground_items.retain(|g| g.obj_id != 95001);
        snap.captured_at_ms = 101_000;
        let pick2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U125", &mut tracker);
        crate::test_support::assert_walk_towards(&snap,&pick2,184,178);
    }

    #[test]
    fn u126_strict_quest_target_rejects_red_aggro_mob_and_heals_under_50_pct() {
        use crate::guards::GuardPipeline;
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{
            ActiveMission, BagItemSnapshot, GuardKind, InstanceUtilityConfig, MonsterSnapshot,
        };

        let util = InstanceUtilityConfig::default();
        let mission = ActiveMission {
            mission_id: 1607,
            step_id: Some(25),
            progress_current: 18,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(126_001, 0xCB25_C000, true, 120_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(16);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(327);
        snap.pos_x = Some(178);
        snap.pos_y = Some(178);
        snap.hp = Some(855); // 45% HP (< 50%)
        snap.hp_max = Some(1900);
        snap.mp = Some(88);
        snap.mp_max = Some(88);
        snap.right_skill_id = Some(46);
        snap.target_monster_name = Some("Thiếu nữ Ô Mông Bộ".to_string());
        snap.active_missions.push(mission.clone());
        snap.bag_items.push(BagItemSnapshot {
            n_idx: 42,
            place: 2,
            genre: 1,
            detail: 0,
            particular: 1,
            count: 15,
            name: "Kim Sáng Tán".to_string(),
            ..Default::default()
        });
        // ONLY red non-quest mob present (`Ô Mông Tộc Nhân`) -> MUST NOT be locked!
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 15999,
            npc_index: 70,
            kind: 0,
            name: "Ô Mông Tộc Nhân".to_string(),
            map_id: 327,
            pos_x: 179,
            pos_y: 178,
            hp: 100,
            hp_max: 100,
        });

        let mut tracker = CombatTracker::new();
        let combat_step =
            plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U126", &mut tracker);
        assert!(
            !matches!(
                combat_step,
                StepPlan::Execute(QuestAction::NativeSelectNpc { npc_id: 15999, .. })
            ),
            "Must NEVER lock wrong red aggro mob 'Ô Mông Tộc Nhân': got {combat_step:?}"
        );

        // G1EmergencyPotion MUST trigger immediately at 45% HP (< 50%) even when in_combat == false
        let mut guards = GuardPipeline::new();
        let trig = guards
            .evaluate(&crate::test_support::with_clear_terrain(&snap), &util, Some("nv-sumon"), snap.captured_at_ms)
            .expect("G1EmergencyPotion must trigger at 45% HP with Kim Sáng Tán");
        assert_eq!(trig.kind,GuardKind::G1EmergencyPotion);
        assert_eq!(trig.action,Some(QuestAction::NativeUseItem { n_idx:42 }));
    }

    #[test]
    fn u127_spec23_regression_preserves_routes_and_clean_spawns() {
        use crate::missions::kht2::common::spawn_memory::lookup_best_clean_spawn;
        use crate::missions::kht2::common::world_navigator::{is_near_exit_portal, WorldCatalogs};

        // 1. Fixed Thiếu Lâm (204) -> Linh Bảo sơn (218) trail coordinate is (174, 219), NOT blocked (172, 221)
        let catalogs = WorldCatalogs::global();
        let (_, edge) = catalogs
            .find_shortest_path_with_budget(204, 218, Some(16), Some(2), false)
            .expect("Route 204 -> 218 must exist");
        let npc = edge.npcs.first().expect("204 -> 218 portal coord");
        assert_eq!((npc.x_map, npc.y_map), (174, 219));

        // 2. Cleaned Map 327 spawn in learned_monster_spawns.json stays in open meadow >= 8 tiles from portal (165, 171)
        let spot = lookup_best_clean_spawn(327, "Thiếu nữ Ô Mông Bộ", Some((1607, 0)))
            .expect("Clean Map 327 spot must exist");
        assert!(
            spot.x >= 172 && spot.y <= 177,
            "Map 327 spot must stay east of trap portal (>= 8 tiles) and north of southern Ô Mông Tộc Nhân (175,180) / Dũng sĩ Ô Mông (179,183): {spot:?}"
        );
        assert!(
            !is_near_exit_portal(327, spot.x, spot.y, 8),
            "Map 327 spot must stay >= 8 tiles from exit portal (165, 171): {spot:?}"
        );
    }

    #[test]
    fn u128_sumon_turnin_and_immediate_reaccept_chain_loop() {
        use crate::missions::kht2::common::world_navigator::is_than_hanh_dialog;
        use crate::missions::kht2::sect_quest::sumon_daily::{
            plan_sumon_step, reset_sumon_device_state,
        };
        use atfarm_contracts::{ActiveMission, DIALOG_ID_MSGSEL_BASE};

        let dev_id = "ld-u128";
        reset_sumon_device_state(dev_id);
        let prof = mk_profile(dev_id, 1, "LDPlayer-1");

        // Exact forensic snapshot from Võ Đang (312, 229/207) with #1607 30/30 + 6-button dialog 9106
        let mut snap = crate::test_support::snapshot(128_001, 0xCB25_C000, true, 100_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(16);
        snap.sect_id = Some(2);
        snap.branch_id = Some(15);
        snap.map_id = Some(312);
        snap.pos_x = Some(229);
        snap.pos_y = Some(207);
        snap.sumon_daily_completed = Some(3);
        snap.sect_contribution = Some(15);
        snap.active_missions = vec![
            ActiveMission {
                mission_id: 756,
                step_id: Some(1),
                progress_current: 0,
                progress_target: 1,
                hyperlink_payload: None,
            },
            ActiveMission {
                mission_id: 1607,
                step_id: Some(25),
                progress_current: 30,
                progress_target: 30,
                hyperlink_payload: Some("mission:1607:step:25".into()),
            },
        ];
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 6);
        snap.dialog_text = Some("Tử Hạc chân nhân: Bần đạo có việc gì?".into());
        snap.dialog_options = vec![
            "Đệ tử muốn làm nhiệm vụ Sư môn".into(),
            "Liên quan đến khu vực tu luyện".into(),
            "Ta sắp thành thân nên phải xuất sư".into(),
            "Giới thiệu về Võ Đang".into(),
            "Võ công của Võ Đang".into(),
            "Vấn an chân nhân".into(),
        ];

        // 1. Must NEVER misclassify Tử Hạc chân nhân's 6-button dialog as Thần hành bí phổ!
        assert!(
            !is_than_hanh_dialog(&crate::test_support::with_clear_terrain(&snap)),
            "6-button Tử Hạc chân nhân dialog with 'Giới thiệu về Võ Đang' + 'Võ công của Võ Đang' must NOT trigger is_than_hanh_dialog"
        );

        // 2. Turn-in phase (`30/30`): MUST immediately select option 0 (never emit TriggerQuestHyperlink!)
        let step1 = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert_eq!(
            step1,
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 6,
                option_index: 0,
            }),
            "TurnIn 30/30 at Tử Hạc chân nhân must select option 0, got {step1:?}"
        );

        // 3. Submenu opens for turn-in confirmation -> selects option 0 ("Hoàn thành nhiệm vụ")
        snap.captured_at_ms = 100_600;
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 2);
        snap.dialog_options = vec![
            "Ta đã hoàn thành nhiệm vụ sư môn".into(),
            "Ta muốn hỏi việc khác".into(),
        ];
        let step2 = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert_eq!(
            step2,
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 2,
                option_index: 0,
            }),
            "Submenu turn-in must select 'hoàn thành nhiệm vụ sư môn', got {step2:?}"
        );

        // 4. Turn-in succeeds: #1607 disappears, sumon_daily_completed increments 3 -> 4;
        //    dialog reopens for next quest -> MUST immediately accept next Sư Môn quest!
        snap.captured_at_ms = 101_200;
        snap.active_missions.retain(|m| m.mission_id != 1607);
        snap.sumon_daily_completed = Some(4);
        snap.sect_contribution = Some(19);
        snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 6);
        snap.dialog_options = vec![
            "Đệ tử muốn làm nhiệm vụ Sư môn".into(),
            "Liên quan đến khu vực tu luyện".into(),
            "Ta sắp thành thân nên phải xuất sư".into(),
            "Giới thiệu về Võ Đang".into(),
            "Võ công của Võ Đang".into(),
            "Vấn an chân nhân".into(),
        ];
        let step3 = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
        assert_eq!(
            step3,
            StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: DIALOG_ID_MSGSEL_BASE + 6,
                option_index: 0,
            }),
            "After turn-in, continuous chain loop must immediately accept next Sư Môn quest, got {step3:?}"
        );

        reset_sumon_device_state(dev_id);
    }

    #[test]
    fn u129_post_kill_auto_loot_runs_before_next_target_and_blacklists_after_2_fails() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use crate::missions::kht2::common::loot_collector::{
            LootAttemptTracker, POST_KILL_LOOT_BLACKLIST_MS, POST_KILL_LOOT_MAX_FAILED_ATTEMPTS,
        };
        use atfarm_contracts::{
            ActiveMission, GroundItemSnapshot, InstanceUtilityConfig, MonsterSnapshot,
        };

        let util = InstanceUtilityConfig::default();

        // 1. 2-attempt 20s blacklist policy on unlootable drop via LootAttemptTracker::select_next
        let mut loot_tracker = LootAttemptTracker::with_retry_policy(
            POST_KILL_LOOT_MAX_FAILED_ATTEMPTS,
            POST_KILL_LOOT_BLACKLIST_MS,
        );
        let mut drop_snap = crate::test_support::snapshot(129_000, 0xCB25_C000, true, 100_000);
        drop_snap.screen = ScreenState::InGame;
        drop_snap.map_id = Some(327);
        drop_snap.pos_x = Some(178);
        drop_snap.pos_y = Some(176);
        drop_snap.ground_items.push(GroundItemSnapshot {
            obj_index: 5,
            obj_id: 55001,
            kind: 2,
            name: "Đồ người khác".into(),
            map_id: 327,
            pos_x: 179,
            pos_y: 176,
            genre: 2,
            detail: 1,
            ..Default::default()
        });
        assert!(!loot_tracker.is_on_cooldown(55001, 100_000));
        // Attempt 1
        assert!(matches!(
            loot_tracker.select_next(&crate::test_support::with_clear_terrain(&drop_snap), &util, 8),
            Some((QuestAction::NativePickupBurst { obj_id: 55001, .. }, _))
        ));
        // Attempt 2 (still on ground after attempt 1)
        drop_snap.captured_at_ms = 102_500;
        assert!(matches!(
            loot_tracker.select_next(&crate::test_support::with_clear_terrain(&drop_snap), &util, 8),
            Some((QuestAction::NativePickupBurst { obj_id: 55001, .. }, _))
        ));
        // After 2 failed attempts -> blacklisted for 20s!
        drop_snap.captured_at_ms = 105_000;
        assert!(
            loot_tracker.select_next(&crate::test_support::with_clear_terrain(&drop_snap), &util, 8).is_none(),
            "Unlootable item must be blacklisted after 2 failed attempts"
        );
        assert!(loot_tracker.is_on_cooldown(55001, 120_000));
        assert!(!loot_tracker.is_on_cooldown(55001, 126_000));

        // 2. Post-kill loot window opens when locked target dies (hp -> 0) and picks up before locking next mob
        let mission = ActiveMission {
            mission_id: 1607,
            step_id: Some(25),
            progress_current: 10,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(129_001, 0xCB25_C000, true, 200_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(16);
        snap.map_id = Some(327);
        snap.pos_x = Some(178);
        snap.pos_y = Some(176);
        snap.right_skill_id = Some(46);
        snap.target_monster_name = Some("Thiếu nữ Ô Mông Bộ".into());
        snap.active_missions.push(mission.clone());
        snap.nearby_monsters = vec![
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 19001,
                npc_index: 11,
                kind: 0,
                name: "Thiếu nữ Ô Mông Bộ".into(),
                map_id: 327,
                pos_x: 179,
                pos_y: 176,
                hp: 100,
                hp_max: 100,
            },
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 19002,
                npc_index: 12,
                kind: 0,
                name: "Thiếu nữ Ô Mông Bộ".into(),
                map_id: 327,
                pos_x: 181,
                pos_y: 176,
                hp: 100,
                hp_max: 100,
            },
        ];

        let mut tracker = CombatTracker::new();
        let s1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U129", &mut tracker);
        assert!(matches!(
            s1,
            StepPlan::Execute(QuestAction::NativeSelectNpc { npc_id: 19001, .. })
        ));

        // Target 19001 dies (`hp == 0`) & drops item at dist 2 while next target 19002 is alive -> MUST loot first!
        snap.captured_at_ms = 200_600;
        snap.nearby_monsters[0].hp = 0;
        snap.ground_items.push(GroundItemSnapshot {
            obj_index: 7,
            obj_id: 77001,
            kind: 2,
            name: "Bát Mộc Bài".into(),
            map_id: 327,
            pos_x: 180,
            pos_y: 176,
            genre: 2,
            detail: 1,
            ..Default::default()
        });
        let s2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U129", &mut tracker);
        assert!(
            matches!(s2, StepPlan::Execute(QuestAction::NativePickupBurst { obj_id: 77001, .. })),
            "Post-kill loot window must pick up drop before locking next monster 19002, got {s2:?}"
        );
    }

    #[test]
    fn u130_exact_npc_id_target_no_ui_lock_hijack_and_finish_until_zero_hp() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{ActiveMission, InstanceUtilityConfig, MonsterSnapshot};

        let util = InstanceUtilityConfig::default();
        let mission = ActiveMission {
            mission_id: 1607,
            step_id: Some(25),
            progress_current: 12,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(130_001, 0xCB25_C000, true, 300_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(16);
        snap.map_id = Some(327);
        snap.pos_x = Some(178);
        snap.pos_y = Some(176);
        snap.right_skill_id = Some(46);
        snap.target_monster_name = Some("Thiếu nữ Ô Mông Bộ".into());
        snap.active_missions.push(mission.clone());
        // Red non-quest aggro mob at dist 1 vs quest target 20002 (dist 2) + 2nd quest target 20003 (dist 4)
        snap.nearby_monsters = vec![
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 20001,
                npc_index: 21,
                kind: 0,
                name: "Ô Mông Tộc Nhân".into(),
                map_id: 327,
                pos_x: 179,
                pos_y: 176,
                hp: 100,
                hp_max: 100,
            },
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 20002,
                npc_index: 22,
                kind: 0,
                name: "Thiếu nữ Ô Mông Bộ".into(),
                map_id: 327,
                pos_x: 180,
                pos_y: 176,
                hp: 100,
                hp_max: 100,
            },
            MonsterSnapshot { template_key: None, raw_kind: 0,
                npc_id: 20003,
                npc_index: 23,
                kind: 0,
                name: "Thiếu nữ Ô Mông Bộ".into(),
                map_id: 327,
                pos_x: 182,
                pos_y: 176,
                hp: 100,
                hp_max: 100,
            },
        ];

        let mut tracker = CombatTracker::new();
        // Tick 1: locks exact quest target 20002 (NEVER red aggro 20001!)
        let s1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U130", &mut tracker);
        assert_eq!(
            s1,
            StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: 20002,
                npc_index: 22,
            })
        );

        // Tick 2: 20002 takes damage (45/100) while 20003 walks closer (dist 1) -> attack continues on 20002!
        snap.captured_at_ms = 300_500;
        snap.nearby_monsters[1].hp = 45;
        snap.nearby_monsters[2].pos_x = 179;
        let s2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U130", &mut tracker);
        assert!(
            matches!(s2, StepPlan::Execute(QuestAction::NativeAttackBurst { .. })),
            "Must keep attacking locked damaged target 20002, got {s2:?}"
        );
        assert_eq!(tracker.locked_target_id(), Some(20002));

        // Tick 3 at +10s (under 15s damaged-target watchdog): MUST STILL hold lock on 20002 until hp == 0!
        snap.captured_at_ms = 310_500;
        let s3 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U130", &mut tracker);
        assert!(
            matches!(s3, StepPlan::Execute(QuestAction::NativeAttackBurst { .. })),
            "Damaged target (45/100 HP) must remain strictly locked until hp==0 (15s watchdog), got {s3:?}"
        );
        assert_eq!(tracker.locked_target_id(), Some(20002));
    }

    #[test]
    fn u131_fence_obstacle_relocates_to_open_meadow() {
        use crate::missions::kht2::common::combat_and_loot::{
            plan_combat_progress_with_tracker, CombatTracker,
        };
        use atfarm_contracts::{ActiveMission, InstanceUtilityConfig, MonsterSnapshot};

        let util = InstanceUtilityConfig::default();
        let mission = ActiveMission {
            mission_id: 1607,
            step_id: Some(25),
            progress_current: 15,
            progress_target: 30,
            hyperlink_payload: None,
        };
        let mut snap = crate::test_support::snapshot(131_001, 0xCB25_C000, true, 400_000);
        snap.screen = ScreenState::InGame;
        snap.level = Some(16);
        snap.map_id = Some(327);
        snap.pos_x = Some(178);
        snap.pos_y = Some(176);
        snap.right_skill_id = Some(46);
        snap.target_monster_name = Some("Thiếu nữ Ô Mông Bộ".into());
        snap.active_missions.push(mission.clone());
        // Single target stuck behind fence (hp stays 100/100 after 5s!)
        snap.nearby_monsters.push(MonsterSnapshot { template_key: None, raw_kind: 0,
            npc_id: 21001,
            npc_index: 31,
            kind: 0,
            name: "Thiếu nữ Ô Mông Bộ".into(),
            map_id: 327,
            pos_x: 180,
            pos_y: 176,
            hp: 100,
            hp_max: 100,
        });

        let mut tracker = CombatTracker::new();
        let s1 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U131", &mut tracker);
        assert!(matches!(
            s1,
            StepPlan::Execute(QuestAction::NativeSelectNpc { npc_id: 21001, .. })
        ));
        // Attack burst starts the 5s no-damage watchdog
        snap.captured_at_ms = 400_400;
        let s_atk = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U131", &mut tracker);
        assert!(matches!(
            s_atk,
            StepPlan::Execute(QuestAction::NativeAttackBurst { .. })
        ));

        // After 5.2s with hp still 100/100 -> fence watchdog triggers, blacklists 21001 for 45s & relocates!
        snap.captured_at_ms = 405_600;
        let s2 = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap), &util, &mission, "U131", &mut tracker);
        assert!(
            matches!(s2, StepPlan::Execute(QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. })),
            "Fence watchdog at 5s must blacklist stuck target and relocate via NativeWalkTo, got {s2:?}"
        );
        assert_eq!(tracker.locked_target_id(), None);
        assert!(tracker.is_blacklisted(21001,405_600));
        assert_eq!(tracker.take_release_event().unwrap().reason,"stuck_hp_unchanged");
        if let StepPlan::Execute(ref action) = s2 {
            crate::missions::kht2::common::world_navigator::observe_walk_dispatch(
                &crate::test_support::with_clear_terrain(&snap), action);
        }
        for (at, expect_stop) in [(406_000, false), (411_500, false), (416_500, false), (421_500, true)] {
            snap.captured_at_ms = at;
            let plan = plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(&snap),
                &util, &mission, "U131", &mut tracker);
            assert_eq!(matches!(plan, StepPlan::EscalateUnknown { .. }), expect_stop, "{plan:?}");
            if let StepPlan::Execute(ref action) = plan {
                crate::missions::kht2::common::world_navigator::observe_walk_dispatch(
                    &crate::test_support::with_clear_terrain(&snap), action);
            }
            assert_eq!(tracker.locked_target_id(), None);
        }
    }

    #[test]
    fn u132_spec24_regression_preserves_u01_to_u127_and_live_task_summary() {
        use atfarm_contracts::{DeviceLiveTaskSummary, DeviceRuntimeView, DeviceState};

        let view = DeviceRuntimeView {
            device_id: "ld-1".into(),
            ld_index: 1,
            display_name: "LDPlayer-1".into(),
            enabled: true,
            state: DeviceState::Running,
            powered_on: true,
            status_text: "Đang chạy".into(),
            latest_log_line: Some("Đang đánh mục tiêu".into()),
            active_task_id: Some("nv-sumon".into()),
            live_task_summary: Some(DeviceLiveTaskSummary {
                active_task_label: "Sư Môn".into(),
                objective_summary: "Thiếu nữ Ô Mông Bộ (18/30)".into(),
                live_action_text: "Đang đánh mục tiêu".into(),
            }),
            updated_at_ms: 500_000,
        };
        let encoded = serde_json::to_string(&view).expect("serialize DeviceRuntimeView");
        let decoded: DeviceRuntimeView =
            serde_json::from_str(&encoded).expect("deserialize DeviceRuntimeView");
        assert_eq!(decoded, view);
        assert_eq!(
            decoded
                .live_task_summary
                .as_ref()
                .map(|s| s.objective_summary.as_str()),
            Some("Thiếu nữ Ô Mông Bộ (18/30)")
        );
    }
}
