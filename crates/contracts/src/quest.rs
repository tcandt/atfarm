use crate::game_state::WorldSnapshot;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

pub const PROCESS_LOST_ERR_PREFIX: &str = "PROCESS_LOST:";

// =========================================================================
// SPEC_02 / SPEC_03 Shared MissionRunnerHook Boundary (Zero Circular Deps)
// =========================================================================

#[derive(Debug, Clone)]
pub struct GameSessionContext {
    pub app_id: String,
    pub device_id: String,
    pub display_name: String,
    pub adb_serial: String,
    pub pid: u32,
    pub lib_base_va: u64,
    pub lib_sha256: String,
}

#[async_trait]
pub trait GameStateProvider: Send + Sync {
    async fn read_snapshot(&self) -> Result<WorldSnapshot, String>;

    /// SPEC_20: Ghim `npc_id` mục tiêu đang khóa vào bộ đọc `NpcPool` để không bao giờ bị cắt lát `slice_size`.
    fn set_pinned_combat_target(&self, _npc_id: Option<u32>) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissionExitReason {
    CancelledByUser,
    AllTasksCompleted,
    GameProcessLost,
    /// Mid-session disconnect kicked back to Login/SelectServer/SelectRole -> re-invoke `AuthFlowRunner` cleanly.
    ReloginRequired {
        reason: String,
    },
    /// SPEC_19: Đạt ngưỡng mất kết nối / lỗi đăng nhập (`disconnect_retry_limit`, mặc định 3 lần) ->
    /// thoát hẳn game (`am force-stop`), mở lại, tự đăng nhập lại và gắn kết lại PID mới.
    ColdRestartRequired {
        reason: String,
        failures: u8,
    },
    NeedsAttention(String),
}

#[async_trait]
pub trait MissionRunnerHook: Send + Sync {
    fn is_running(&self, _device_id: &str) -> bool { false }

    async fn run_in_game(
        &self,
        ctx: GameSessionContext,
        state_provider: Arc<dyn GameStateProvider>,
        cancel_token: CancellationToken,
    ) -> MissionExitReason;
}

// =========================================================================
// SPEC_03 Quest Engine Contracts (`TaskRuntimeStatus`, `QuestAction`,
// `GuardTrigger`, `RecoveryEvent`, `UnknownIncident`, `ForensicBundleMeta`)
// =========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PkMode {
    LuyenCong,
    Peace,
    Fight,
    Slaughter,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaskRuntimeStatus {
    NotStarted,
    Running,
    Done,
    NeedLevel { required_level: u32 },
    Paused,
    /// SPEC_21: Dừng chức năng an toàn (ưu tiên dừng thay vì tự ý hủy nhiệm vụ).
    Stopped,
    NeedsAttention,
    SkippedUnknown,
    SkippedTooHard,
}

impl TaskRuntimeStatus {
    pub fn label_vi(&self) -> String {
        match self {
            TaskRuntimeStatus::NotStarted => "Chưa làm".to_string(),
            TaskRuntimeStatus::Running => "Đang chạy".to_string(),
            TaskRuntimeStatus::Done => "Đã xong".to_string(),
            TaskRuntimeStatus::NeedLevel { required_level } => {
                format!("Thiếu cấp Lv.{required_level}")
            }
            TaskRuntimeStatus::Paused => "Tạm dừng".to_string(),
            TaskRuntimeStatus::Stopped => "Dừng chức năng".to_string(),
            TaskRuntimeStatus::NeedsAttention => "Cần chú ý".to_string(),
            TaskRuntimeStatus::SkippedUnknown => "Bỏ qua (lạ)".to_string(),
            TaskRuntimeStatus::SkippedTooHard => "Bỏ qua (khó)".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskStatusUpdate {
    pub device_id: String,
    pub task_id: String,
    pub status: TaskRuntimeStatus,
    pub detail: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum QuestAction {
    TriggerQuestHyperlink {
        mission_id: u32,
        payload: String,
    },
    SelectDialogOption {
        dialog_id: u32,
        option_index: u8,
    },
    /// SPEC_17: Đóng sạch hộp thoại hiện tại (`KUiMsgSel`/`KUiInformation2`/`KUiInformation`)
    /// khi bàn giao plugin hoặc gặp hộp thoại lạ không liên quan tới bước hiện tại.
    CloseDialog {
        dialog_id: u32,
        #[serde(default)]
        attempt: u8,
    },
    /// SPEC_19: Đóng lớp phủ Bản đồ lớn (`KUiWorldmap`) đang mở đè lên màn hình qua nút `X` góc phải trên.
    CloseMapOverlay,
    /// SPEC_19: Đóng cửa sổ Hành Trang (`KUiItem`) thừa đang mở đè lên màn hình qua nút `X` góc phải trên.
    CloseBagOverlay,
    /// SPEC_22: Tự động xuống ngựa (`horse_toggle_btn`) khi đang cưỡi thú cưỡi khiến võ công bị khóa không gây sát thương.
    ToggleHorse,
    AllocateStats {
        str_pts: u32,
        int_pts: u32,
        vit_pts: u32,
        agi_pts: u32,
        dex_pts: u32,
    },
    UseItem {
        item_id: u32,
    },
    SetPkMode {
        mode: PkMode,
    },
    Meditate {
        enable: bool,
    },
    RespawnInTown,
    NudgeMove {
        angle_deg: u16,
        duration_ms: u64,
    },
    ReturnToTown,
    RepairEquipment,
    NativeRepairItem { n_idx: i32, dw_id: u32, maximum_quote: i32 },
    SellJunk,
    UseFreeBuff,
    // SPEC_04 Zero-UI NativeGameApiBridge operations (main/Breathe thread, 0 UI tab opens)
    NativeLevelUp,
    NativeAllocateStat {
        strength: u16,
        agility: u16,
        energy: u16,
        vitality: u16,
        dexterity: u16,
    },
    NativeCreateTeam,
    NativeLeaveTeam,
    NativeInviteTeam {
        npc_id: u32,
        npc_index: i32,
        name: String,
    },
    NativeApplyJoinTeam {
        npc_id: u32,
        npc_index: i32,
        name: String,
    },
    NativeAddFriend {
        npc_id: u32,
        npc_index: i32,
        name: String,
    },
    NativeUseItem {
        n_idx: i32,
    },
    NativeSetShortcutSkill {
        skill_id: u16,
        is_right: bool,
    },
    // SPEC_06 Zero-UI / Hybrid Native operations (`opReq0C` + `opReq34`)
    NativeSortBag {
        room: u8,
    },
    NativeStoreMoney {
        is_deposit: bool,
        amount: u32,
    },
    ObserveOnly { wait_ms: u64 },
    NativeInteractNearest,
    NativeInteractNpc {
        npc_id: u32,
        npc_index: i32,
        template_key: u32,
    },
    NativeSellItem {
        n_idx: i32,
    },
    // SPEC_07 Zero-UI / Native Shop Buy, Equip, Target & Combat
    NativeEquipItem {
        n_idx: i32,
        x: i32,
        y: i32,
    },
    NativeBuyItem {
        shop_n_idx: i32,
        count: u32,
    },
    NativeSelectNpc {
        npc_id: u32,
        npc_index: i32,
    },
    NativeBasicAttack,
    NativeAttackBurst {
        repeats: u8,
        interval_ms: u16,
    },
    // SPEC_08 Zero-UI Meditate, Ground ObjPool Pickup, Native Walk & Map Navigation
    NativeMeditate,
    NativePickupObj {
        obj_id: u32,
        obj_index: i32,
    },
    NativePickupBurst {
        obj_id: u32,
        obj_index: i32,
        repeats: u8,
        interval_ms: u16,
    },
    NativeWalkTo {
        x_map: i32,
        y_map: i32,
    },
    /// Exact terrain waypoint; never round a 32-MPS cell to the displayed map grid.
    NativeWalkToMps {
        x_mps: i32,
        y_mps: i32,
    },
    /// One destination for the client's pathfinder on the bound current map.
    NativeNavigateToMps {
        map_id: u32,
        x_mps: i32,
        y_mps: i32,
    },
    NativeSellItemStack {
        n_idx: i32,
        count: u32,
    },
    /// SPEC_20: Chuyển góc dưới phải từ Menu sang Vòng kỹ năng chiến đấu (nút 4 cánh `(919, 379)` trong `960x540`).
    ToggleSkillWheel,
    /// SPEC_20: Chạm trực tiếp lên mục tiêu quái trên vùng sân chơi an toàn ngoài HUD (0 gọi `OperationRequest 0x1F`).
    TapCombatTarget {
        norm_x: u32,
        norm_y: u32,
    },
    /// SPEC_21: Bấm nút `Sắp xếp` ở cột phải cửa sổ `Hành Trang` (`(859, 341)` trên lưới chuẩn `960x540`)
    /// kết hợp `OperationRequest0C(0xBE)` sau khi bán đồ để dọn sạch khoảng trống.
    ClickSortBagButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GuardKind {
    G0Death,
    G0OverlayDismissal,
    G1EmergencyPotion,
    G2Meditate,
    G3AutoBuyPotions,
    G3PkPeace,
    G4DurabilitySupply,
    G5BagFull,
    G6BuffSkill,
    G7BankGold,
    G8BagSort,
    G9WeaponCheck,
    G10AutoEquip,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardTrigger {
    pub kind: GuardKind,
    pub reason: String,
    pub requires_context_push: bool,
    pub action: Option<QuestAction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecoveryEvent {
    DeathRecovered {
        mission_id: Option<u32>,
        step_id: Option<u32>,
        death_count_10m: u32,
    },
    DeathLoopTriggered {
        task_id: String,
        mission_id: Option<u32>,
        step_id: Option<u32>,
        death_count_10m: u32,
    },
    NetworkBackoff {
        attempt: u32,
        wait_ms: u64,
    },
    ReloginTriggered {
        attempt: u32,
        wait_ms: u64,
        reason: String,
    },
    DuplicateLoginStopped,
    MaintenanceWait {
        wait_secs: u64,
    },
    StuckEscalated {
        level: u8,
        action: String,
    },
    OscillationDetected {
        period: usize,
        repeats: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnknownIncident {
    pub incident_id: String,
    pub device_id: String,
    pub task_id: Option<String>,
    pub step_label: Option<String>,
    pub reason_code: String,
    pub detail: String,
    pub fingerprint: String,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForensicBundleMeta {
    pub incident_id: String,
    pub device_id: String,
    pub bundle_dir: String,
    pub created_at_ms: u64,
    pub total_bytes: u64,
    pub files: Vec<String>,
}

/// Per-device survival & utility configuration stored in `InstanceProfile.extensions.utilities`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PluginSkillConfig {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub skill_id: u16,
    #[serde(default)]
    pub slot: u8,
    #[serde(default = "default_skill_level")]
    pub level: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceUtilityConfig {
    #[serde(default = "default_true")]
    pub auto_repair: bool,
    #[serde(default = "default_repair_pct")]
    pub repair_durability_pct: u8,
    #[serde(default = "default_true")]
    pub wait_regen_enabled: bool,
    #[serde(default = "default_regen_pct")]
    pub wait_regen_target_pct: u8,
    #[serde(default = "default_true")]
    pub force_peace_pk: bool,
    #[serde(default = "default_true")]
    pub enforce_pk_mode: bool,
    #[serde(default = "default_pk_mode_target")]
    pub pk_mode_target: String,
    #[serde(default = "default_true")]
    pub use_free_buff: bool,
    #[serde(default)]
    pub wait_revive_before_town_enabled: bool,
    #[serde(default = "default_revive_min")]
    pub wait_revive_minutes: u8,
    #[serde(default = "default_true")]
    pub meditate_enabled: bool,
    #[serde(default = "default_meditate_target")]
    pub meditate_target_pct: u8,
    #[serde(default = "default_meditate_hp_trigger")]
    pub meditate_trigger_hp_pct: u8,
    #[serde(default = "default_meditate_trigger")]
    pub meditate_trigger_mp_pct: u8,
    #[serde(default = "default_true")]
    pub emergency_potion_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_use_hp_potion: bool,
    #[serde(default = "default_true")]
    pub auto_use_mp_potion: bool,
    #[serde(default = "default_potion_pct")]
    pub hp_potion_threshold_pct: u8,
    #[serde(default = "default_potion_pct")]
    pub mp_potion_threshold_pct: u8,
    #[serde(default)]
    pub hp_potion_priority: Vec<String>,
    #[serde(default)]
    pub mp_potion_priority: Vec<String>,
    #[serde(default = "default_hp_item_id")]
    pub hp_potion_item_id: u32,
    #[serde(default = "default_mp_item_id")]
    pub mp_potion_item_id: u32,
    #[serde(default)]
    pub auto_sell_when_full: bool,
    #[serde(default)]
    pub auto_sort_bag: bool,
    #[serde(default = "default_sell_free_slots")]
    pub sell_bag_trigger_free_slots: u16,
    #[serde(default = "default_true")]
    pub sell_white_equip: bool,
    #[serde(default)]
    pub sell_blue_equip: bool,
    #[serde(default)]
    pub sell_purple_equip: bool,
    #[serde(default = "default_sell_max_equip_lv")]
    pub sell_max_equip_level: u16,
    #[serde(default = "default_true")]
    pub sell_misc_junk: bool,
    #[serde(default = "default_sell_target_mode")]
    pub sell_target_mode: String,
    #[serde(default)]
    pub sell_target_map_id: Option<u32>,
    #[serde(default)]
    pub sell_target_npc_name: String,
    #[serde(default)]
    pub bank_deposit_enabled: bool,
    #[serde(default = "default_bank_trigger_gold")]
    pub bank_deposit_trigger_gold: u32,
    #[serde(default = "default_bank_keep_gold")]
    pub bank_deposit_keep_gold: u32,
    #[serde(default)]
    pub bank_withdraw_enabled: bool,
    #[serde(default)]
    pub bank_withdraw_below_gold: u32,
    #[serde(default = "default_bank_keep_gold")]
    pub bank_withdraw_amount: u32,
    #[serde(default = "default_storage_target_mode")]
    pub bank_storage_target_mode: String,
    #[serde(default)]
    pub bank_target_map_id: Option<u32>,
    #[serde(default)]
    pub auto_allocate_stats: bool,
    #[serde(default)]
    pub stat_str: u32,
    #[serde(default)]
    pub stat_agi: u32,
    #[serde(default)]
    pub stat_int: u32,
    #[serde(default)]
    pub stat_vit: u32,
    #[serde(default)]
    pub stat_dex: u32,
    // SPEC_07: Auto equip/buy sect weapon, sell zero-durability gear & buy potions defaults (synced with AutoKHT2)
    #[serde(default = "default_true")]
    pub auto_equip_buy_weapon: bool,
    #[serde(default = "default_true")]
    pub sell_broken_equip: bool,
    #[serde(default)]
    pub sell_and_rebuy_broken_sect_gear: bool,
    #[serde(default)]
    pub auto_buy_potions: bool,
    #[serde(default = "default_buy_qty")]
    pub buy_hp_qty: u16,
    #[serde(default = "default_buy_qty")]
    pub buy_mp_qty: u16,
    #[serde(default = "default_buy_hp_name")]
    pub buy_hp_item_name: String,
    #[serde(default = "default_buy_mp_name")]
    pub buy_mp_item_name: String,
    // SPEC_12 / SPEC_12B: Auto-buy HP/MP potions at Chủ Dược điếm (default enabled: Đại Hoàn đơn, Bạch Vân Tán, Ngọc Linh Tán x20)
    #[serde(default = "default_true")]
    pub auto_buy_hp_potion: bool,
    #[serde(default = "default_potion_min_count")]
    pub hp_potion_min_count: u32,
    #[serde(default = "default_hp_potion_buy_qty")]
    pub hp_potion_buy_qty: u32,
    #[serde(default = "default_true")]
    pub auto_buy_mp_potion: bool,
    #[serde(default = "default_potion_min_count")]
    pub mp_potion_min_count: u32,
    #[serde(default = "default_mp_potion_buy_qty")]
    pub mp_potion_buy_qty: u32,
    #[serde(default = "default_true")]
    pub buy_dai_hoan_don: bool,
    #[serde(default = "default_medicine_target_qty")]
    pub buy_dai_hoan_don_qty: u32,
    #[serde(default = "default_true")]
    pub buy_bach_van_tan: bool,
    #[serde(default = "default_medicine_target_qty")]
    pub buy_bach_van_tan_qty: u32,
    #[serde(default = "default_true")]
    pub buy_ngoc_linh_tan: bool,
    #[serde(default = "default_medicine_target_qty")]
    pub buy_ngoc_linh_tan_qty: u32,
    #[serde(default = "default_medicine_shop_mode")]
    pub medicine_shop_mode: String,
    #[serde(default)]
    pub medicine_shop_map_id: Option<u32>,
    // SPEC_08: Auto equip best gear all slots + Auto loot filters (KObjSet)
    #[serde(default = "default_true")]
    pub auto_equip_best_gear: bool,
    /// SPEC_23: Chỉ cho phép trang bị/chiến đấu trên lưng thú cưỡi (`detail == 105`) khi là Dương Gia và bật tùy chọn này.
    #[serde(default)]
    pub equip_duong_gia_horse: bool,
    #[serde(default = "default_true")]
    pub auto_loot_enabled: bool,
    #[serde(default = "default_true")]
    pub loot_quest_items: bool,
    #[serde(default = "default_true")]
    pub loot_equipment: bool,
    #[serde(default = "default_loot_min_color")]
    pub loot_equip_min_color: u8,
    #[serde(default = "default_true")]
    pub loot_currency_and_materials: bool,
    /// SPEC_15: Checkbox `Nhặt tất cả vật phẩm không phân biệt` — bỏ qua bộ lọc loại/màu/chủ sở hữu
    /// (vẫn tuân thủ kỷ luật Quest-First Priority và cooldown 12s khi server khóa nhặt).
    #[serde(default = "default_true")]
    pub loot_all_indiscriminate: bool,
    // SPEC_09: canonical AutoKHT-compatible plugin contract.
    #[serde(default = "default_plugin_range")]
    pub plugin_range: u32,
    #[serde(default = "default_true")]
    pub plugin_setup_enabled: bool,
    #[serde(default = "default_true")]
    pub loot_items: bool,
    #[serde(default = "default_true")]
    pub move_to_loot: bool,
    #[serde(default = "default_true")]
    pub chase_target: bool,
    #[serde(default)]
    pub around_point: bool,
    #[serde(default)]
    pub attack_boss: bool,
    #[serde(default = "default_true")]
    pub use_xaphu_sect_escort: bool,
    #[serde(default = "default_true")]
    pub use_return_charm: bool,
    #[serde(default = "default_true")]
    pub use_than_hanh_bao_dien: bool,
    #[serde(default = "default_true")]
    pub auto_bind_basic_skill: bool,
    #[serde(default)]
    pub plugin_skills: Vec<PluginSkillConfig>,
    // SPEC_19: Tự động thoát hẳn game, mở lại & đăng nhập lại sau N lần mất kết nối / lỗi đăng nhập
    #[serde(default = "default_true")]
    pub auto_restart_on_disconnect: bool,
    #[serde(default = "default_disconnect_retry_limit")]
    pub disconnect_retry_limit: u8,
    #[serde(default)]
    pub relogin_character_slot: u8,
    #[serde(default)]
    pub relogin_server_name: Option<String>,
    // SPEC_21: Cấu hình bán đồ khi đầy/nặng túi (`BÁN VẬT PHẨM VÀ TRANG BỊ`) & cài đặt tăng cấp/tiềm năng (`CÀI ĐẶT NHÂN VẬT`)
    #[serde(default)]
    pub bag_sell: BagSellConfig,
    #[serde(default)]
    pub character_stat: CharacterStatConfig,
    // SPEC_25 §3.2: Tổ đội nhanh cùng khu vực 3 chế độ + tự rời đội khi đổi bản đồ nhiệm vụ
    #[serde(default)]
    pub fast_party_mode: FastPartyMode,
    #[serde(default = "default_true")]
    pub auto_leave_party_on_map_change: bool,
    #[serde(default)]
    pub party: PartyConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PartyInviteMode {
    #[default]
    AllAreaPlayers,
    OwnInstancesOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyConfig {
    #[serde(default = "default_true")]
    pub auto_party_enabled: bool,
    #[serde(default)]
    pub party_mode: PartyInviteMode,
    #[serde(default = "default_true")]
    pub auto_accept_party_invite: bool,
    #[serde(default = "default_true")]
    pub auto_leave_party_on_map_change: bool,
}

impl Default for PartyConfig {
    fn default() -> Self {
        Self {
            auto_party_enabled: true,
            party_mode: PartyInviteMode::AllAreaPlayers,
            auto_accept_party_invite: true,
            auto_leave_party_on_map_change: true,
        }
    }
}

/// SPEC_25 §3.2: 3 chế độ Tổ đội nhanh cùng khu vực cô lập theo từng `device_id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FastPartyMode {
    /// Tắt tự động tổ đội.
    Off,
    /// Chỉ tự tạo đội / mời các nhân vật thuộc máy ATFarm của mình đang đứng cùng bản đồ.
    AtfarmOnly,
    /// Mặc định: tự tạo đội và mời cả bãi (`<= 18` ô), luôn ưu tiên máy ATFarm của mình trước rồi mới mời người lạ.
    #[default]
    AreaAll,
}

impl FastPartyMode {
    pub fn from_str_loose(raw: &str) -> Self {
        let low = raw.trim().to_lowercase();
        match low.as_str() {
            "off" | "tat" | "tắt" | "disabled" | "none" => Self::Off,
            "atfarm_only"
            | "self_only"
            | "atfarm"
            | "chỉ máy atfarm"
            | "chi may atfarm"
            | "chỉ các máy atfarm của mình" => Self::AtfarmOnly,
            _ => Self::AreaAll,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::AtfarmOnly => "atfarm_only",
            Self::AreaAll => "area_all",
        }
    }
}

/// SPEC_21: 9 tùy chọn ưu tiên địa điểm bán vật phẩm & trang bị (khớp giao diện `BÁN VẬT PHẨM VÀ TRANG BỊ`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SellLocationPriority {
    #[default]
    NearestLocation,
    NearestCity,
    TuyenChau,
    DuongChau,
    BienKinh,
    ThanhDo,
    TuongDuong,
    DaiLy,
    PhuongTuong,
}

impl SellLocationPriority {
    pub fn from_str_loose(raw: &str) -> Self {
        let low = raw.trim().to_lowercase();
        match low.as_str() {
            "nearest_city" | "ưu tiên thành thị" | "uu tien thanh thi" => Self::NearestCity,
            "tuyen_chau" | "tuyền châu" | "tuyen chau" => Self::TuyenChau,
            "duong_chau" | "dương châu" | "duong chau" => Self::DuongChau,
            "bien_kinh" | "biện kinh" | "bien kinh" => Self::BienKinh,
            "thanh_do" | "thành đô" | "thanh do" => Self::ThanhDo,
            "tuong_duong" | "tương dương" | "tuong duong" => Self::TuongDuong,
            "dai_ly" | "đại lý" | "dai ly" => Self::DaiLy,
            "phuong_tuong" | "phượng tường" | "phuong tuong" => Self::PhuongTuong,
            _ => Self::NearestLocation,
        }
    }

    /// Trả về Map ID thành thị cố định nếu người dùng chọn 1 trong 7 đại thành.
    pub fn fixed_city_map_id(self) -> Option<u32> {
        match self {
            Self::TuyenChau => Some(100),
            Self::DuongChau => Some(150),
            Self::BienKinh => Some(200),
            Self::ThanhDo => Some(300),
            Self::TuongDuong => Some(350),
            Self::DaiLy => Some(400),
            Self::PhuongTuong => Some(500),
            Self::NearestLocation | Self::NearestCity => None,
        }
    }
}

/// SPEC_21: 12 nhóm vật phẩm cho bộ chọn nhiều lựa chọn `Chọn loại` trong `BÁN VẬT PHẨM VÀ TRANG BỊ`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SellItemCategory {
    Equipment,
    Plant,
    SecretBook,
    Essence,
    Gemstone,
    Wedding,
    Mystery,
    Consumable,
    Talisman,
    Living,
    Gathering,
    Quest,
}

impl SellItemCategory {
    pub fn from_str_loose(raw: &str) -> Option<Self> {
        let low = raw.trim().to_lowercase();
        match low.as_str() {
            "equipment" | "trang bị" | "trang bi" => Some(Self::Equipment),
            "plant" | "thực vật" | "thuc vat" => Some(Self::Plant),
            "secret_book" | "mật tịch" | "mat tich" => Some(Self::SecretBook),
            "essence" | "quyết yếu" | "quyet yeu" => Some(Self::Essence),
            "gemstone" | "hào thạch" | "hao thach" => Some(Self::Gemstone),
            "wedding" | "hỉ sự" | "hi su" => Some(Self::Wedding),
            "mystery" | "thần bí" | "than bi" => Some(Self::Mystery),
            "consumable" | "tiêu hao" | "tieu hao" => Some(Self::Consumable),
            "talisman" | "phù chỉ" | "phu chi" => Some(Self::Talisman),
            "living" | "sinh hoạt" | "sinh hoat" => Some(Self::Living),
            "gathering" | "thu thập" | "thu thap" => Some(Self::Gathering),
            "quest" | "nhiệm vụ" | "nhiem vu" => Some(Self::Quest),
            _ => None,
        }
    }
}

/// SPEC_21: 6 phẩm chất trang bị cho bộ lọc `Giữ lại trang bị tùy chọn` (`Trắng` -> `Đỏ`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ItemQuality {
    White = 0,
    Blue = 1,
    #[default]
    Green = 2,
    Purple = 3,
    Gold = 4,
    Red = 5,
}

impl ItemQuality {
    pub fn rank(self) -> u8 {
        self as u8
    }

    pub fn from_str_loose(raw: &str) -> Self {
        let low = raw.trim().to_lowercase();
        match low.as_str() {
            "white" | "trắng" | "trang" => Self::White,
            "blue" | "xanh dương" | "xanh duong" => Self::Blue,
            "green" | "xanh lá" | "xanh la" => Self::Green,
            "purple" | "tím" | "tim" => Self::Purple,
            "gold" | "vàng" | "vang" => Self::Gold,
            "red" | "đỏ" | "do" => Self::Red,
            _ => Self::Green,
        }
    }
}

/// SPEC_21: Cấu hình bán đồ & tự sắp xếp túi cô lập từng giả lập (`BÁN VẬT PHẨM VÀ TRANG BỊ`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BagSellConfig {
    #[serde(default = "default_true")]
    pub sell_on_bag_full_or_heavy: bool,
    #[serde(default)]
    pub sell_location_priority: SellLocationPriority,
    #[serde(default)]
    pub sell_categories: Vec<SellItemCategory>,
    #[serde(default)]
    pub identify_gear_enabled: bool,
    #[serde(default = "default_identify_gear_max_level")]
    pub identify_gear_max_level: u8,
    #[serde(default)]
    pub keep_custom_gear_enabled: bool,
    #[serde(default = "default_keep_gear_min_level")]
    pub keep_gear_min_level: u8,
    #[serde(default)]
    pub keep_gear_min_quality: ItemQuality,
    #[serde(default)]
    pub periodic_sell_enabled: bool,
    #[serde(default = "default_periodic_sell_interval_min")]
    pub periodic_sell_interval_min: u32,
}

fn default_identify_gear_max_level() -> u8 {
    5
}
fn default_keep_gear_min_level() -> u8 {
    1
}
fn default_periodic_sell_interval_min() -> u32 {
    15
}

impl Default for BagSellConfig {
    fn default() -> Self {
        Self {
            sell_on_bag_full_or_heavy: true,
            sell_location_priority: SellLocationPriority::NearestLocation,
            sell_categories: Vec::new(),
            identify_gear_enabled: false,
            identify_gear_max_level: default_identify_gear_max_level(),
            keep_custom_gear_enabled: false,
            keep_gear_min_level: default_keep_gear_min_level(),
            keep_gear_min_quality: ItemQuality::Green,
            periodic_sell_enabled: false,
            periodic_sell_interval_min: default_periodic_sell_interval_min(),
        }
    }
}

/// SPEC_21: Cấu hình tăng cấp & cộng điểm tiềm năng theo từng nhân vật (`CÀI ĐẶT NHÂN VẬT`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterStatConfig {
    #[serde(default = "default_true")]
    pub auto_level_up_enabled: bool,
    #[serde(default = "default_char_max_level")]
    pub auto_level_up_max_level: u32,
    #[serde(default)]
    pub level_up_require_sect_contrib_enabled: bool,
    #[serde(default = "default_char_min_sect_contrib")]
    pub level_up_min_sect_contrib: u32,
    #[serde(default = "default_true")]
    pub auto_allocate_stats_enabled: bool,
    #[serde(default)]
    pub stat_strength_pct: u16,
    #[serde(default)]
    pub stat_agility_pct: u16,
    #[serde(default)]
    pub stat_energy_pct: u16,
    #[serde(default)]
    pub stat_vitality_pct: u16,
    #[serde(default)]
    pub stat_dexterity_pct: u16,
}

fn default_char_max_level() -> u32 {
    80
}
fn default_char_min_sect_contrib() -> u32 {
    30
}

impl Default for CharacterStatConfig {
    fn default() -> Self {
        Self {
            auto_level_up_enabled: true,
            auto_level_up_max_level: default_char_max_level(),
            level_up_require_sect_contrib_enabled: false,
            level_up_min_sect_contrib: default_char_min_sect_contrib(),
            auto_allocate_stats_enabled: true,
            stat_strength_pct: 0,
            stat_agility_pct: 0,
            stat_energy_pct: 0,
            stat_vitality_pct: 0,
            stat_dexterity_pct: 0,
        }
    }
}

impl CharacterStatConfig {
    pub fn total_pct(&self) -> u32 {
        u32::from(self.stat_strength_pct)
            + u32::from(self.stat_agility_pct)
            + u32::from(self.stat_energy_pct)
            + u32::from(self.stat_vitality_pct)
            + u32::from(self.stat_dexterity_pct)
    }

    pub fn to_allocation_plan(&self) -> crate::device::StatAllocationPlan {
        crate::device::StatAllocationPlan {
            strength: self.stat_strength_pct,
            agility: self.stat_agility_pct,
            energy: self.stat_energy_pct,
            vitality: self.stat_vitality_pct,
            dexterity: self.stat_dexterity_pct,
        }
    }
}

/// SPEC_21: Cấu hình `[NV] Nhiệm vụ phụ` cô lập từng giả lập (`extensions.side_quest` / `extensions.nv_phu`).
/// Mặc định ưu tiên `stop_task` (`Dừng chức năng`) và `cancel_on_missing_task = false`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SideQuestConfig {
    #[serde(default = "default_true")]
    pub death_limit_enabled: bool,
    #[serde(default = "default_sumon_death_limit")]
    pub death_limit_count: u8,
    #[serde(default = "default_stop_first_death_action")]
    pub death_limit_action: String,
    #[serde(default)]
    pub cancel_on_missing_task: bool,
    #[serde(default)]
    pub stop_at_level_enabled: bool,
    #[serde(default = "default_side_level_target")]
    pub stop_at_level: u32,
    #[serde(default)]
    pub stop_at_reputation_enabled: bool,
    #[serde(default = "default_side_reputation_target")]
    pub stop_at_reputation: u32,
}

fn default_stop_first_death_action() -> String {
    "stop_task".to_string()
}
fn default_side_level_target() -> u32 {
    30
}
fn default_side_reputation_target() -> u32 {
    300
}

impl Default for SideQuestConfig {
    fn default() -> Self {
        Self {
            death_limit_enabled: true,
            death_limit_count: default_sumon_death_limit(),
            death_limit_action: default_stop_first_death_action(),
            cancel_on_missing_task: false,
            stop_at_level_enabled: false,
            stop_at_level: default_side_level_target(),
            stop_at_reputation_enabled: false,
            stop_at_reputation: default_side_reputation_target(),
        }
    }
}

impl SideQuestConfig {
    pub fn normalized_death_action(&self) -> &'static str {
        let low = self.death_limit_action.trim().to_lowercase();
        if low == "cancel_quest" || low.contains("hủy") || low.contains("huy") {
            "cancel_quest"
        } else {
            "stop_task"
        }
    }

    pub fn is_stop_on_death(&self) -> bool {
        self.death_limit_enabled && self.normalized_death_action() == "stop_task"
    }

    pub fn is_cancel_on_death(&self) -> bool {
        self.death_limit_enabled && self.normalized_death_action() == "cancel_quest"
    }

    pub fn from_extensions(extensions: &serde_json::Value) -> Self {
        let mut cfg = Self::default();
        let Some(raw) = extensions
            .get("nv_phu")
            .or_else(|| extensions.get("side_quest"))
        else {
            return cfg;
        };
        if let Some(v) = raw
            .get("death_limit_enabled")
            .or_else(|| raw.get("on_death_enabled"))
            .and_then(|x| x.as_bool())
        {
            cfg.death_limit_enabled = v;
        }
        if let Some(v) = raw
            .get("death_limit_count")
            .or_else(|| raw.get("max_deaths"))
            .and_then(|x| x.as_u64())
        {
            cfg.death_limit_count = v.clamp(1, 99) as u8;
        }
        if let Some(v) = raw
            .get("death_limit_action")
            .or_else(|| raw.get("on_death_action"))
            .and_then(|x| x.as_str())
        {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                cfg.death_limit_action = if trimmed.eq_ignore_ascii_case("cancel_quest")
                    || trimmed.contains("Hủy")
                    || trimmed.contains("hủy")
                {
                    "cancel_quest".to_string()
                } else {
                    "stop_task".to_string()
                };
            }
        }
        if let Some(v) = raw
            .get("cancel_on_missing_task")
            .or_else(|| raw.get("cancel_on_task_error"))
            .and_then(|x| x.as_bool())
        {
            cfg.cancel_on_missing_task = v;
        }
        if let Some(v) = raw.get("stop_at_level_enabled").and_then(|x| x.as_bool()) {
            cfg.stop_at_level_enabled = v;
        }
        if let Some(v) = raw.get("stop_at_level").and_then(|x| x.as_u64()) {
            cfg.stop_at_level = v as u32;
        }
        if let Some(v) = raw
            .get("stop_at_reputation_enabled")
            .and_then(|x| x.as_bool())
        {
            cfg.stop_at_reputation_enabled = v;
        }
        if let Some(v) = raw.get("stop_at_reputation").and_then(|x| x.as_u64()) {
            cfg.stop_at_reputation = v as u32;
        }
        cfg
    }
}

fn default_true() -> bool {
    true
}
fn default_disconnect_retry_limit() -> u8 {
    3
}
fn default_pk_mode_target() -> String {
    "luyen_cong".to_string()
}
fn default_plugin_range() -> u32 {
    2000
}
fn default_skill_level() -> u16 {
    1
}
fn default_loot_min_color() -> u8 {
    1
}
fn default_meditate_hp_trigger() -> u8 {
    75
}
fn default_buy_qty() -> u16 {
    20
}
fn default_potion_min_count() -> u32 {
    5
}
fn default_hp_potion_buy_qty() -> u32 {
    30
}
fn default_mp_potion_buy_qty() -> u32 {
    20
}
fn default_medicine_target_qty() -> u32 {
    20
}
fn default_hp_potion_priority() -> Vec<String> {
    vec![
        "Bạch Vân tán".to_string(),
        "Ngọc Linh tán".to_string(),
        "Kim Sáng Tán".to_string(),
        "Chỉ Huyết Tán".to_string(),
    ]
}
fn default_mp_potion_priority() -> Vec<String> {
    vec![
        "Đại Hoàn đơn".to_string(),
        "Ngọc Linh tán".to_string(),
        "Tiểu Hoàn đơn".to_string(),
        "Hoàn Dương đơn".to_string(),
    ]
}
fn default_medicine_shop_mode() -> String {
    "nearest_medicine_shop".to_string()
}
fn default_buy_hp_name() -> String {
    "Kim Sáng Tán".to_string()
}
fn default_buy_mp_name() -> String {
    "Tiểu Hoàn đơn".to_string()
}
fn default_repair_pct() -> u8 {
    10
}
fn default_regen_pct() -> u8 {
    85
}
fn default_revive_min() -> u8 {
    3
}
fn default_meditate_target() -> u8 {
    85
}
fn default_meditate_trigger() -> u8 {
    30
}
fn default_potion_pct() -> u8 {
    50
}
fn default_hp_item_id() -> u32 {
    1001
}
fn default_mp_item_id() -> u32 {
    1002
}
fn default_sell_free_slots() -> u16 {
    5
}
fn default_sell_max_equip_lv() -> u16 {
    40
}
fn default_sell_target_mode() -> String {
    "nearest_any_shop".to_string()
}
fn default_bank_trigger_gold() -> u32 {
    3
}
fn default_bank_keep_gold() -> u32 {
    1
}
fn default_storage_target_mode() -> String {
    "nearest_storage".to_string()
}

impl Default for InstanceUtilityConfig {
    fn default() -> Self {
        Self {
            auto_repair: true,
            repair_durability_pct: 10,
            wait_regen_enabled: true,
            wait_regen_target_pct: 85,
            force_peace_pk: true,
            enforce_pk_mode: true,
            pk_mode_target: default_pk_mode_target(),
            use_free_buff: true,
            wait_revive_before_town_enabled: false,
            wait_revive_minutes: 3,
            meditate_enabled: true,
            meditate_target_pct: 85,
            meditate_trigger_hp_pct: 75,
            meditate_trigger_mp_pct: 30,
            emergency_potion_enabled: true,
            auto_use_hp_potion: true,
            auto_use_mp_potion: true,
            hp_potion_threshold_pct: 50,
            mp_potion_threshold_pct: 50,
            hp_potion_priority: default_hp_potion_priority(),
            mp_potion_priority: default_mp_potion_priority(),
            hp_potion_item_id: 1001,
            mp_potion_item_id: 1002,
            auto_sell_when_full: false,
            auto_sort_bag: false,
            sell_bag_trigger_free_slots: 5,
            sell_white_equip: true,
            sell_blue_equip: false,
            sell_purple_equip: false,
            sell_max_equip_level: 40,
            sell_misc_junk: true,
            sell_target_mode: default_sell_target_mode(),
            sell_target_map_id: None,
            sell_target_npc_name: String::new(),
            bank_deposit_enabled: false,
            bank_deposit_trigger_gold: 3,
            bank_deposit_keep_gold: 1,
            bank_withdraw_enabled: false,
            bank_withdraw_below_gold: 0,
            bank_withdraw_amount: 1,
            bank_storage_target_mode: default_storage_target_mode(),
            bank_target_map_id: None,
            auto_allocate_stats: false,
            stat_str: 0,
            stat_agi: 0,
            stat_int: 0,
            stat_vit: 0,
            stat_dex: 0,
            auto_equip_buy_weapon: true,
            sell_broken_equip: true,
            sell_and_rebuy_broken_sect_gear: false,
            auto_buy_potions: false,
            buy_hp_qty: 20,
            buy_mp_qty: 20,
            buy_hp_item_name: default_buy_hp_name(),
            buy_mp_item_name: default_buy_mp_name(),
            auto_buy_hp_potion: true,
            hp_potion_min_count: 5,
            hp_potion_buy_qty: 30,
            auto_buy_mp_potion: true,
            mp_potion_min_count: 5,
            mp_potion_buy_qty: 20,
            buy_dai_hoan_don: true,
            buy_dai_hoan_don_qty: 20,
            buy_bach_van_tan: true,
            buy_bach_van_tan_qty: 20,
            buy_ngoc_linh_tan: true,
            buy_ngoc_linh_tan_qty: 20,
            medicine_shop_mode: default_medicine_shop_mode(),
            medicine_shop_map_id: None,
            auto_equip_best_gear: true,
            equip_duong_gia_horse: false,
            auto_loot_enabled: true,
            loot_quest_items: true,
            loot_equipment: true,
            loot_equip_min_color: 1,
            loot_currency_and_materials: true,
            loot_all_indiscriminate: true,
            plugin_range: 2000,
            plugin_setup_enabled: true,
            loot_items: true,
            move_to_loot: true,
            chase_target: true,
            around_point: false,
            attack_boss: false,
            use_xaphu_sect_escort: true,
            use_return_charm: true,
            use_than_hanh_bao_dien: true,
            auto_bind_basic_skill: true,
            plugin_skills: Vec::new(),
            auto_restart_on_disconnect: true,
            disconnect_retry_limit: default_disconnect_retry_limit(),
            relogin_character_slot: 0,
            relogin_server_name: None,
            bag_sell: BagSellConfig::default(),
            character_stat: CharacterStatConfig::default(),
            fast_party_mode: FastPartyMode::AreaAll,
            auto_leave_party_on_map_change: true,
            party: PartyConfig::default(),
        }
    }
}

impl InstanceUtilityConfig {
    /// Returns the desired `PkMode` from `pk_mode_target` (defaults to `PkMode::LuyenCong`).
    pub fn target_pk_mode(&self) -> PkMode {
        match self.pk_mode_target.trim().to_lowercase().as_str() {
            "peace" | "hoa_binh" | "hòa bình" => PkMode::Peace,
            "fight" | "chien_dau" | "chiến đấu" => PkMode::Fight,
            "slaughter" | "do_sat" | "đồ sát" => PkMode::Slaughter,
            _ => PkMode::LuyenCong,
        }
    }

    /// Extracts `InstanceUtilityConfig` from `InstanceProfile.extensions.utilities`,
    /// seamlessly supporting both direct SPEC_03 flat struct and the nested `page1`/`page2` UI JSON.
    pub fn from_extensions(extensions: &serde_json::Value) -> Self {
        let Some(raw) = extensions.get("utilities") else {
            return Self::default();
        };
        if raw.get("page1").is_some() || raw.get("page2").is_some() {
            let mut cfg = Self::default();
            if let Some(p1) = raw.get("page1") {
                if let Some(v) = p1.get("repair_enabled").and_then(|x| x.as_bool()) {
                    cfg.auto_repair = v;
                }
                if let Some(v) = p1.get("repair_durability_pct").and_then(|x| x.as_u64()) {
                    cfg.repair_durability_pct = v.min(100) as u8;
                }
                if let Some(v) = p1.get("wait_regen_enabled").and_then(|x| x.as_bool()) {
                    cfg.wait_regen_enabled = v;
                }
                if let Some(v) = p1.get("wait_regen_pct").and_then(|x| x.as_u64()) {
                    cfg.wait_regen_target_pct = v.min(100) as u8;
                }
                if let Some(v) = p1.get("pk_peace").and_then(|x| x.as_bool()) {
                    cfg.force_peace_pk = v;
                    if p1.get("enforce_pk_mode").is_none() {
                        cfg.enforce_pk_mode = v;
                    }
                }
                if let Some(v) = p1.get("enforce_pk_mode").and_then(|x| x.as_bool()) {
                    cfg.enforce_pk_mode = v;
                    cfg.force_peace_pk = v;
                }
                if let Some(v) = p1.get("pk_mode_target").and_then(|x| x.as_str()) {
                    if !v.trim().is_empty() {
                        cfg.pk_mode_target = v.trim().to_string();
                    }
                }
                if let Some(v) = p1.get("use_free_buff").and_then(|x| x.as_bool()) {
                    cfg.use_free_buff = v;
                }
                if let Some(v) = p1.get("wait_revive_enabled").and_then(|x| x.as_bool()) {
                    cfg.wait_revive_before_town_enabled = v;
                }
                if let Some(v) = p1.get("wait_revive_min").and_then(|x| x.as_u64()) {
                    cfg.wait_revive_minutes = v.min(60) as u8;
                }
                if let Some(v) = p1.get("meditate_enabled").and_then(|x| x.as_bool()) {
                    cfg.meditate_enabled = v;
                }
                if let Some(v) = p1.get("meditate_to_pct").and_then(|x| x.as_u64()) {
                    cfg.meditate_target_pct = v.min(100) as u8;
                }
                if let Some(v) = p1.get("meditate_below_hp_pct").and_then(|x| x.as_u64()) {
                    cfg.meditate_trigger_hp_pct = v.min(100) as u8;
                }
                if let Some(v) = p1.get("meditate_below_mp_pct").and_then(|x| x.as_u64()) {
                    cfg.meditate_trigger_mp_pct = v.min(100) as u8;
                }
                if let Some(v) = p1.get("auto_loot_enabled").and_then(|x| x.as_bool()) {
                    cfg.auto_loot_enabled = v;
                }
                if let Some(v) = p1.get("loot_quest_items").and_then(|x| x.as_bool()) {
                    cfg.loot_quest_items = v;
                }
                if let Some(v) = p1.get("loot_equipment").and_then(|x| x.as_bool()) {
                    cfg.loot_equipment = v;
                }
                if let Some(v) = p1.get("loot_equip_min_color").and_then(|x| x.as_u64()) {
                    cfg.loot_equip_min_color = v.clamp(1, 3) as u8;
                }
                if let Some(v) = p1
                    .get("loot_currency_and_materials")
                    .and_then(|x| x.as_bool())
                {
                    cfg.loot_currency_and_materials = v;
                }
                if let Some(v) = p1
                    .get("loot_all_indiscriminate")
                    .and_then(|x| x.as_bool())
                {
                    cfg.loot_all_indiscriminate = v;
                }
                if let Some(v) = p1.get("auto_equip_best_gear").and_then(|x| x.as_bool()) {
                    cfg.auto_equip_best_gear = v;
                }
                if let Some(v) = p1.get("equip_duong_gia_horse").and_then(|x| x.as_bool()) {
                    cfg.equip_duong_gia_horse = v;
                }
                if let Some(v) = p1.get("auto_sort_bag").and_then(|x| x.as_bool()) {
                    cfg.auto_sort_bag = v;
                }
                if let Some(v) = p1.get("auto_sell_when_full").and_then(|x| x.as_bool()) {
                    cfg.auto_sell_when_full = v;
                }
                if let Some(v) = p1.get("auto_equip_buy_weapon").and_then(|x| x.as_bool()) {
                    cfg.auto_equip_buy_weapon = v;
                }
                if let Some(v) = p1.get("sell_broken_equip").and_then(|x| x.as_bool()) {
                    cfg.sell_broken_equip = v;
                }
                if let Some(v) = p1.get("fast_party_mode").and_then(|x| x.as_str()) {
                    cfg.fast_party_mode = FastPartyMode::from_str_loose(v);
                } else if let Some(b) = p1.get("fast_party_enabled").and_then(|x| x.as_bool()) {
                    cfg.fast_party_mode = if b {
                        FastPartyMode::AreaAll
                    } else {
                        FastPartyMode::Off
                    };
                }
                if let Some(v) = p1
                    .get("auto_leave_party_on_map_change")
                    .and_then(|x| x.as_bool())
                {
                    cfg.auto_leave_party_on_map_change = v;
                }
                if let Some(party) = p1.get("party") {
                    if let Ok(parsed) = serde_json::from_value::<PartyConfig>(party.clone()) {
                        cfg.party = parsed;
                        cfg.fast_party_mode = if !cfg.party.auto_party_enabled {
                            FastPartyMode::Off
                        } else if cfg.party.party_mode == PartyInviteMode::OwnInstancesOnly {
                            FastPartyMode::AtfarmOnly
                        } else {
                            FastPartyMode::AreaAll
                        };
                        cfg.auto_leave_party_on_map_change = cfg.party.auto_leave_party_on_map_change;
                    }
                }
                if let Some(bg) = p1.get("buy_gear") {
                    if let Some(v) = bg.get("rebuy_broken_weapon").and_then(|x| x.as_bool()) {
                        cfg.auto_equip_buy_weapon = v;
                    }
                    if let Some(v) = bg.get("sell_broken_equip").and_then(|x| x.as_bool()) {
                        cfg.sell_broken_equip = v;
                    }
                    if let Some(v) = bg
                        .get("sell_and_rebuy_broken_sect_gear")
                        .or_else(|| bg.get("rebuy_broken_sect_gear"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.sell_and_rebuy_broken_sect_gear = v;
                    }
                    if let Some(v) = bg
                        .get("auto_buy_hp_potion")
                        .or_else(|| bg.get("buy_hp_enabled"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.auto_buy_hp_potion = v;
                    }
                    if let Some(v) = bg
                        .get("auto_buy_mp_potion")
                        .or_else(|| bg.get("buy_mp_enabled"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.auto_buy_mp_potion = v;
                    }
                    if let Some(v) = bg.get("buy_dai_hoan_don").and_then(|x| x.as_bool()) {
                        cfg.buy_dai_hoan_don = v;
                    }
                    if let Some(v) = bg.get("buy_dai_hoan_don_qty").and_then(|x| x.as_u64()) {
                        cfg.buy_dai_hoan_don_qty = v.min(999) as u32;
                    }
                    if let Some(v) = bg.get("buy_bach_van_tan").and_then(|x| x.as_bool()) {
                        cfg.buy_bach_van_tan = v;
                    }
                    if let Some(v) = bg.get("buy_bach_van_tan_qty").and_then(|x| x.as_u64()) {
                        cfg.buy_bach_van_tan_qty = v.min(999) as u32;
                    }
                    if let Some(v) = bg.get("buy_ngoc_linh_tan").and_then(|x| x.as_bool()) {
                        cfg.buy_ngoc_linh_tan = v;
                    }
                    if let Some(v) = bg.get("buy_ngoc_linh_tan_qty").and_then(|x| x.as_u64()) {
                        cfg.buy_ngoc_linh_tan_qty = v.min(999) as u32;
                    }
                    cfg.auto_buy_potions = cfg.auto_buy_hp_potion
                        || cfg.auto_buy_mp_potion
                        || cfg.buy_dai_hoan_don
                        || cfg.buy_bach_van_tan
                        || cfg.buy_ngoc_linh_tan;
                    if let Some(v) = bg.get("hp_potion_min_count").and_then(|x| x.as_u64()) {
                        cfg.hp_potion_min_count = v.min(999) as u32;
                    }
                    if let Some(v) = bg.get("mp_potion_min_count").and_then(|x| x.as_u64()) {
                        cfg.mp_potion_min_count = v.min(999) as u32;
                    }
                    if let Some(v) = bg
                        .get("hp_potion_buy_qty")
                        .or_else(|| bg.get("buy_hp_qty"))
                        .and_then(|x| x.as_u64())
                    {
                        let capped = v.min(999);
                        cfg.buy_hp_qty = capped as u16;
                        cfg.hp_potion_buy_qty = capped as u32;
                    }
                    if let Some(v) = bg
                        .get("mp_potion_buy_qty")
                        .or_else(|| bg.get("buy_mp_qty"))
                        .and_then(|x| x.as_u64())
                    {
                        let capped = v.min(999);
                        cfg.buy_mp_qty = capped as u16;
                        cfg.mp_potion_buy_qty = capped as u32;
                    }
                    if let Some(v) = bg
                        .get("buy_hp_item")
                        .or_else(|| bg.get("buy_hp_name"))
                        .and_then(|x| x.as_str())
                    {
                        if !v.trim().is_empty() {
                            cfg.buy_hp_item_name = v.trim().to_string();
                        }
                    }
                    if let Some(v) = bg
                        .get("buy_mp_item")
                        .or_else(|| bg.get("buy_mp_name"))
                        .and_then(|x| x.as_str())
                    {
                        if !v.trim().is_empty() {
                            cfg.buy_mp_item_name = v.trim().to_string();
                        }
                    }
                    if let Some(v) = bg.get("medicine_shop_mode").and_then(|x| x.as_str()) {
                        if !v.trim().is_empty() {
                            cfg.medicine_shop_mode = v.trim().to_string();
                        }
                    }
                    if bg.get("medicine_shop_map_id").is_some() {
                        cfg.medicine_shop_map_id = bg
                            .get("medicine_shop_map_id")
                            .and_then(|x| x.as_u64())
                            .map(|n| n as u32);
                    }
                }
                if let Some(sb) = p1.get("sell_bag") {
                    if let Some(v) = sb
                        .get("sell_on_bag_full_or_heavy")
                        .or_else(|| sb.get("enabled"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.auto_sell_when_full = v;
                        cfg.bag_sell.sell_on_bag_full_or_heavy = v;
                    }
                    if let Some(v) = sb.get("trigger_free_slots").and_then(|x| x.as_u64()) {
                        cfg.sell_bag_trigger_free_slots = v.min(90) as u16;
                    }
                    if let Some(v) = sb.get("sell_white_equip").and_then(|x| x.as_bool()) {
                        cfg.sell_white_equip = v;
                    }
                    if let Some(v) = sb.get("sell_blue_equip").and_then(|x| x.as_bool()) {
                        cfg.sell_blue_equip = v;
                    }
                    if let Some(v) = sb.get("sell_purple_equip").and_then(|x| x.as_bool()) {
                        cfg.sell_purple_equip = v;
                    }
                    if let Some(v) = sb.get("max_equip_level").and_then(|x| x.as_u64()) {
                        cfg.sell_max_equip_level = v.min(200) as u16;
                    }
                    if let Some(v) = sb.get("sell_misc_junk").and_then(|x| x.as_bool()) {
                        cfg.sell_misc_junk = v;
                    }
                    if let Some(v) = sb.get("sell_target_mode").and_then(|x| x.as_str()) {
                        cfg.sell_target_mode = v.to_string();
                    }
                    cfg.sell_target_map_id = sb
                        .get("target_map_id")
                        .and_then(|x| x.as_u64())
                        .map(|n| n as u32);
                    if let Some(v) = sb.get("target_npc_name").and_then(|x| x.as_str()) {
                        cfg.sell_target_npc_name = v.to_string();
                    }
                    if let Some(v) = sb
                        .get("sell_location_priority")
                        .and_then(|x| x.as_str())
                    {
                        cfg.bag_sell.sell_location_priority =
                            SellLocationPriority::from_str_loose(v);
                    }
                    if let Some(arr) = sb.get("sell_categories").and_then(|x| x.as_array()) {
                        cfg.bag_sell.sell_categories = arr
                            .iter()
                            .filter_map(|x| x.as_str().and_then(SellItemCategory::from_str_loose))
                            .collect();
                    }
                    if let Some(v) = sb.get("identify_gear_enabled").and_then(|x| x.as_bool()) {
                        cfg.bag_sell.identify_gear_enabled = v;
                    }
                    if let Some(v) = sb.get("identify_gear_max_level").and_then(|x| x.as_u64()) {
                        cfg.bag_sell.identify_gear_max_level = v.clamp(1, 200) as u8;
                    }
                    if let Some(v) = sb.get("keep_custom_gear_enabled").and_then(|x| x.as_bool()) {
                        cfg.bag_sell.keep_custom_gear_enabled = v;
                    }
                    if let Some(v) = sb.get("keep_gear_min_level").and_then(|x| x.as_u64()) {
                        cfg.bag_sell.keep_gear_min_level = v.clamp(1, 200) as u8;
                    }
                    if let Some(v) = sb.get("keep_gear_min_quality").and_then(|x| x.as_str()) {
                        cfg.bag_sell.keep_gear_min_quality = ItemQuality::from_str_loose(v);
                    }
                    if let Some(v) = sb.get("periodic_sell_enabled").and_then(|x| x.as_bool()) {
                        cfg.bag_sell.periodic_sell_enabled = v;
                    }
                    if let Some(v) = sb
                        .get("periodic_sell_interval_min")
                        .and_then(|x| x.as_u64())
                    {
                        cfg.bag_sell.periodic_sell_interval_min = v.clamp(1, 1440) as u32;
                    }
                }
                if let Some(bk) = p1.get("bank_gold") {
                    if let Some(v) = bk.get("deposit_enabled").and_then(|x| x.as_bool()) {
                        cfg.bank_deposit_enabled = v;
                    }
                    if let Some(v) = bk.get("deposit_trigger_gold").and_then(|x| x.as_u64()) {
                        cfg.bank_deposit_trigger_gold = v as u32;
                    }
                    if let Some(v) = bk.get("deposit_keep_gold").and_then(|x| x.as_u64()) {
                        cfg.bank_deposit_keep_gold = v as u32;
                    }
                    if let Some(v) = bk.get("withdraw_enabled").and_then(|x| x.as_bool()) {
                        cfg.bank_withdraw_enabled = v;
                    }
                    if let Some(v) = bk.get("withdraw_below_gold").and_then(|x| x.as_u64()) {
                        cfg.bank_withdraw_below_gold = v as u32;
                    }
                    if let Some(v) = bk.get("withdraw_amount").and_then(|x| x.as_u64()) {
                        cfg.bank_withdraw_amount = v as u32;
                    }
                    if let Some(v) = bk.get("storage_target_mode").and_then(|x| x.as_str()) {
                        cfg.bank_storage_target_mode = v.to_string();
                    }
                    cfg.bank_target_map_id = bk
                        .get("target_map_id")
                        .and_then(|x| x.as_u64())
                        .map(|n| n as u32);
                }
            }
            if let Some(p2) = raw.get("page2") {
                if let Some(v) = p2.get("auto_equip_better").and_then(|x| x.as_bool()) {
                    cfg.auto_equip_best_gear = v;
                }
                if let Some(v) = p2.get("equip_duong_gia_horse").and_then(|x| x.as_bool()) {
                    cfg.equip_duong_gia_horse = v;
                }
                if let Some(v) = p2.get("hp_mp_enabled").and_then(|x| x.as_bool()) {
                    cfg.emergency_potion_enabled = v;
                }
                if let Some(hm) = p2.get("hp_mp") {
                    if let Some(v) = hm
                        .get("auto_use_hp_potion")
                        .or_else(|| hm.get("use_hp_enabled"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.auto_use_hp_potion = v;
                    }
                    if let Some(v) = hm
                        .get("auto_use_mp_potion")
                        .or_else(|| hm.get("use_mp_enabled"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.auto_use_mp_potion = v;
                    }
                    if let Some(v) = hm
                        .get("hp_potion_threshold_pct")
                        .or_else(|| hm.get("hp_below_pct"))
                        .and_then(|x| x.as_u64())
                    {
                        cfg.hp_potion_threshold_pct = v.min(100) as u8;
                    }
                    if let Some(v) = hm
                        .get("mp_potion_threshold_pct")
                        .or_else(|| hm.get("mp_below_pct"))
                        .and_then(|x| x.as_u64())
                    {
                        cfg.mp_potion_threshold_pct = v.min(100) as u8;
                    }
                    if let Some(arr) = hm.get("hp_potion_priority").and_then(|x| x.as_array()) {
                        cfg.hp_potion_priority = arr
                            .iter()
                            .filter_map(|s| s.as_str().map(|t| t.trim().to_string()))
                            .filter(|t| !t.is_empty() && t != "Chọn vật phẩm")
                            .collect();
                    } else if let Some(single) = hm.get("hp_priority").and_then(|x| x.as_str()) {
                        let t = single.trim();
                        if !t.is_empty() && t != "Chọn vật phẩm" {
                            cfg.hp_potion_priority = vec![t.to_string()];
                        }
                    }
                    if let Some(arr) = hm.get("mp_potion_priority").and_then(|x| x.as_array()) {
                        cfg.mp_potion_priority = arr
                            .iter()
                            .filter_map(|s| s.as_str().map(|t| t.trim().to_string()))
                            .filter(|t| !t.is_empty() && t != "Chọn vật phẩm")
                            .collect();
                    } else if let Some(single) = hm.get("mp_priority").and_then(|x| x.as_str()) {
                        let t = single.trim();
                        if !t.is_empty() && t != "Chọn vật phẩm" {
                            cfg.mp_potion_priority = vec![t.to_string()];
                        }
                    }
                }
                if let Some(ch) = p2.get("character") {
                    if let Some(v) = ch
                        .get("auto_level_up_enabled")
                        .or_else(|| ch.get("level_up_enabled"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.character_stat.auto_level_up_enabled = v;
                    }
                    if let Some(v) = ch
                        .get("auto_level_up_max_level")
                        .or_else(|| ch.get("target_level"))
                        .and_then(|x| x.as_u64())
                    {
                        cfg.character_stat.auto_level_up_max_level = v.clamp(1, 200) as u32;
                    }
                    if let Some(v) = ch
                        .get("level_up_require_sect_contrib_enabled")
                        .or_else(|| ch.get("require_sect_points_enabled"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.character_stat.level_up_require_sect_contrib_enabled = v;
                    }
                    if let Some(v) = ch
                        .get("level_up_min_sect_contrib")
                        .or_else(|| ch.get("require_sect_points"))
                        .and_then(|x| x.as_u64())
                    {
                        cfg.character_stat.level_up_min_sect_contrib = v as u32;
                    }
                    if let Some(v) = ch
                        .get("auto_allocate_stats_enabled")
                        .or_else(|| ch.get("add_stats_enabled"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.auto_allocate_stats = v;
                        cfg.character_stat.auto_allocate_stats_enabled = v;
                    }
                    let s_str = ch
                        .get("stat_strength_pct")
                        .or_else(|| ch.get("stat_str"))
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0)
                        .min(100);
                    let s_agi = ch
                        .get("stat_agility_pct")
                        .or_else(|| ch.get("stat_agi"))
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0)
                        .min(100);
                    let s_int = ch
                        .get("stat_energy_pct")
                        .or_else(|| ch.get("stat_int"))
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0)
                        .min(100);
                    let s_vit = ch
                        .get("stat_vitality_pct")
                        .or_else(|| ch.get("stat_vit"))
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0)
                        .min(100);
                    let s_dex = ch
                        .get("stat_dexterity_pct")
                        .or_else(|| ch.get("stat_dex"))
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0)
                        .min(100);
                    cfg.stat_str = s_str as u32;
                    cfg.stat_agi = s_agi as u32;
                    cfg.stat_int = s_int as u32;
                    cfg.stat_vit = s_vit as u32;
                    cfg.stat_dex = s_dex as u32;
                    cfg.character_stat.stat_strength_pct = s_str as u16;
                    cfg.character_stat.stat_agility_pct = s_agi as u16;
                    cfg.character_stat.stat_energy_pct = s_int as u16;
                    cfg.character_stat.stat_vitality_pct = s_vit as u16;
                    cfg.character_stat.stat_dexterity_pct = s_dex as u16;
                }
                cfg.plugin_setup_enabled = p2.get("plugin_enabled").and_then(|x| x.as_bool()).unwrap_or(true);
                if let Some(plugin) = p2.get("plugin").filter(|_| cfg.plugin_setup_enabled) {
                    if let Some(v) = plugin
                        .get("plugin_range")
                        .or_else(|| plugin.get("range_val"))
                        .and_then(|x| x.as_u64())
                    {
                        if plugin.get("range_enabled").and_then(|x| x.as_bool()) != Some(false) {
                            cfg.plugin_range = v.clamp(100, 2000) as u32;
                        }
                    }
                    if let Some(v) = plugin
                        .get("loot_equipment")
                        .or_else(|| plugin.get("loot_equip"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.loot_equipment = v;
                    }
                    if let Some(v) = plugin
                        .get("loot_items")
                        .or_else(|| plugin.get("loot_item"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.loot_items = v;
                        cfg.loot_currency_and_materials = v;
                    }
                    if let Some(v) = plugin
                        .get("move_to_loot")
                        .or_else(|| plugin.get("move_loot"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.move_to_loot = v;
                    }
                    if let Some(v) = plugin
                        .get("chase_target")
                        .or_else(|| plugin.get("chase"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.chase_target = v;
                    }
                    if let Some(v) = plugin.get("around_point").and_then(|x| x.as_bool()) {
                        cfg.around_point = v;
                    }
                    if let Some(v) = plugin.get("attack_boss").and_then(|x| x.as_bool()) {
                        cfg.attack_boss = v;
                    }
                    if let Some(v) = plugin
                        .get("use_xaphu_sect_escort")
                        .or_else(|| plugin.get("use_coach_escort"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.use_xaphu_sect_escort = v;
                    }
                    if let Some(v) = plugin.get("use_return_charm").and_then(|x| x.as_bool()) {
                        cfg.use_return_charm = v;
                    }
                    if let Some(v) = plugin
                        .get("use_than_hanh_bao_dien")
                        .or_else(|| plugin.get("use_than_hanh"))
                        .and_then(|x| x.as_bool())
                    {
                        cfg.use_than_hanh_bao_dien = v;
                    }
                    if let Some(v) = plugin
                        .get("auto_bind_basic_skill")
                        .and_then(|x| x.as_bool())
                    {
                        cfg.auto_bind_basic_skill = v;
                    }
                    if let Some(skills) = plugin.get("skills").and_then(|x| x.as_array())
                        .filter(|_| plugin.get("skill_setting_enabled").and_then(|x| x.as_bool()) != Some(false)) {
                        cfg.plugin_skills = skills
                            .iter()
                            .filter_map(|skill| {
                                serde_json::from_value::<PluginSkillConfig>(skill.clone()).ok()
                            })
                            .collect();
                    }
                }
            }
            // SPEC_19: Đọc cấu hình phục hồi mất kết nối / tự thoát mở lại game từ `page1` / `page2` / gốc `utilities`
            for src in [raw.get("page1"), raw.get("page2"), Some(raw)]
                .into_iter()
                .flatten()
            {
                if let Some(v) = src
                    .get("auto_restart_on_disconnect")
                    .and_then(|x| x.as_bool())
                {
                    cfg.auto_restart_on_disconnect = v;
                }
                if let Some(v) = src.get("disconnect_retry_limit").and_then(|x| x.as_u64()) {
                    cfg.disconnect_retry_limit = v.clamp(1, 20) as u8;
                }
                if let Some(v) = src.get("relogin_character_slot").and_then(|x| x.as_u64()) {
                    cfg.relogin_character_slot = v.min(5) as u8;
                }
                if let Some(v) = src.get("relogin_server_name").and_then(|x| x.as_str()) {
                    let trimmed = v.trim();
                    cfg.relogin_server_name = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    };
                }
            }
            return cfg;
        }
        let mut cfg: Self = serde_json::from_value(raw.clone()).unwrap_or_default();
        if raw.get("party").is_some() {
            cfg.fast_party_mode = if !cfg.party.auto_party_enabled { FastPartyMode::Off }
                else if cfg.party.party_mode == PartyInviteMode::OwnInstancesOnly { FastPartyMode::AtfarmOnly }
                else { FastPartyMode::AreaAll };
            cfg.auto_leave_party_on_map_change = cfg.party.auto_leave_party_on_map_change;
        }
        cfg.disconnect_retry_limit = cfg.disconnect_retry_limit.clamp(1, 20);
        if raw.get("enforce_pk_mode").is_none() && raw.get("force_peace_pk").is_some() {
            cfg.enforce_pk_mode = cfg.force_peace_pk;
        }
        cfg
    }
}

/// SPEC_13: Per-device isolated `[NV] Sư Môn` configuration stored in `InstanceProfile.extensions.nv_sumon`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SumonQuestConfig {
    #[serde(default = "default_true")]
    pub death_limit_enabled: bool,
    #[serde(default = "default_sumon_death_limit")]
    pub death_limit_count: u8,
    #[serde(default = "default_sumon_death_action")]
    pub death_limit_action: String,
    #[serde(default)]
    pub cancel_on_missing_task: bool,
    #[serde(default)]
    pub use_sect_banner: bool,
    #[serde(default)]
    pub use_sect_scroll: bool,
    #[serde(default)]
    pub stop_at_contribution_enabled: bool,
    #[serde(default = "default_sumon_contribution_target")]
    pub stop_at_contribution: u32,
    #[serde(default)]
    pub stop_at_level_enabled: bool,
    #[serde(default = "default_sumon_level_target")]
    pub stop_at_level: u32,
    #[serde(default)]
    pub wolf_rotate_coords_enabled: bool,
    #[serde(default = "default_wolf_rotate_sec")]
    pub wolf_rotate_interval_sec: u32,
    #[serde(default)]
    pub cancel_on_monster_enabled: bool,
    #[serde(default = "default_sumon_monster_blacklist")]
    pub cancel_monster_blacklist: Vec<String>,
    #[serde(default = "default_sumon_daily_limit")]
    pub daily_limit: u32,
    #[serde(default = "default_sumon_min_level")]
    pub min_level: u32,
}

fn default_sumon_death_limit() -> u8 {
    3
}
fn default_sumon_death_action() -> String {
    "stop_task".to_string()
}
fn default_sumon_contribution_target() -> u32 {
    30
}
fn default_sumon_level_target() -> u32 {
    15
}
fn default_wolf_rotate_sec() -> u32 {
    45
}
fn default_sumon_daily_limit() -> u32 {
    10
}
fn default_sumon_min_level() -> u32 {
    10
}
fn default_sumon_monster_blacklist() -> Vec<String> {
    vec![
        "Cô Lâu đao thủ".to_string(),
        "Cô Lâu thương thủ".to_string(),
    ]
}

impl Default for SumonQuestConfig {
    fn default() -> Self {
        Self {
            death_limit_enabled: true,
            death_limit_count: default_sumon_death_limit(),
            death_limit_action: default_sumon_death_action(),
            cancel_on_missing_task: false,
            use_sect_banner: false,
            use_sect_scroll: false,
            stop_at_contribution_enabled: false,
            stop_at_contribution: default_sumon_contribution_target(),
            stop_at_level_enabled: false,
            stop_at_level: default_sumon_level_target(),
            wolf_rotate_coords_enabled: false,
            wolf_rotate_interval_sec: default_wolf_rotate_sec(),
            cancel_on_monster_enabled: false,
            cancel_monster_blacklist: default_sumon_monster_blacklist(),
            daily_limit: default_sumon_daily_limit(),
            min_level: default_sumon_min_level(),
        }
    }
}

impl SumonQuestConfig {
    /// Normalizes death action string to canonical `"cancel_quest"` or `"stop_task"`.
    pub fn normalized_death_action(&self) -> &'static str {
        let low = self.death_limit_action.trim().to_lowercase();
        if low == "stop_task" || low.contains("dừng") || low.contains("dung") {
            "stop_task"
        } else {
            "cancel_quest"
        }
    }

    pub fn is_cancel_on_death(&self) -> bool {
        self.death_limit_enabled && self.normalized_death_action() == "cancel_quest"
    }

    pub fn is_stop_on_death(&self) -> bool {
        self.death_limit_enabled && self.normalized_death_action() == "stop_task"
    }

    /// Extracts `SumonQuestConfig` from `InstanceProfile.extensions.nv_sumon`,
    /// supporting both SPEC_13 canonical keys and legacy `NvSuMonConfig` keys seamlessly.
    pub fn from_extensions(extensions: &serde_json::Value) -> Self {
        let mut cfg = Self::default();
        let Some(raw) = extensions.get("nv_sumon") else {
            return cfg;
        };
        if let Some(v) = raw
            .get("death_limit_enabled")
            .or_else(|| raw.get("on_death_enabled"))
            .and_then(|x| x.as_bool())
        {
            cfg.death_limit_enabled = v;
        }
        if let Some(v) = raw
            .get("death_limit_count")
            .or_else(|| raw.get("max_deaths"))
            .and_then(|x| x.as_u64())
        {
            cfg.death_limit_count = v.clamp(1, 99) as u8;
        }
        if let Some(v) = raw
            .get("death_limit_action")
            .or_else(|| raw.get("on_death_action"))
            .and_then(|x| x.as_str())
        {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                cfg.death_limit_action =
                    if trimmed.eq_ignore_ascii_case("stop_task") || trimmed.contains("Dừng") {
                        "stop_task".to_string()
                    } else {
                        "cancel_quest".to_string()
                    };
            }
        }
        if let Some(v) = raw
            .get("cancel_on_missing_task")
            .or_else(|| raw.get("cancel_on_task_error"))
            .and_then(|x| x.as_bool())
        {
            cfg.cancel_on_missing_task = v;
        }
        if let Some(v) = raw
            .get("use_sect_banner")
            .or_else(|| raw.get("use_sect_flag"))
            .and_then(|x| x.as_bool())
        {
            cfg.use_sect_banner = v;
        }
        if let Some(v) = raw
            .get("use_sect_scroll")
            .or_else(|| raw.get("use_sect_letter"))
            .and_then(|x| x.as_bool())
        {
            cfg.use_sect_scroll = v;
        }
        if let Some(v) = raw
            .get("stop_at_contribution_enabled")
            .or_else(|| raw.get("stop_on_contribution_enabled"))
            .and_then(|x| x.as_bool())
        {
            cfg.stop_at_contribution_enabled = v;
        }
        if let Some(v) = raw
            .get("stop_at_contribution")
            .or_else(|| raw.get("target_contribution"))
            .and_then(|x| x.as_u64())
        {
            cfg.stop_at_contribution = v as u32;
        }
        if let Some(v) = raw
            .get("stop_at_level_enabled")
            .or_else(|| raw.get("stop_on_level_enabled"))
            .and_then(|x| x.as_bool())
        {
            cfg.stop_at_level_enabled = v;
        }
        if let Some(v) = raw
            .get("stop_at_level")
            .or_else(|| raw.get("target_level"))
            .and_then(|x| x.as_u64())
        {
            cfg.stop_at_level = v as u32;
        }
        if let Some(v) = raw
            .get("wolf_rotate_coords_enabled")
            .or_else(|| raw.get("change_wolf_coord_enabled"))
            .and_then(|x| x.as_bool())
        {
            cfg.wolf_rotate_coords_enabled = v;
        }
        if let Some(v) = raw
            .get("wolf_rotate_interval_sec")
            .or_else(|| raw.get("change_wolf_coord_sec"))
            .and_then(|x| x.as_u64())
        {
            cfg.wolf_rotate_interval_sec = v.max(5) as u32;
        }
        if let Some(v) = raw
            .get("cancel_on_monster_enabled")
            .and_then(|x| x.as_bool())
        {
            cfg.cancel_on_monster_enabled = v;
        }
        if let Some(arr) = raw
            .get("cancel_monster_blacklist")
            .or_else(|| raw.get("blacklist_monsters"))
            .and_then(|x| x.as_array())
        {
            cfg.cancel_monster_blacklist = arr
                .iter()
                .filter_map(|s| s.as_str().map(|t| t.trim().to_string()))
                .filter(|t| !t.is_empty())
                .collect();
        }
        if let Some(v) = raw.get("daily_limit").and_then(|x| x.as_u64()) {
            cfg.daily_limit = v as u32;
        }
        if let Some(v) = raw.get("min_level").and_then(|x| x.as_u64()) {
            cfg.min_level = v as u32;
        }
        cfg
    }
}
