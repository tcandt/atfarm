// Typed IPC client with runtime Tauri detection & mock fallback for browser preview
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  DeviceLogEntry,
  DeviceRuntimeView,
  InstanceProfile,
} from "../contracts";

export interface AppSummary {
  id: string;
  name: string;
  package: string;
  description: string;
  icon?: string;
  enabled: boolean;
}

export interface AppRegistry {
  version: string;
  defaultAppId: string;
  apps: AppSummary[];
}

export interface ScenarioManifest {
  id: string;
  title: string;
  script: string;
  dataFile: string;
  enabled: boolean;
  priority: number;
  hasConfig?: boolean;
}

export interface AppRuntimeConfig {
  engine: string;
  nativeLibrary?: string;
  baseAddress?: string;
  binarySize?: number;
  resolution?: { width?: number; height?: number };
  defaultAdbPort?: number;
  defaultAdbSerial?: string;
}

export interface AppProfile {
  id: string;
  name: string;
  version?: string;
  package: string;
  mainActivity?: string;
  arch: string;
  runtime: AppRuntimeConfig;
  scenarios: ScenarioManifest[];
}

export interface AccountDetails {
  accountType: string;
  username: string;
  password?: string;
  serverGroup: string;
  serverName: string;
  characterName: string;
  characterSlot: number;
}

export interface AccountsConfig {
  defaultAccount: AccountDetails;
  devices: Record<string, AccountDetails>;
}

export interface FactionManifest {
  id: string;
  faction: string;
  route: string;
  npc: string;
  map: string;
  requiredLevel: number;
}

export interface EmulatorDevice {
  serial: string;
  label: string;
  status: "online" | "offline" | "booting" | "unauthorized";
  model?: string;
  product?: string;
  foregroundPackage?: string;
  isGameRunning: boolean;
  armed: boolean;
  ldIndex?: number;
  width?: number;
  height?: number;
  dpi?: number;
  topHwnd?: number;
}

export interface LdPlayerSettings {
  customPath?: string;
  fixedWidth: number;
  fixedHeight: number;
  fixedDpi: number;
  autoRoot: boolean;
  autoSortWnd: boolean;
}

export interface LdPlayerStatusResponse {
  settings: LdPlayerSettings;
  detectedPath: string | null;
  isAvailable: boolean;
}

export interface RunnerLogEvent {
  serial: string;
  timestamp: string;
  message: string;
  level: "info" | "warn" | "error" | "success";
  scenarioId?: string;
  runStatus?: "running" | "paused" | "completed" | "stopped" | "failed";
}

export interface TaskCustomOptions {
  autoJoinFaction: boolean;
  targetFaction: string;
  targetRoute: string;
  equipStarterGear: boolean;
  claimLevel10Gift: boolean;
  skipFinalLetter: boolean;
}

export interface SectDefinition {
  sect: string;
  branches: string[];
}

export interface TenSectSupportConfig {
  claim_after_join_sect: boolean;
  claim_lv1: boolean;
  claim_lv10: boolean;
  claim_lv70: boolean;
  boost_lv73_cuu_thien: boolean;
  faction_side: string;
}

export interface NvChinhTuyenConfig {
  auto_join_sect: boolean;
  sect: string;
  branch: string;
  equip_newbie_gear: boolean;
  claim_lv10_gift_7sect: boolean;
  ten_sect_support: TenSectSupportConfig;
}

export const DEFAULT_NV_CHINHTUYEN_CONFIG: NvChinhTuyenConfig = {
  auto_join_sect: false,
  sect: "Võ Đang",
  branch: "Tục Gia",
  equip_newbie_gear: false,
  claim_lv10_gift_7sect: false,
  ten_sect_support: {
    claim_after_join_sect: true,
    claim_lv1: true,
    claim_lv10: false,
    claim_lv70: false,
    boost_lv73_cuu_thien: false,
    faction_side: "Ngẫu nhiên",
  },
};

export const DEFAULT_SECT_REGISTRY: SectDefinition[] = [
  { sect: "Thiếu Lâm", branches: ["Tục Gia", "Thiền Tông", "Võ Tông"] },
  { sect: "Võ Đang", branches: ["Đạo Gia", "Tục Gia"] },
  { sect: "Nga My", branches: ["Phật Gia", "Tục Gia"] },
  { sect: "Cái Bang", branches: ["Tĩnh Y", "Ô Y"] },
  { sect: "Đường Môn", branches: ["Châm", "Nhậm Hiệp"] },
  { sect: "Dương Môn", branches: ["Thương Kỵ", "Cung Kỵ"] },
  { sect: "Ngũ Độc", branches: ["Hiệp Độc", "Tà Độc"] },
  { sect: "Côn Lôn", branches: ["Thiên Sư", "Kiếm Tôn"] },
  { sect: "Minh Giáo", branches: ["Thánh Chiến", "Trận Binh", "Huyết Nhân"] },
  { sect: "Thúy Yên", branches: ["Vũ Tiên", "Linh Nữ"] },
];

export interface CoordEntry {
  map: string;
  x: number;
  y: number;
}

export interface NvSuMonConfig {
  on_death_enabled: boolean;
  max_deaths: number;
  on_death_action: string;
  cancel_on_task_error: boolean;
  use_sect_flag: boolean;
  use_sect_letter: boolean;
  stop_on_contribution_enabled: boolean;
  target_contribution: number;
  stop_on_level_enabled: boolean;
  target_level: number;
  wolf_coords: CoordEntry[];
  change_wolf_coord_enabled: boolean;
  change_wolf_coord_sec: number;
  cancel_on_monster_enabled: boolean;
  blacklist_monsters: string[];
}

export const DEFAULT_SUMON_MONSTERS: string[] = [
  "Cô Lâu thương thủ",
  "Cô Lâu đao thủ",
  "Oan Hồn",
  "Kiếm hồn",
  "Nữ Hiệp Khách",
  "Nữ Kiếm hào",
  "Nữ kiếm khách",
  "ác Quỷ",
  "Đao Tuyệt",
  "Quan sứ",
  "Khôi Lỗi Độc Nhân",
  "Phản Quân Tuần La",
  "Hắc Tinh",
  "Mã Hầu",
  "Bạch Đầu Điêu",
  "Tử Dạ Hổ",
  "Thiên Âm Võ Sĩ",
  "Xi Hóa sứ giả",
  "Xi Hóa giáo đồ",
  "miêu lĩnh phu nhân",
  "miêu lĩnh thổ ty",
  "thương thần",
  "Sát Thủ Ngoại Tộc",
  "Võ Sĩ Dị Tộc",
];

export const DEFAULT_NV_SUMON_CONFIG: NvSuMonConfig = {
  on_death_enabled: false,
  max_deaths: 3,
  on_death_action: "Dừng chức năng",
  cancel_on_task_error: false,
  use_sect_flag: false,
  use_sect_letter: false,
  stop_on_contribution_enabled: false,
  target_contribution: 30,
  stop_on_level_enabled: false,
  target_level: 15,
  wolf_coords: [],
  change_wolf_coord_enabled: false,
  change_wolf_coord_sec: 45,
  cancel_on_monster_enabled: false,
  blacklist_monsters: ["Cô Lâu đao thủ", "Cô Lâu thương thủ"],
};

export interface NvBatNhaLonConfig {
  location_mode: "map" | "coords";
  selected_map: string;
  custom_coords: CoordEntry[];
  gather_while_waiting_enabled: boolean;
  gather_coords: CoordEntry[];
  move_around_tree: boolean;
  move_around_mode: string;
  enable_auto_attack: boolean;
  change_coord_on_return_city: boolean;
  avoid_pk_players: boolean;
  return_city_when_done: boolean;
  plant_delay_enabled: boolean;
  plant_delay_sec: number;
  random_pos_if_blocked: boolean;
  buy_lo_thuy_when_empty: boolean;
  buy_lo_thuy_qty: number;
}

export const DEFAULT_NV_BATNHA_LON_CONFIG: NvBatNhaLonConfig = {
  location_mode: "map",
  selected_map: "Ngẫu nhiên",
  custom_coords: [],
  gather_while_waiting_enabled: false,
  gather_coords: [],
  move_around_tree: false,
  move_around_mode: "Ngẫu nhiên",
  enable_auto_attack: false,
  change_coord_on_return_city: false,
  avoid_pk_players: false,
  return_city_when_done: false,
  plant_delay_enabled: false,
  plant_delay_sec: 10,
  random_pos_if_blocked: true,
  buy_lo_thuy_when_empty: true,
  buy_lo_thuy_qty: 9,
};

export interface NvBnctConfig {
  selected_city: string;
  wait_for_bnct_reward: boolean;
}

export const DEFAULT_NV_BNCT_CONFIG: NvBnctConfig = {
  selected_city: "Thành hiện tại",
  wait_for_bnct_reward: false,
};

export interface SideQuestItem {
  id: string;
  name: string;
  enabled: boolean;
}

export interface NvPhuConfig {
  quests: SideQuestItem[];
  unlock_storage_quest: boolean;
  stop_at_level_enabled: boolean;
  stop_at_level: number;
  stop_at_reputation_enabled: boolean;
  stop_at_reputation: number;
}

export const DEFAULT_NV_PHU_QUESTS: SideQuestItem[] = [
  { id: "cuu_tro_dan_chung", name: "Cứu trợ dân chúng", enabled: false },
  { id: "chieu_thu", name: "Chiếu Thư", enabled: false },
  { id: "trung_tri_tho_xam", name: "Trừng trị Thỏ xám", enabled: false },
  { id: "trung_tri_con_do", name: "Trừng trị Côn đồ", enabled: false },
  { id: "vuong_nghiep_vi", name: "Vương Nghiệp Vĩ", enabled: false },
  { id: "khau_chuan", name: "Khấu Chuẩn", enabled: false },
  { id: "cong_ton_thu", name: "Công Tôn Thư", enabled: false },
  { id: "dua_be_dang_thuong", name: "Đứa bé đáng thương", enabled: false },
  { id: "pham_trong_yem", name: "Phạm Trọng Yêm", enabled: false },
  { id: "lay_nuoc_pha_tra", name: "Lấy nước pha trà", enabled: false },
  { id: "trinh_quan_chi", name: "Trịnh Quán Chi", enabled: false },
  { id: "giup_do_thon_dan", name: "Giúp đỡ Thôn dân", enabled: false },
  { id: "bach_hieu_sinh", name: "Bách Hiểu Sinh", enabled: false },
  { id: "thuoc_tinh_vu_khi", name: "Thuộc tính vũ khí", enabled: false },
  { id: "ha_hau_cam", name: "Hạ Hầu Cầm", enabled: false },
  { id: "phong_do_quy_thanh", name: "Phong Đô Quỷ Thành", enabled: false },
  { id: "thien_mon_tran", name: "Thiên Môn Trận", enabled: false },
  { id: "qua_phu_vien_tinh", name: "Quả Phụ Viễn Tinh", enabled: false },
  { id: "truong_anh", name: "Trương ảnh", enabled: false },
  { id: "duoi_ho_tri_benh", name: "Đuôi Hổ Trị Bệnh", enabled: false },
];

export const DEFAULT_NV_PHU_CONFIG: NvPhuConfig = {
  quests: DEFAULT_NV_PHU_QUESTS,
  unlock_storage_quest: false,
  stop_at_level_enabled: false,
  stop_at_level: 30,
  stop_at_reputation_enabled: false,
  stop_at_reputation: 300,
};

export interface CustomBuyItem {
  name: string;
  qty: number;
  npc: string;
}

export interface PluginSkillItem {
  name: string;
  slot: number;
  level: number;
}

export interface NguCacItem {
  name: string;
  qty: number;
  min_in_bag: number;
}

export interface UtilitiesConfig {
  page1: {
    repair_enabled: boolean;
    repair_durability_pct: number;
    wait_regen_enabled: boolean;
    wait_regen_pct: number;
    pk_peace: boolean;
    use_free_buff: boolean;
    auto_normal_attack: boolean;
    wait_revive_enabled: boolean;
    wait_revive_min: number;
    meditate_enabled: boolean;
    meditate_to_pct: number;
    meditate_below_mp_pct: number;
    buy_gear: {
      buy_hp_enabled: boolean;
      buy_hp_qty: number;
      buy_hp_item: string;
      buy_mp_enabled: boolean;
      buy_mp_qty: number;
      buy_mp_item: string;
      buy_extra_enabled: boolean;
      buy_extra_qty: number;
      buy_extra_item: string;
      buy_custom_enabled: boolean;
      custom_items: CustomBuyItem[];
      rebuy_broken_weapon: boolean;
      rebuy_broken_sect_gear: boolean;
    };
    send_gold: {
      enabled: boolean;
      trigger_gold: number;
      receiver_serial: string;
      keep_min_gold: number;
      pause_during_trade: boolean;
    };
    bank_gold: {
      deposit_enabled: boolean;
      deposit_trigger_gold: number;
      deposit_keep_gold: number;
      withdraw_enabled: boolean;
      withdraw_below_gold: number;
      withdraw_amount: number;
      pause_during_trade: boolean;
    };
    skills: {
      tame_kylan: boolean;
      summon_oanhon: boolean;
      tame_tiger: boolean;
      tame_tiger_map: string;
    };
  };
  page2: {
    hp_mp_enabled: boolean;
    hp_mp: {
      use_hp_enabled: boolean;
      hp_below_pct: number;
      hp_priority: string;
      use_mp_enabled: boolean;
      mp_below_pct: number;
      mp_priority: string;
    };
    auto_merge_999: boolean;
    plugin_enabled: boolean;
    plugin: {
      range_enabled: boolean;
      range_val: number;
      loot_equip: boolean;
      loot_item: boolean;
      move_loot: boolean;
      chase: boolean;
      around_point: boolean;
      attack_boss: boolean;
      fireworks_enabled: boolean;
      fireworks_type: string;
      use_coach_escort: boolean;
      use_return_charm: boolean;
      use_than_hanh: boolean;
      skill_setting_enabled: boolean;
      skills: PluginSkillItem[];
    };
    ngucac_enabled: boolean;
    ngucac_items: NguCacItem[];
    auto_equip_better: boolean;
    equip_duong_gia_horse: boolean;
    character: {
      level_up_enabled: boolean;
      target_level: number;
      require_sect_points_enabled: boolean;
      require_sect_points: number;
      stat_str: number;
      stat_agi: number;
      stat_int: number;
      stat_vit: number;
      stat_dex: number;
      add_stats_enabled: boolean;
    };
    gift_7sect_levels: string[];
    gift_10sect_levels: string[];
    manual_pathfinding: boolean;
  };
  page3: {
    ghost_mode: boolean;
    super_optimize: boolean;
    refresh_image_enabled: boolean;
    refresh_image_sec: number;
    custom_fps_enabled: boolean;
    custom_fps: number;
  };
}

export const DEFAULT_UTILITIES_CONFIG: UtilitiesConfig = {
  page1: {
    repair_enabled: true,
    repair_durability_pct: 10,
    wait_regen_enabled: true,
    wait_regen_pct: 85,
    pk_peace: true,
    use_free_buff: true,
    auto_normal_attack: true,
    wait_revive_enabled: false,
    wait_revive_min: 3,
    meditate_enabled: false,
    meditate_to_pct: 85,
    meditate_below_mp_pct: 10,
    buy_gear: {
      buy_hp_enabled: false,
      buy_hp_qty: 20,
      buy_hp_item: "Kim Sáng Tán",
      buy_mp_enabled: false,
      buy_mp_qty: 20,
      buy_mp_item: "Tiểu Hoàn đơn",
      buy_extra_enabled: false,
      buy_extra_qty: 20,
      buy_extra_item: "Thanh Tâm tán",
      buy_custom_enabled: false,
      custom_items: [],
      rebuy_broken_weapon: false,
      rebuy_broken_sect_gear: false,
    },
    send_gold: {
      enabled: false,
      trigger_gold: 1,
      receiver_serial: "",
      keep_min_gold: 0,
      pause_during_trade: false,
    },
    bank_gold: {
      deposit_enabled: false,
      deposit_trigger_gold: 3,
      deposit_keep_gold: 1,
      withdraw_enabled: false,
      withdraw_below_gold: 0,
      withdraw_amount: 1,
      pause_during_trade: true,
    },
    skills: {
      tame_kylan: false,
      summon_oanhon: false,
      tame_tiger: false,
      tame_tiger_map: "Thiếu Lâm",
    },
  },
  page2: {
    hp_mp_enabled: true,
    hp_mp: {
      use_hp_enabled: true,
      hp_below_pct: 50,
      hp_priority: "Chọn vật phẩm",
      use_mp_enabled: true,
      mp_below_pct: 50,
      mp_priority: "Chọn vật phẩm",
    },
    auto_merge_999: false,
    plugin_enabled: false,
    plugin: {
      range_enabled: false,
      range_val: 2000,
      loot_equip: false,
      loot_item: false,
      move_loot: false,
      chase: false,
      around_point: false,
      attack_boss: false,
      fireworks_enabled: false,
      fireworks_type: "Đặc biệt",
      use_coach_escort: true,
      use_return_charm: true,
      use_than_hanh: true,
      skill_setting_enabled: false,
      skills: [],
    },
    ngucac_enabled: false,
    ngucac_items: [],
    auto_equip_better: false,
    equip_duong_gia_horse: false,
    character: {
      level_up_enabled: false,
      target_level: 30,
      require_sect_points_enabled: false,
      require_sect_points: 30,
      stat_str: 0,
      stat_agi: 0,
      stat_int: 0,
      stat_vit: 0,
      stat_dex: 0,
      add_stats_enabled: false,
    },
    gift_7sect_levels: [],
    gift_10sect_levels: [],
    manual_pathfinding: false,
  },
  page3: {
    ghost_mode: false,
    super_optimize: false,
    refresh_image_enabled: false,
    refresh_image_sec: 30,
    custom_fps_enabled: false,
    custom_fps: 20,
  },
};

const mockRegistry: AppRegistry = {
  version: "1.0.0",
  defaultAppId: "kht2",
  apps: [
    {
      id: "vhtk2",
      name: "Võ Hiệp Truyền Kỳ II Mobile",
      package: "com.blackhole.jx2mobile",
      description: "Bản phát hành chính thức - Phiên bản Võ Hiệp Truyền Kỳ 2 Mobile",
      enabled: true,
    },
    {
      id: "kht2",
      name: "Kiếm Hiệp Tình 2 Mobile",
      package: "com.tepaylink.kiemhieptinh2mobile",
      description: "Bản hồi ức chính thức Tepaylink - Kiếm Hiệp Tình 2 Mobile (x86)",
      enabled: true,
    },
  ],
};

const mockProfiles: Record<string, AppProfile> = {
  kht2: {
    id: "kht2",
    name: "Kiếm Hiệp Tình 2 Mobile",
    package: "com.tepaylink.kiemhieptinh2mobile",
    mainActivity: "org.cocos2dx.cpp.AppActivity",
    arch: "x86",
    runtime: {
      engine: "cocos2dx",
      nativeLibrary: "libMyGame.so",
      baseAddress: "0xcb25c000",
      binarySize: 47980544,
      resolution: { width: 1280, height: 720 },
      defaultAdbSerial: "127.0.0.1:5557",
    },
    scenarios: [
      { id: "nv-chinhtuyen", title: "[NV] Chính tuyến", script: "scripts/nv-chinhtuyen.js", dataFile: "data/nv-chinhtuyen.json", enabled: false, priority: 1, hasConfig: true },
      { id: "nv-giftcode", title: "[NV] Gift Code", script: "scripts/nv-giftcode.js", dataFile: "data/nv-giftcode.json", enabled: false, priority: 2, hasConfig: true },
      { id: "nv-sumon", title: "[NV] Sư Môn", script: "scripts/nv-sumon.js", dataFile: "data/nv-sumon.json", enabled: false, priority: 3, hasConfig: true },
      { id: "nv-batnha-lon", title: "[NV] Trồng Cây Bát Nhã (lớn)", script: "scripts/nv-batnha-lon.js", dataFile: "data/nv-batnha-lon.json", enabled: false, priority: 4, hasConfig: true },
      { id: "nv-nop-chungthu", title: "[NV] Nộp Bát Nhã Chứng Thư", script: "scripts/nv-nop-chungthu.js", dataFile: "data/nv-nop-chungthu.json", enabled: false, priority: 5, hasConfig: true },
      { id: "nv-trong-hatgiong", title: "[NV] Trồng Hạt Giống", script: "scripts/nv-trong-hatgiong.js", dataFile: "data/nv-trong-hatgiong.json", enabled: false, priority: 6, hasConfig: true },
      { id: "td-theosau", title: "[TD] Theo sau", script: "scripts/td-theosau.js", dataFile: "data/td-theosau.json", enabled: false, priority: 7, hasConfig: true },
      { id: "nv-thuonghoi", title: "[NV] Thương Hội", script: "scripts/nv-thuonghoi.js", dataFile: "data/nv-thuonghoi.json", enabled: false, priority: 8, hasConfig: true },
      { id: "nv-hanhcuoc", title: "[NV] Hành Cước Thương Nhân", script: "scripts/nv-hanhcuoc.js", dataFile: "data/nv-hanhcuoc.json", enabled: false, priority: 9, hasConfig: true },
      { id: "nv-phu", title: "[NV] Nhiệm vụ phụ", script: "scripts/nv-phu.js", dataFile: "data/nv-phu.json", enabled: false, priority: 10, hasConfig: true },
      { id: "hd-yentiec", title: "[HĐ] Yến Tiệc Thịt Nướng", script: "scripts/hd-yentiec.js", dataFile: "data/hd-yentiec.json", enabled: false, priority: 11, hasConfig: true },
      { id: "hd-satthu", title: "[HĐ] Nhiệm vụ Sát Thủ", script: "scripts/hd-satthu.js", dataFile: "data/hd-satthu.json", enabled: false, priority: 12, hasConfig: true },
      { id: "hd-cuoituan", title: "[HĐ] Hoạt động cuối tuần", script: "scripts/hd-cuoituan.js", dataFile: "data/hd-cuoituan.json", enabled: false, priority: 13, hasConfig: false },
      { id: "td-giaodich-gui", title: "[TD] Giao Dịch (Gửi)", script: "scripts/td-giaodich-gui.js", dataFile: "data/td-giaodich-gui.json", enabled: false, priority: 14, hasConfig: true },
      { id: "td-giaodich-nhan", title: "[TD] Giao Dịch (Nhận)", script: "scripts/td-giaodich-nhan.js", dataFile: "data/td-giaodich-nhan.json", enabled: false, priority: 15, hasConfig: true },
      { id: "sk-hailoc", title: "[SK] Hái Lộc đầu năm", script: "scripts/sk-hailoc.js", dataFile: "data/sk-hailoc.json", enabled: false, priority: 16, hasConfig: false },
      { id: "nhat-tui-batnha", title: "Nhặt túi Bát Nhã", script: "scripts/nhat-tui-batnha.js", dataFile: "data/nhat-tui-batnha.json", enabled: false, priority: 17, hasConfig: true },
      { id: "sk-tichluy-online", title: "[SK] Tích lũy Online", script: "scripts/sk-tichluy-online.js", dataFile: "data/sk-tichluy-online.json", enabled: false, priority: 18, hasConfig: false },
      { id: "nangcap-kynang", title: "Nâng cấp kỹ năng", script: "scripts/nangcap-kynang.js", dataFile: "data/nangcap-kynang.json", enabled: false, priority: 19, hasConfig: true },
      { id: "danhquai-train", title: "Đánh quái (Train)", script: "scripts/danhquai-train.js", dataFile: "data/danhquai-train.json", enabled: false, priority: 20, hasConfig: true },
    ],
  },
  vhtk2: {
    id: "vhtk2",
    name: "Võ Hiệp Truyền Kỳ II Mobile",
    package: "com.blackhole.jx2mobile",
    mainActivity: "org.cocos2dx.lua.AppActivity",
    arch: "arm64-v8a",
    runtime: {
      engine: "cocos2dx-lua",
      resolution: { width: 960, height: 540 },
      defaultAdbSerial: "192.168.1.168:5555",
    },
    scenarios: [
      { id: "nv-chinhtuyen", title: "[NV] Chính tuyến", script: "scripts/nv-chinhtuyen.js", dataFile: "data/nv-chinhtuyen.json", enabled: false, priority: 1, hasConfig: true },
      { id: "nv-giftcode", title: "[NV] Gift Code", script: "scripts/nv-giftcode.js", dataFile: "data/nv-giftcode.json", enabled: false, priority: 2, hasConfig: true },
      { id: "nv-sumon", title: "[NV] Sư Môn", script: "scripts/nv-sumon.js", dataFile: "data/nv-sumon.json", enabled: false, priority: 3, hasConfig: true },
      { id: "nv-batnha-lon", title: "[NV] Trồng Cây Bát Nhã (lớn)", script: "scripts/nv-batnha-lon.js", dataFile: "data/nv-batnha-lon.json", enabled: false, priority: 4, hasConfig: true },
      { id: "nv-nop-chungthu", title: "[NV] Nộp Bát Nhã Chứng Thư", script: "scripts/nv-nop-chungthu.js", dataFile: "data/nv-nop-chungthu.json", enabled: false, priority: 5, hasConfig: true },
      { id: "nv-trong-hatgiong", title: "[NV] Trồng Hạt Giống", script: "scripts/nv-trong-hatgiong.js", dataFile: "data/nv-trong-hatgiong.json", enabled: false, priority: 6, hasConfig: true },
      { id: "td-theosau", title: "[TD] Theo sau", script: "scripts/td-theosau.js", dataFile: "data/td-theosau.json", enabled: false, priority: 7, hasConfig: true },
      { id: "nv-thuonghoi", title: "[NV] Thương Hội", script: "scripts/nv-thuonghoi.js", dataFile: "data/nv-thuonghoi.json", enabled: false, priority: 8, hasConfig: true },
      { id: "nv-hanhcuoc", title: "[NV] Hành Cước Thương Nhân", script: "scripts/nv-hanhcuoc.js", dataFile: "data/nv-hanhcuoc.json", enabled: false, priority: 9, hasConfig: true },
      { id: "nv-phu", title: "[NV] Nhiệm vụ phụ", script: "scripts/nv-phu.js", dataFile: "data/nv-phu.json", enabled: false, priority: 10, hasConfig: true },
      { id: "hd-yentiec", title: "[HĐ] Yến Tiệc Thịt Nướng", script: "scripts/hd-yentiec.js", dataFile: "data/hd-yentiec.json", enabled: false, priority: 11, hasConfig: true },
      { id: "hd-satthu", title: "[HĐ] Nhiệm vụ Sát Thủ", script: "scripts/hd-satthu.js", dataFile: "data/hd-satthu.json", enabled: false, priority: 12, hasConfig: true },
      { id: "hd-cuoituan", title: "[HĐ] Hoạt động cuối tuần", script: "scripts/hd-cuoituan.js", dataFile: "data/hd-cuoituan.json", enabled: false, priority: 13, hasConfig: false },
      { id: "td-giaodich-gui", title: "[TD] Giao Dịch (Gửi)", script: "scripts/td-giaodich-gui.js", dataFile: "data/td-giaodich-gui.json", enabled: false, priority: 14, hasConfig: true },
      { id: "td-giaodich-nhan", title: "[TD] Giao Dịch (Nhận)", script: "scripts/td-giaodich-nhan.js", dataFile: "data/td-giaodich-nhan.json", enabled: false, priority: 15, hasConfig: true },
      { id: "sk-hailoc", title: "[SK] Hái Lộc đầu năm", script: "scripts/sk-hailoc.js", dataFile: "data/sk-hailoc.json", enabled: false, priority: 16, hasConfig: false },
      { id: "nhat-tui-batnha", title: "Nhặt túi Bát Nhã", script: "scripts/nhat-tui-batnha.js", dataFile: "data/nhat-tui-batnha.json", enabled: false, priority: 17, hasConfig: true },
      { id: "sk-tichluy-online", title: "[SK] Tích lũy Online", script: "scripts/sk-tichluy-online.js", dataFile: "data/sk-tichluy-online.json", enabled: false, priority: 18, hasConfig: false },
      { id: "nangcap-kynang", title: "Nâng cấp kỹ năng", script: "scripts/nangcap-kynang.js", dataFile: "data/nangcap-kynang.json", enabled: false, priority: 19, hasConfig: true },
      { id: "danhquai-train", title: "Đánh quái (Train)", script: "scripts/danhquai-train.js", dataFile: "data/danhquai-train.json", enabled: false, priority: 20, hasConfig: true },
    ],
  },
};

function hasTauriInternals(): boolean {
  if (typeof window === "undefined") return false;
  const w = window as any;
  return Boolean(w.__TAURI_INTERNALS__ || w.__TAURI__);
}

function getTauriInvoke(): ((cmd: string, args?: any) => Promise<any>) | null {
  if (!hasTauriInternals()) return null;
  const w = window as any;
  if (w?.__TAURI__?.core?.invoke) {
    return w.__TAURI__.core.invoke;
  }
  if (w?.__TAURI__?.invoke) {
    return w.__TAURI__.invoke;
  }
  return invoke;
}

function subscribeTauriEvent<T>(
  eventName: string,
  callback: (payload: T) => void
): () => void {
  if (!hasTauriInternals()) return () => {};
  let unlistenFn: (() => void) | null = null;
  let disposed = false;

  const w = window as any;
  const register = w.__TAURI__?.event?.listen
    ? w.__TAURI__.event.listen(eventName, (e: any) => {
        if (!disposed && e?.payload !== undefined) callback(e.payload as T);
      })
    : listen<T>(eventName, (e) => {
        if (!disposed && e?.payload !== undefined) callback(e.payload);
      });

  Promise.resolve(register)
    .then((u) => {
      if (disposed) {
        if (typeof u === "function") u();
      } else {
        unlistenFn = typeof u === "function" ? u : null;
      }
    })
    .catch((err) => console.warn(`listen(${eventName}) error:`, err));

  return () => {
    disposed = true;
    if (unlistenFn) unlistenFn();
  };
}

export const tauriClient = {
  async getProfileRegistry(): Promise<AppRegistry> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("get_profile_registry");
      } catch (e) {
        console.warn("get_profile_registry via Tauri error:", e);
      }
    }
    return mockRegistry;
  },

  async loadAppProfile(appId: string): Promise<AppProfile> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("load_app_profile", { appId });
      } catch (e) {
        console.warn("load_app_profile via Tauri error:", e);
      }
    }
    return mockProfiles[appId] || mockProfiles.kht2;
  },

  async getAccountsConfig(appId: string): Promise<AccountsConfig> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("get_accounts_config", { appId });
      } catch (e) {
        console.warn("get_accounts_config error:", e);
      }
    }
    return {
      defaultAccount: {
        accountType: "tpl_id",
        username: "tcandt123",
        password: "",
        serverGroup: "Kiếm Hiệp Tình 2",
        serverName: "S21. Kim Quy (07/11)",
        characterName: "AutoVipPro",
        characterSlot: 1,
      },
      devices: {
        "127.0.0.1:5557": {
          accountType: "tpl_id",
          username: "tcandt123",
          password: "",
          serverGroup: "Kiếm Hiệp Tình 2",
          serverName: "S21. Kim Quy (07/11)",
          characterName: "AutoVipPro",
          characterSlot: 1,
        },
      },
    };
  },

  async saveAccountsConfig(appId: string, config: AccountsConfig): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      await inv("save_accounts_config", { appId, config });
    }
  },

  async getFactionsList(appId: string): Promise<FactionManifest[]> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("get_factions_list", { appId });
      } catch (e) {
        console.warn("get_factions_list error:", e);
      }
    }
    return [
      { id: "vodang-tucgia", faction: "Võ Đang", route: "Tục Gia", npc: "Đạo Nhất Chân Nhân", map: "Võ Đang Phái", requiredLevel: 10 },
      { id: "vodang-daogia", faction: "Võ Đang", route: "Đạo Gia", npc: "Đạo Nhất Chân Nhân", map: "Võ Đang Phái", requiredLevel: 10 },
      { id: "thieulam-tucgia", faction: "Thiếu Lâm", route: "Tục Gia", npc: "Huyền Từ Phương Trượng", map: "Thiếu Lâm Tự", requiredLevel: 10 },
    ];
  },

  async getTelemetryData(appId: string): Promise<any> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("get_telemetry_data", { appId });
      } catch (e) {
        console.warn("get_telemetry_data error:", e);
      }
    }
    return {};
  },

  async scanEmulators(targetPackage?: string): Promise<EmulatorDevice[]> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("scan_emulators", { targetPackage });
      } catch (e) {
        console.warn("scan_emulators error:", e);
      }
    }
    return [
      {
        serial: "127.0.0.1:5557",
        label: "LDPlayer 9 (127.0.0.1:5557)",
        status: "online",
        model: "SM_S9110",
        product: "SM-S9110",
        foregroundPackage: targetPackage || "com.tepaylink.kiemhieptinh2mobile",
        isGameRunning: true,
        armed: false,
      },
      {
        serial: "emulator-5556",
        label: "LDPlayer (emulator-5556)",
        status: "online",
        model: "SM_S9110",
        product: "SM-S9110",
        foregroundPackage: targetPackage,
        isGameRunning: false,
        armed: false,
      },
    ];
  },

  async ensureAppLaunched(serial: string, pkg: string, activity?: string): Promise<boolean> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("ensure_app_launched", { serial, package: pkg, activity });
      } catch (e) {
        console.error("ensure_app_launched error:", e);
      }
    }
    return true;
  },

  async startRunner(
    appId: string,
    serial: string,
    scenarioIds: string[],
    accountOverride?: AccountDetails,
    taskOptions?: TaskCustomOptions
  ): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      await inv("start_runner", {
        appId,
        serial,
        scenarioIds,
        accountOverride,
        taskOptions,
      });
    }
  },

  async stopRunner(serial: string): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      await inv("stop_runner", { serial });
    }
  },

  async togglePauseRunner(serial: string): Promise<boolean> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("toggle_pause_runner", { serial });
    }
    return false;
  },

  async winMinimize(): Promise<void> {
    if (hasTauriInternals()) {
      try {
        await getCurrentWindow().minimize();
        return;
      } catch (e) {
        console.warn("getCurrentWindow().minimize() failed, trying IPC command:", e);
      }
    }
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("win_minimize");
        return;
      } catch (e) {
        console.warn("win_minimize error, falling back to window_minimize:", e);
      }
      await inv("window_minimize");
    }
  },

  async winToggleMaximize(): Promise<void> {
    if (hasTauriInternals()) {
      try {
        await getCurrentWindow().toggleMaximize();
        return;
      } catch (e) {
        console.warn("getCurrentWindow().toggleMaximize() failed, trying IPC command:", e);
      }
    }
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("win_toggle_maximize");
        return;
      } catch (e) {
        console.warn("win_toggle_maximize error, falling back to window_toggle_maximize:", e);
      }
      await inv("window_toggle_maximize");
    }
  },

  async winCloseOrExit(mode: "launcher" | "dashboard"): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("win_close_or_exit", { mode });
        return;
      } catch (e) {
        console.warn("win_close_or_exit error, falling back:", e);
      }
      if (mode === "launcher") {
        await inv("app_exit");
        return;
      }
    }
    if (hasTauriInternals() && mode === "launcher") {
      await getCurrentWindow().close();
    }
  },

  async windowMinimize(): Promise<void> {
    return this.winMinimize();
  },

  async windowToggleMaximize(): Promise<void> {
    return this.winToggleMaximize();
  },

  async windowClose(): Promise<void> {
    return this.winCloseOrExit("dashboard");
  },

  async appExit(): Promise<void> {
    return this.winCloseOrExit("launcher");
  },

  async getLdPlayerSettings(): Promise<LdPlayerStatusResponse> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("ldplayer_get_settings");
      } catch (e) {
        console.warn("ldplayer_get_settings error:", e);
      }
    }
    return {
      settings: {
        fixedWidth: 1280,
        fixedHeight: 720,
        fixedDpi: 240,
        autoRoot: true,
        autoSortWnd: true,
      },
      detectedPath: "C:\\LDPlayer\\LDPlayer9\\ldconsole.exe",
      isAvailable: true,
    };
  },

  async saveLdPlayerSettings(settings: LdPlayerSettings): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("ldplayer_save_settings", { settings });
      } catch (e) {
        console.warn("ldplayer_save_settings error:", e);
      }
    }
  },

  async sortLdPlayerWindows(): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("ldplayer_sort_windows");
      } catch (e) {
        console.warn("ldplayer_sort_windows error:", e);
      }
    }
  },

  async modifyLdPlayerDevice(
    index: number,
    width: number,
    height: number,
    dpi: number,
    root: boolean
  ): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("ldplayer_modify_device", { index, width, height, dpi, root });
      } catch (e) {
        console.warn("ldplayer_modify_device error:", e);
      }
    }
  },

  async launchLdPlayerDevice(index: number): Promise<string> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("ldplayer_launch_device", { index });
      } catch (e) {
        console.error("ldplayer_launch_device error:", e);
        throw e;
      }
    }
    return `[Mock] Đã gửi lệnh khởi chạy LDPlayer #${index}`;
  },

  async getSectRegistry(appId: string): Promise<SectDefinition[]> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        const res = await inv("get_sect_registry", { appId });
        if (Array.isArray(res) && res.length > 0) {
          return res;
        }
      } catch (e) {
        console.warn("get_sect_registry error:", e);
      }
    }
    return DEFAULT_SECT_REGISTRY;
  },

  async getNvChinhTuyenConfig(appId: string): Promise<NvChinhTuyenConfig> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("get_nv_chinhtuyen_config", { appId });
      } catch (e) {
        console.warn("get_nv_chinhtuyen_config error:", e);
      }
    }
    return DEFAULT_NV_CHINHTUYEN_CONFIG;
  },

  async saveNvChinhTuyenConfig(
    appId: string,
    config: NvChinhTuyenConfig
  ): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("save_nv_chinhtuyen_config", { appId, config });
      } catch (e) {
        console.error("save_nv_chinhtuyen_config error:", e);
        throw e;
      }
    }
  },

  async getSumonMonsters(appId: string): Promise<string[]> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        const res = await inv("get_sumon_monsters", { appId });
        if (Array.isArray(res) && res.length > 0) return res;
      } catch (e) {
        console.warn("get_sumon_monsters error:", e);
      }
    }
    return DEFAULT_SUMON_MONSTERS;
  },

  async getNvSuMonConfig(appId: string): Promise<NvSuMonConfig> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("get_nv_sumon_config", { appId });
      } catch (e) {
        console.warn("get_nv_sumon_config error:", e);
      }
    }
    return DEFAULT_NV_SUMON_CONFIG;
  },

  async saveNvSuMonConfig(appId: string, config: NvSuMonConfig): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("save_nv_sumon_config", { appId, config });
      } catch (e) {
        console.error("save_nv_sumon_config error:", e);
        throw e;
      }
    }
  },

  async getNvBatNhaLonConfig(appId: string): Promise<NvBatNhaLonConfig> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("get_nv_batnha_lon_config", { appId });
      } catch (e) {
        console.warn("get_nv_batnha_lon_config error:", e);
      }
    }
    return DEFAULT_NV_BATNHA_LON_CONFIG;
  },

  async saveNvBatNhaLonConfig(
    appId: string,
    config: NvBatNhaLonConfig
  ): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("save_nv_batnha_lon_config", { appId, config });
      } catch (e) {
        console.error("save_nv_batnha_lon_config error:", e);
        throw e;
      }
    }
  },

  async getNvBnctConfig(appId: string): Promise<NvBnctConfig> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        return await inv("get_nv_bnct_config", { appId });
      } catch (e) {
        console.warn("get_nv_bnct_config error:", e);
      }
    }
    return DEFAULT_NV_BNCT_CONFIG;
  },

  async saveNvBnctConfig(appId: string, config: NvBnctConfig): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("save_nv_bnct_config", { appId, config });
      } catch (e) {
        console.error("save_nv_bnct_config error:", e);
        throw e;
      }
    }
  },

  async getNvPhuConfig(appId: string): Promise<NvPhuConfig> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        const res: NvPhuConfig = await inv("get_nv_phu_config", { appId });
        if (res && Array.isArray(res.quests) && res.quests.length > 0) {
          return res;
        }
      } catch (e) {
        console.warn("get_nv_phu_config error:", e);
      }
    }
    return DEFAULT_NV_PHU_CONFIG;
  },

  async saveNvPhuConfig(appId: string, config: NvPhuConfig): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        await inv("save_nv_phu_config", { appId, config });
      } catch (e) {
        console.error("save_nv_phu_config error:", e);
        throw e;
      }
    }
  },

  async ldQuitOne(index: number): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      await inv("ld_quit_one", { index });
    }
  },

  async ldQuitAll(): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      await inv("ld_quit_all");
    }
  },

  async ldInstallApk(
    index: number | null,
    serial: string,
    apkPath: string
  ): Promise<string> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("ld_install_apk", { index, serial, apkPath });
    }
    return `[Mock] Đã cài đặt ${apkPath} vào ${serial}`;
  },

  async ldShowWindow(hwnd: number): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      await inv("ld_show_window", { hwnd });
    }
  },

  async ldHideWindow(hwnd: number): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      await inv("ld_hide_window", { hwnd });
    }
  },

  async pickApkFile(): Promise<string | null> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("pick_apk_file");
    }
    return null;
  },

  async profileCopyConfig(
    appId: string,
    fromDevice: string,
    toDevices: string[]
  ): Promise<string> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("profile_copy_config", { appId, fromDevice, toDevices });
    }
    return `[Mock] Đã sao chép cấu hình từ ${fromDevice}`;
  },

  async profileResetConfig(appId: string, device: string): Promise<string> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("profile_reset_config", { appId, device });
    }
    return `[Mock] Đã reset cấu hình cho ${device}`;
  },

  async getUtilitiesConfig(appId: string): Promise<UtilitiesConfig> {
    const inv = getTauriInvoke();
    if (inv) {
      try {
        const res = await inv("get_utilities_config", { appId });
        if (res && res.page1 && res.page2 && res.page3) {
          return res as UtilitiesConfig;
        }
      } catch (e) {
        console.warn("get_utilities_config error:", e);
      }
    }
    return DEFAULT_UTILITIES_CONFIG;
  },

  async saveUtilitiesConfig(
    appId: string,
    config: UtilitiesConfig
  ): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      await inv("save_utilities_config", { appId, config });
    }
  },

  onRunnerLog(callback: (log: RunnerLogEvent) => void): () => void {
    return subscribeTauriEvent<RunnerLogEvent>("runner_log", callback);
  },

  // =========================================================================
  // SPEC_01 Standard 8 IPC Commands & 4 Events (Section 7.3)
  // =========================================================================

  async scanDevices(appId: string): Promise<DeviceRuntimeView[]> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("scan_devices", { app_id: appId });
    }
    const now = Date.now();
    return [
      {
        device_id: "ld-0",
        ld_index: 0,
        display_name: "LDPlayer",
        enabled: false,
        state: "OFFLINE",
        powered_on: false,
        status_text: "OFFLINE",
        latest_log_line: null,
        active_task_id: null,
        updated_at_ms: now,
      },
      {
        device_id: "ld-1",
        ld_index: 1,
        display_name: "LDPlayer-1",
        enabled: false,
        state: "OFFLINE",
        powered_on: false,
        status_text: "OFFLINE",
        latest_log_line: null,
        active_task_id: null,
        updated_at_ms: now,
      },
    ];
  },

  async toggleDeviceEnabled(
    appId: string,
    deviceId: string,
    enabled: boolean
  ): Promise<DeviceRuntimeView> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("toggle_device_enabled", {
        app_id: appId,
        device_id: deviceId,
        enabled,
      });
    }
    return {
      device_id: deviceId,
      ld_index: Number(deviceId.replace("ld-", "")) || 0,
      display_name: deviceId === "ld-0" ? "LDPlayer" : `LDPlayer-${deviceId.replace("ld-", "")}`,
      enabled,
      state: enabled ? "WAITING_FOR_TASK" : "PAUSED",
      powered_on: false,
      status_text: enabled ? "Chờ chọn NV" : "Tạm dừng",
      latest_log_line: enabled
        ? "Đã bật tài khoản — đang chờ chọn ít nhất 1 nhiệm vụ để bắt đầu."
        : "Người dùng đã bỏ chọn — tạm dừng an toàn (giữ nguyên giả lập).",
      active_task_id: null,
      updated_at_ms: Date.now(),
    };
  },

  async toggleAllDevices(
    appId: string,
    enabled: boolean
  ): Promise<DeviceRuntimeView[]> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("toggle_all_devices", { app_id: appId, enabled });
    }
    const list = await this.scanDevices(appId);
    return list.map((d) => ({
      ...d,
      enabled,
      state: enabled ? "WAITING_FOR_TASK" : "PAUSED",
      status_text: enabled ? "Chờ chọn NV" : "Tạm dừng",
      updated_at_ms: Date.now(),
    }));
  },

  async toggleInstanceTask(
    appId: string,
    deviceId: string,
    taskId: string,
    enabled: boolean
  ): Promise<DeviceRuntimeView> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("toggle_instance_task", {
        app_id: appId,
        device_id: deviceId,
        task_id: taskId,
        enabled,
      });
    }
    return {
      device_id: deviceId,
      ld_index: Number(deviceId.replace("ld-", "")) || 0,
      display_name: deviceId === "ld-0" ? "LDPlayer" : `LDPlayer-${deviceId.replace("ld-", "")}`,
      enabled: false,
      state: "OFFLINE",
      powered_on: false,
      status_text: "OFFLINE",
      latest_log_line: null,
      active_task_id: enabled ? taskId : null,
      updated_at_ms: Date.now(),
    };
  },

  async getInstanceProfile(
    appId: string,
    deviceId: string
  ): Promise<InstanceProfile> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("get_instance_profile", {
        app_id: appId,
        device_id: deviceId,
      });
    }
    const profile = mockProfiles[appId] || mockProfiles.kht2;
    return {
      schema_version: 1,
      app_id: appId,
      device_id: deviceId,
      ld_index: Number(deviceId.replace("ld-", "")) || 0,
      display_name: deviceId === "ld-0" ? "LDPlayer" : `LDPlayer-${deviceId.replace("ld-", "")}`,
      enabled: false,
      tasks: profile.scenarios.map((s) => ({
        task_id: s.id,
        enabled: false,
        status: "NOT_STARTED",
      })),
      extensions: {},
    };
  },

  async arrangeEmulatorWindows(): Promise<string> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("arrange_emulator_windows", {});
    }
    return "[LDPlayer] Đã sắp xếp cửa sổ theo lưới màn hình (Mock).";
  },

  async getDeviceLogs(
    deviceId?: string,
    limit?: number
  ): Promise<DeviceLogEntry[]> {
    const inv = getTauriInvoke();
    if (inv) {
      return await inv("get_device_logs", {
        device_id: deviceId ?? null,
        limit: limit ?? null,
      });
    }
    return [];
  },

  async clearDeviceLogs(deviceId?: string): Promise<void> {
    const inv = getTauriInvoke();
    if (inv) {
      await inv("clear_device_logs", { device_id: deviceId ?? null });
    }
  },

  onDeviceStateChanged(callback: (view: DeviceRuntimeView) => void): () => void {
    return subscribeTauriEvent<DeviceRuntimeView>("device:state-changed", callback);
  },

  onDeviceListUpdated(callback: (views: DeviceRuntimeView[]) => void): () => void {
    return subscribeTauriEvent<DeviceRuntimeView[]>("device:list-updated", callback);
  },

  onLogEntry(callback: (entry: DeviceLogEntry) => void): () => void {
    return subscribeTauriEvent<DeviceLogEntry>("log:entry", callback);
  },

  onLogEntryUpdated(callback: (entry: DeviceLogEntry) => void): () => void {
    return subscribeTauriEvent<DeviceLogEntry>("log:entry-updated", callback);
  },
};
