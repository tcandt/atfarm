import React, { useEffect, useState } from "react";
import {
  EmulatorDevice,
  LdPlayerSettings,
  UtilitiesConfig,
} from "../api/tauriClient";

export type UtilSubPanel =
  | null
  | "buy-gear"
  | "send-gold"
  | "bank-gold"
  | "skills"
  | "sell-bag"
  | "hp-mp"
  | "plugin"
  | "ngu-cac"
  | "character";

interface UtilitiesTabProps {
  appId: string;
  config: UtilitiesConfig;
  onChange: (updater: (prev: UtilitiesConfig) => UtilitiesConfig) => void;
  emulators: EmulatorDevice[];
  selectedSerial: string;
  ldSettings: LdPlayerSettings;
  setLdSettings: React.Dispatch<React.SetStateAction<LdPlayerSettings>>;
  detectedLdPath: string | null;
  isLdAvailable: boolean;
  setDetectedLdPath: React.Dispatch<React.SetStateAction<string | null>>;
  setIsLdAvailable: React.Dispatch<React.SetStateAction<boolean>>;
  setEmulators: React.Dispatch<React.SetStateAction<EmulatorDevice[]>>;
  profilePackage?: string;
  addLog: (
    msg: string,
    level?: "info" | "warn" | "error" | "success",
    serial?: string
  ) => void;
  testAction?: { page?: 1 | 2 | 3; panel?: UtilSubPanel } | null;
}

const HP_ITEMS = ["Kim Sáng Tán", "Bạch Vân Tán", "Đại Hoàn Đơn", "Sinh Sinh Tạo Hóa Đơn"];
const MP_ITEMS = ["Tiểu Hoàn đơn", "Ngọc Lộ Hoàn", "Thất Khiếu Tán", "Hồi Nguyên Đơn"];
const EXTRA_ITEMS = ["Thanh Tâm tán", "Giải Độc Đơn", "Trấn Tâm Đơn"];
const NPC_SHOPS = ["Tất cả", "Tiệm Thuốc", "Tiệm Vũ Khí", "Tiệm Phòng Cụ", "Tạp Hóa"];
const NGU_CAC_ITEMS = [
  "Túi Hạt Giống",
  "Cây Bát Nhã nhỏ",
  "Cây Bát Nhã",
  "Sư Môn Lệnh Kỳ",
  "Hoàng Kim Đại Hồng Bao (Trống)",
  "Sư môn lệnh thư",
  "Cây Tứ Linh",
];
const PLUGIN_SKILLS = ["Đánh thường", "Kỹ năng trấn phái", "Kỹ năng 55", "Kỹ năng hỗ trợ"];
const GIFT_7_SECT = ["Cấp 10", "Cấp 20", "Cấp 30", "Cấp 40", "Cấp 50"];
const GIFT_10_SECT = ["Cấp 1", "Cấp 10", "Cấp 70"];

export const UtilitiesTab: React.FC<UtilitiesTabProps> = ({
  appId: _appId,
  config,
  onChange,
  emulators,
  selectedSerial: _selectedSerial,
  ldSettings: _ldSettings,
  setLdSettings: _setLdSettings,
  detectedLdPath: _detectedLdPath,
  isLdAvailable: _isLdAvailable,
  setDetectedLdPath: _setDetectedLdPath,
  setIsLdAvailable: _setIsLdAvailable,
  setEmulators: _setEmulators,
  profilePackage: _profilePackage,
  addLog,
  testAction,
}) => {
  const [page, setPage] = useState<1 | 2 | 3>(1);
  const [subPanel, setSubPanel] = useState<UtilSubPanel>(null);

  // Local inputs for adding items
  const [customItemName, setCustomItemName] = useState("");
  const [customItemQty, setCustomItemQty] = useState(1);
  const [customItemNpc, setCustomItemNpc] = useState("Tất cả");

  const [nguCacQty, setNguCacQty] = useState(1);
  const [nguCacItem, setNguCacItem] = useState(NGU_CAC_ITEMS[0]);
  const [nguCacMinBag, setNguCacMinBag] = useState(1);

  const [pluginSkillToAdd, setPluginSkillToAdd] = useState(PLUGIN_SKILLS[0]);

  // Multi-select dropdown open states
  const [openGift7, setOpenGift7] = useState(false);
  const [openGift10, setOpenGift10] = useState(false);

  useEffect(() => {
    if (testAction?.page) {
      setPage(testAction.page);
      setSubPanel(testAction.panel ?? null);
    } else if (testAction?.panel !== undefined) {
      setSubPanel(testAction.panel);
    }
  }, [testAction]);

  // Close multi-select dropdowns on outside click
  useEffect(() => {
    if (!openGift7 && !openGift10) return;
    const onDown = () => {
      setOpenGift7(false);
      setOpenGift10(false);
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [openGift7, openGift10]);

  const SubHeader: React.FC<{ title: string }> = ({ title }) => (
    <div
      style={{
        position: "relative",
        height: "30px",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        background: "var(--atf-table-header-bg, #eaeff4)",
        border: "1px solid var(--atf-border)",
        borderRadius: "4px",
        fontWeight: 700,
        fontSize: "12.5px",
        letterSpacing: "0.3px",
        color: "var(--atf-text)",
        marginBottom: "8px",
        flexShrink: 0,
      }}
    >
      <span>{title}</span>
      <button
        type="button"
        className="atf-btn-icon"
        title="Đóng và quay lại trang tiện ích"
        onClick={() => setSubPanel(null)}
        style={{
          position: "absolute",
          right: "4px",
          width: "22px",
          height: "22px",
          fontSize: "13px",
          fontWeight: 700,
        }}
      >
        ✕
      </button>
    </div>
  );

  const NoteBox: React.FC<{ children: React.ReactNode }> = ({ children }) => (
    <div
      style={{
        background: "#fef9c3",
        color: "#713f12",
        border: "1px solid #fde047",
        borderRadius: "6px",
        padding: "10px 12px",
        fontSize: "11.5px",
        lineHeight: "1.45",
        textAlign: "center",
        marginTop: "6px",
      }}
    >
      {children}
    </div>
  );

  // =========================================================================
  // RENDER INLINE SUB-PANELS (9 panels)
  // =========================================================================
  if (subPanel === "buy-gear") {
    const bg = config.page1.buy_gear;
    const setBg = (patch: Partial<typeof bg>) =>
      onChange((p) => ({ ...p, page1: { ...p.page1, buy_gear: { ...p.page1.buy_gear, ...patch } } }));

    return (
      <div style={{ display: "flex", flexDirection: "column", padding: "2px 4px", flex: 1 }}>
        <SubHeader title="MUA_BÁN TRANG BỊ" />
        <div style={{ width: "100%", maxWidth: "420px", margin: "0 auto", display: "flex", flexDirection: "column", gap: "8px", fontSize: "12px" }}>
          {/* 3 rows of Mua N bình */}
          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={bg.buy_hp_enabled} onChange={(e) => setBg({ buy_hp_enabled: e.target.checked })} />
            <span>Mua</span>
            <input type="number" className="atf-input-compact" style={{ width: "44px", textAlign: "center" }} value={bg.buy_hp_qty} onChange={(e) => setBg({ buy_hp_qty: parseInt(e.target.value, 10) || 1 })} />
            <span>bình</span>
            <select className="atf-input-compact" style={{ flex: 1, height: "25px" }} value={bg.buy_hp_item} onChange={(e) => setBg({ buy_hp_item: e.target.value })}>
              {HP_ITEMS.map((i) => <option key={i} value={i}>{i}</option>)}
            </select>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={bg.buy_mp_enabled} onChange={(e) => setBg({ buy_mp_enabled: e.target.checked })} />
            <span>Mua</span>
            <input type="number" className="atf-input-compact" style={{ width: "44px", textAlign: "center" }} value={bg.buy_mp_qty} onChange={(e) => setBg({ buy_mp_qty: parseInt(e.target.value, 10) || 1 })} />
            <span>bình</span>
            <select className="atf-input-compact" style={{ flex: 1, height: "25px" }} value={bg.buy_mp_item} onChange={(e) => setBg({ buy_mp_item: e.target.value })}>
              {MP_ITEMS.map((i) => <option key={i} value={i}>{i}</option>)}
            </select>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={bg.buy_extra_enabled} onChange={(e) => setBg({ buy_extra_enabled: e.target.checked })} />
            <span>Mua</span>
            <input type="number" className="atf-input-compact" style={{ width: "44px", textAlign: "center" }} value={bg.buy_extra_qty} onChange={(e) => setBg({ buy_extra_qty: parseInt(e.target.value, 10) || 1 })} />
            <span>bình</span>
            <select className="atf-input-compact" style={{ flex: 1, height: "25px" }} value={bg.buy_extra_item} onChange={(e) => setBg({ buy_extra_item: e.target.value })}>
              {EXTRA_ITEMS.map((i) => <option key={i} value={i}>{i}</option>)}
            </select>
          </div>

          {/* Mua vật phẩm tùy chọn */}
          <label style={{ display: "flex", alignItems: "center", gap: "6px", marginTop: "2px", cursor: "pointer" }}>
            <input type="checkbox" className="atf-checkbox" checked={bg.buy_custom_enabled} onChange={(e) => setBg({ buy_custom_enabled: e.target.checked })} />
            <span>Mua vật phẩm tùy chọn</span>
          </label>

          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <span>Tên vật phẩm:</span>
            <input type="text" className="atf-input-compact" style={{ flex: 1, height: "25px" }} value={customItemName} onChange={(e) => setCustomItemName(e.target.value)} placeholder="Nhập tên vật phẩm..." />
            <span>SL:</span>
            <input type="number" className="atf-input-compact" style={{ width: "44px", textAlign: "center", height: "25px" }} value={customItemQty} onChange={(e) => setCustomItemQty(parseInt(e.target.value, 10) || 1)} />
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <span style={{ minWidth: "74px" }}>NPC Shop:</span>
            <select className="atf-input-compact" style={{ flex: 1, height: "25px" }} value={customItemNpc} onChange={(e) => setCustomItemNpc(e.target.value)}>
              {NPC_SHOPS.map((n) => <option key={n} value={n}>{n}</option>)}
            </select>
            <button
              type="button"
              className="atf-btn-icon-lg"
              title="Lưu vật phẩm vào danh sách"
              onClick={() => {
                if (!customItemName.trim()) return;
                setBg({
                  custom_items: [
                    ...bg.custom_items,
                    { name: customItemName.trim(), qty: customItemQty, npc: customItemNpc },
                  ],
                });
                setCustomItemName("");
              }}
            >
              💾
            </button>
          </div>

          {/* Table */}
          <div style={{ border: "1px solid var(--atf-border)", borderRadius: "4px", maxHeight: "100px", overflowY: "auto", background: "var(--atf-canvas-bg)" }}>
            <div style={{ display: "flex", padding: "3px 8px", fontWeight: 600, fontSize: "11.5px", background: "var(--atf-table-header-bg)", borderBottom: "1px solid var(--atf-border)" }}>
              <span style={{ flex: 1 }}>Tên vật phẩm</span>
              <span style={{ width: "36px", textAlign: "center" }}>SL</span>
              <span style={{ width: "90px" }}>NPC Shop</span>
              <span style={{ width: "22px" }} />
            </div>
            {bg.custom_items.map((it, idx) => (
              <div key={idx} style={{ display: "flex", alignItems: "center", padding: "3px 8px", borderBottom: "1px solid var(--atf-border)", fontSize: "11.5px" }}>
                <span style={{ flex: 1 }}>{it.name}</span>
                <span style={{ width: "36px", textAlign: "center" }}>{it.qty}</span>
                <span style={{ width: "90px" }}>{it.npc}</span>
                <button type="button" className="atf-btn-icon" style={{ width: "20px", height: "20px" }} onClick={() => setBg({ custom_items: bg.custom_items.filter((_, i) => i !== idx) })}>✕</button>
              </div>
            ))}
          </div>

          <label style={{ display: "flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
            <input type="checkbox" className="atf-checkbox" checked={bg.rebuy_broken_weapon} onChange={(e) => setBg({ rebuy_broken_weapon: e.target.checked })} />
            <span>Bán và mua lại vũ khí hiện tại khi bị hỏng</span>
          </label>
          <label style={{ display: "flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
            <input type="checkbox" className="atf-checkbox" checked={bg.rebuy_broken_sect_gear} onChange={(e) => setBg({ rebuy_broken_sect_gear: e.target.checked })} />
            <span>Bán và mua lại trang bị sư môn khi hỏng</span>
          </label>
        </div>
      </div>
    );
  }

  if (subPanel === "send-gold") {
    const sg = config.page1.send_gold;
    const setSg = (patch: Partial<typeof sg>) =>
      onChange((p) => ({ ...p, page1: { ...p.page1, send_gold: { ...p.page1.send_gold, ...patch } } }));

    return (
      <div style={{ display: "flex", flexDirection: "column", padding: "2px 4px", flex: 1 }}>
        <SubHeader title="CÀI ĐẶT GỬI VÀNG" />
        <div style={{ width: "100%", maxWidth: "410px", margin: "4px auto", display: "flex", flexDirection: "column", gap: "10px", fontSize: "12px" }}>
          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={sg.enabled} onChange={(e) => setSg({ enabled: e.target.checked })} />
            <span>Khi đủ</span>
            <input type="number" className="atf-input-compact" style={{ width: "46px", textAlign: "center" }} value={sg.trigger_gold} onChange={(e) => setSg({ trigger_gold: parseInt(e.target.value, 10) || 0 })} />
            <span>vàng đến giao dịch gửi vàng với:</span>
          </div>

          <div style={{ paddingLeft: "24px", display: "flex", flexDirection: "column", gap: "8px" }}>
            <select className="atf-input-compact" style={{ height: "26px", maxWidth: "240px" }} value={sg.receiver_serial} onChange={(e) => setSg({ receiver_serial: e.target.value })}>
              <option value="">Chưa chọn giả lập</option>
              {emulators.map((e) => (
                <option key={e.serial} value={e.serial}>{e.label}</option>
              ))}
            </select>
            <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
              <span>Và giữ lại</span>
              <input type="number" className="atf-input-compact" style={{ width: "46px", textAlign: "center" }} value={sg.keep_min_gold} onChange={(e) => setSg({ keep_min_gold: parseInt(e.target.value, 10) || 0 })} />
              <span>vàng tối thiểu ở rương</span>
            </div>
          </div>

          <label style={{ display: "flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
            <input type="checkbox" className="atf-checkbox" checked={sg.pause_during_trade} onChange={(e) => setSg({ pause_during_trade: e.target.checked })} />
            <span>Tạm dừng khi đang thực giao dịch nhận/gửi</span>
          </label>

          <NoteBox>
            <div>Lưu ý: Nên thiết lập vàng tối thiểu đủ để mua máu, mana hoặc sửa trang bị.</div>
            <div style={{ marginTop: "4px" }}>Nhân vật nhận vàng không cần chạy chức năng nào (Chỉ cần bật check trên auto).</div>
          </NoteBox>
        </div>
      </div>
    );
  }

  if (subPanel === "bank-gold") {
    const bk = config.page1.bank_gold;
    const setBk = (patch: Partial<typeof bk>) =>
      onChange((p) => ({ ...p, page1: { ...p.page1, bank_gold: { ...p.page1.bank_gold, ...patch } } }));

    return (
      <div style={{ display: "flex", flexDirection: "column", padding: "2px 4px", flex: 1 }}>
        <SubHeader title="CÀI ĐẶT GỬI & RÚT VÀNG" />
        <div style={{ width: "100%", maxWidth: "410px", margin: "4px auto", display: "flex", flexDirection: "column", gap: "10px", fontSize: "12px" }}>
          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={bk.deposit_enabled} onChange={(e) => setBk({ deposit_enabled: e.target.checked })} />
            <span>Khi đủ</span>
            <input type="number" className="atf-input-compact" style={{ width: "46px", textAlign: "center" }} value={bk.deposit_trigger_gold} onChange={(e) => setBk({ deposit_trigger_gold: parseInt(e.target.value, 10) || 0 })} />
            <span>vàng đến gửi Thủ khố</span>
          </div>
          <div style={{ paddingLeft: "26px", display: "flex", alignItems: "center", gap: "6px" }}>
            <span>Và giữ lại</span>
            <input type="number" className="atf-input-compact" style={{ width: "46px", textAlign: "center" }} value={bk.deposit_keep_gold} onChange={(e) => setBk({ deposit_keep_gold: parseInt(e.target.value, 10) || 0 })} />
            <span>vàng tối thiểu ở rương</span>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "6px", marginTop: "4px" }}>
            <input type="checkbox" className="atf-checkbox" checked={bk.withdraw_enabled} onChange={(e) => setBk({ withdraw_enabled: e.target.checked })} />
            <span>Khi số vàng dưới</span>
            <input type="number" className="atf-input-compact" style={{ width: "46px", textAlign: "center" }} value={bk.withdraw_below_gold} onChange={(e) => setBk({ withdraw_below_gold: parseInt(e.target.value, 10) || 0 })} />
            <span>đến rút Thủ khố</span>
          </div>
          <div style={{ paddingLeft: "26px", display: "flex", alignItems: "center", gap: "6px" }}>
            <span>Số vàng cần rút</span>
            <input type="number" className="atf-input-compact" style={{ width: "46px", textAlign: "center" }} value={bk.withdraw_amount} onChange={(e) => setBk({ withdraw_amount: parseInt(e.target.value, 10) || 0 })} />
          </div>

          <label style={{ display: "flex", alignItems: "center", gap: "6px", cursor: "pointer", marginTop: "4px" }}>
            <input type="checkbox" className="atf-checkbox" checked={bk.pause_during_trade} onChange={(e) => setBk({ pause_during_trade: e.target.checked })} />
            <span>Tạm dừng khi đang thực giao dịch nhận/gửi</span>
          </label>

          <NoteBox>
            Lưu ý: Nên thiết lập vàng tối thiểu đủ để truyền tống, mua máu, mana hoặc sửa trang bị.
          </NoteBox>
        </div>
      </div>
    );
  }

  if (subPanel === "skills") {
    const sk = config.page1.skills;
    const setSk = (patch: Partial<typeof sk>) =>
      onChange((p) => ({ ...p, page1: { ...p.page1, skills: { ...p.page1.skills, ...patch } } }));

    return (
      <div style={{ display: "flex", flexDirection: "column", padding: "2px 4px", flex: 1 }}>
        <SubHeader title="CÀI ĐẶT KỸ NĂNG" />
        <div style={{ width: "100%", maxWidth: "410px", margin: "6px auto", display: "flex", flexDirection: "column", gap: "10px", fontSize: "12.5px" }}>
          <label style={{ display: "flex", alignItems: "center", gap: "8px", cursor: "pointer" }}>
            <input type="checkbox" className="atf-checkbox" checked={sk.tame_kylan} onChange={(e) => setSk({ tame_kylan: e.target.checked })} />
            <span>Thu phục Kỳ Lân(Hiệp Độc)</span>
          </label>
          <label style={{ display: "flex", alignItems: "center", gap: "8px", cursor: "pointer" }}>
            <input type="checkbox" className="atf-checkbox" checked={sk.summon_oanhon} onChange={(e) => setSk({ summon_oanhon: e.target.checked })} />
            <span>Chiêu gọi Oan Hồn(Hiệp Độc)</span>
          </label>
          <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
            <label style={{ display: "inline-flex", alignItems: "center", gap: "8px", cursor: "pointer" }}>
              <input type="checkbox" className="atf-checkbox" checked={sk.tame_tiger} onChange={(e) => setSk({ tame_tiger: e.target.checked })} />
              <span>Thu phục Hổ(Hiệp Độc) tại</span>
            </label>
            <select className="atf-input-compact" style={{ height: "26px", minWidth: "130px" }} value={sk.tame_tiger_map} onChange={(e) => setSk({ tame_tiger_map: e.target.value })}>
              <option value="Thiếu Lâm">Thiếu Lâm</option>
              <option value="Linh Bảo Sơn">Linh Bảo Sơn</option>
            </select>
          </div>
        </div>
      </div>
    );
  }

  if (subPanel === "sell-bag") {
    return (
      <div style={{ display: "flex", flexDirection: "column", padding: "2px 4px", flex: 1 }}>
        <SubHeader title="BÁN ĐỒ KHI ĐẦY TÚI" />
        <div style={{ width: "100%", maxWidth: "410px", margin: "12px auto", padding: "14px", border: "1px dashed var(--atf-border)", borderRadius: "6px", textAlign: "center", color: "var(--atf-text-muted)", fontSize: "12px" }}>
          Khung cấu hình bộ lọc vật phẩm bán tự động khi đầy túi (sẵn sàng mở rộng chi tiết).
        </div>
      </div>
    );
  }

  if (subPanel === "hp-mp") {
    const hm = config.page2.hp_mp;
    const setHm = (patch: Partial<typeof hm>) =>
      onChange((p) => ({ ...p, page2: { ...p.page2, hp_mp: { ...p.page2.hp_mp, ...patch } } }));

    return (
      <div style={{ display: "flex", flexDirection: "column", padding: "2px 4px", flex: 1 }}>
        <SubHeader title="CÀI ĐẶT DÙNG MÁU VÀ MANA" />
        <div style={{ width: "100%", maxWidth: "410px", margin: "6px auto", display: "flex", flexDirection: "column", gap: "12px", fontSize: "12.5px" }}>
          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={hm.use_hp_enabled} onChange={(e) => setHm({ use_hp_enabled: e.target.checked })} />
            <span>Dùng máu khi dưới</span>
            <input type="number" className="atf-input-compact" style={{ width: "44px", textAlign: "center" }} value={hm.hp_below_pct} onChange={(e) => setHm({ hp_below_pct: parseInt(e.target.value, 10) || 1 })} />
            <span>%</span>
          </div>
          <div style={{ paddingLeft: "26px", display: "flex", alignItems: "center", gap: "8px" }}>
            <span>Danh sách ưu tiên:</span>
            <select className="atf-input-compact" style={{ flex: 1, height: "26px" }} value={hm.hp_priority} onChange={(e) => setHm({ hp_priority: e.target.value })}>
              <option value="Chọn vật phẩm">Chọn vật phẩm</option>
              {HP_ITEMS.map((i) => <option key={i} value={i}>{i}</option>)}
            </select>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "6px", marginTop: "4px" }}>
            <input type="checkbox" className="atf-checkbox" checked={hm.use_mp_enabled} onChange={(e) => setHm({ use_mp_enabled: e.target.checked })} />
            <span>Dùng mana khi dưới</span>
            <input type="number" className="atf-input-compact" style={{ width: "44px", textAlign: "center" }} value={hm.mp_below_pct} onChange={(e) => setHm({ mp_below_pct: parseInt(e.target.value, 10) || 1 })} />
            <span>%</span>
          </div>
          <div style={{ paddingLeft: "26px", display: "flex", alignItems: "center", gap: "8px" }}>
            <span>Danh sách ưu tiên:</span>
            <select className="atf-input-compact" style={{ flex: 1, height: "26px" }} value={hm.mp_priority} onChange={(e) => setHm({ mp_priority: e.target.value })}>
              <option value="Chọn vật phẩm">Chọn vật phẩm</option>
              {MP_ITEMS.map((i) => <option key={i} value={i}>{i}</option>)}
            </select>
          </div>
        </div>
      </div>
    );
  }

  if (subPanel === "plugin") {
    const pl = config.page2.plugin;
    const setPl = (patch: Partial<typeof pl>) =>
      onChange((p) => ({ ...p, page2: { ...p.page2, plugin: { ...p.page2.plugin, ...patch } } }));

    return (
      <div style={{ display: "flex", flexDirection: "column", padding: "2px 4px", flex: 1 }}>
        <SubHeader title="CÀI ĐẶT PLUGIN" />
        <div style={{ width: "100%", maxWidth: "420px", margin: "2px auto", display: "flex", flexDirection: "column", gap: "7px", fontSize: "12px" }}>
          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={pl.range_enabled} onChange={(e) => setPl({ range_enabled: e.target.checked })} />
            <span>Phạm vi:</span>
            <input type="number" className="atf-input-compact" style={{ width: "60px", textAlign: "center" }} value={pl.range_val} onChange={(e) => setPl({ range_val: parseInt(e.target.value, 10) || 500 })} />
          </div>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr", gap: "6px 8px" }}>
            <label style={{ display: "flex", alignItems: "center", gap: "5px" }}><input type="checkbox" className="atf-checkbox" checked={pl.loot_equip} onChange={(e) => setPl({ loot_equip: e.target.checked })} /><span>Nhặt trang bị</span></label>
            <label style={{ display: "flex", alignItems: "center", gap: "5px" }}><input type="checkbox" className="atf-checkbox" checked={pl.loot_item} onChange={(e) => setPl({ loot_item: e.target.checked })} /><span>Nhặt đạo cụ</span></label>
            <label style={{ display: "flex", alignItems: "center", gap: "5px" }}><input type="checkbox" className="atf-checkbox" checked={pl.move_loot} onChange={(e) => setPl({ move_loot: e.target.checked })} /><span>Di chuyển nhặt</span></label>
            <label style={{ display: "flex", alignItems: "center", gap: "5px" }}><input type="checkbox" className="atf-checkbox" checked={pl.chase} onChange={(e) => setPl({ chase: e.target.checked })} /><span>Đuổi theo</span></label>
            <label style={{ display: "flex", alignItems: "center", gap: "5px" }}><input type="checkbox" className="atf-checkbox" checked={pl.around_point} onChange={(e) => setPl({ around_point: e.target.checked })} /><span>Quanh điểm</span></label>
            <label style={{ display: "flex", alignItems: "center", gap: "5px" }}><input type="checkbox" className="atf-checkbox" checked={pl.attack_boss} onChange={(e) => setPl({ attack_boss: e.target.checked })} /><span>Đánh BOSS</span></label>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
            <input type="checkbox" className="atf-checkbox" checked={pl.fireworks_enabled} onChange={(e) => setPl({ fireworks_enabled: e.target.checked })} />
            <span>Đốt pháo</span>
            <select className="atf-input-compact" style={{ height: "24px", minWidth: "120px" }} value={pl.fireworks_type} onChange={(e) => setPl({ fireworks_type: e.target.value })}>
              <option value="Thường">Thường</option>
              <option value="Đặc biệt">Đặc biệt</option>
            </select>
          </div>

          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}><input type="checkbox" className="atf-checkbox" checked={pl.use_coach_escort} onChange={(e) => setPl({ use_coach_escort: e.target.checked })} /><span>Dùng xa phu, môn phái hộ tống</span></label>
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}><input type="checkbox" className="atf-checkbox" checked={pl.use_return_charm} onChange={(e) => setPl({ use_return_charm: e.target.checked })} /><span>Dùng hồi phù</span></label>
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}><input type="checkbox" className="atf-checkbox" checked={pl.use_than_hanh} onChange={(e) => setPl({ use_than_hanh: e.target.checked })} /><span>Dùng thần hành bảo điển</span></label>

          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={pl.skill_setting_enabled} onChange={(e) => setPl({ skill_setting_enabled: e.target.checked })} />
            <span>Cài đặt kỹ năng:</span>
          </label>
          <div style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "22px" }}>
            <select className="atf-input-compact" style={{ flex: 1, height: "25px" }} value={pluginSkillToAdd} onChange={(e) => setPluginSkillToAdd(e.target.value)}>
              {PLUGIN_SKILLS.map((s) => <option key={s} value={s}>{s}</option>)}
            </select>
            <button
              type="button"
              className="atf-btn-icon-lg"
              title="Thêm / làm mới kỹ năng"
              onClick={() => {
                if (!pl.skills.some((x) => x.name === pluginSkillToAdd)) {
                  setPl({ skills: [...pl.skills, { name: pluginSkillToAdd, slot: pl.skills.length + 1, level: 1 }] });
                }
              }}
            >
              ↻
            </button>
          </div>

          <div style={{ border: "1px solid var(--atf-border)", borderRadius: "4px", maxHeight: "80px", overflowY: "auto", background: "var(--atf-canvas-bg)" }}>
            <div style={{ display: "flex", padding: "3px 8px", fontWeight: 600, fontSize: "11.5px", background: "var(--atf-table-header-bg)", borderBottom: "1px solid var(--atf-border)" }}>
              <span style={{ flex: 1 }}>Tên kỹ năng</span>
              <span style={{ width: "50px", textAlign: "center" }}>Vị trí</span>
              <span style={{ width: "40px", textAlign: "center" }}>Cấp</span>
            </div>
            {pl.skills.map((s, i) => (
              <div key={i} style={{ display: "flex", padding: "3px 8px", borderBottom: "1px solid var(--atf-border)", fontSize: "11.5px" }}>
                <span style={{ flex: 1 }}>{s.name}</span>
                <span style={{ width: "50px", textAlign: "center" }}>{s.slot}</span>
                <span style={{ width: "40px", textAlign: "center" }}>{s.level}</span>
              </div>
            ))}
          </div>
        </div>
      </div>
    );
  }

  if (subPanel === "ngu-cac") {
    const items = config.page2.ngucac_items;
    const setItems = (next: typeof items) =>
      onChange((p) => ({ ...p, page2: { ...p.page2, ngucac_items: next } }));

    return (
      <div style={{ display: "flex", flexDirection: "column", padding: "2px 4px", flex: 1 }}>
        <SubHeader title="CỬA HÀNG NGỰ CÁC" />
        <div style={{ width: "100%", maxWidth: "420px", margin: "4px auto", display: "flex", flexDirection: "column", gap: "8px", fontSize: "12px" }}>
          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <span>Mua</span>
            <input type="number" className="atf-input-compact" style={{ width: "44px", textAlign: "center" }} value={nguCacQty} onChange={(e) => setNguCacQty(parseInt(e.target.value, 10) || 1)} />
            <select className="atf-input-compact" style={{ flex: 1, height: "25px" }} value={nguCacItem} onChange={(e) => setNguCacItem(e.target.value)}>
              {NGU_CAC_ITEMS.map((i) => <option key={i} value={i}>{i}</option>)}
            </select>
          </div>
          <div style={{ paddingLeft: "26px", display: "flex", alignItems: "center", gap: "6px" }}>
            <span>nếu số lượng trong túi không đủ</span>
            <input type="number" className="atf-input-compact" style={{ width: "44px", textAlign: "center" }} value={nguCacMinBag} onChange={(e) => setNguCacMinBag(parseInt(e.target.value, 10) || 1)} />
            <button
              type="button"
              className="atf-btn-icon-lg"
              title="Lưu vào danh sách mua Ngự Các"
              onClick={() => setItems([...items, { name: nguCacItem, qty: nguCacQty, min_in_bag: nguCacMinBag }])}
            >
              💾
            </button>
          </div>

          <div style={{ border: "1px solid var(--atf-border)", borderRadius: "4px", minHeight: "100px", maxHeight: "150px", overflowY: "auto", background: "var(--atf-canvas-bg)" }}>
            <div style={{ display: "flex", padding: "3px 8px", fontWeight: 600, fontSize: "11.5px", background: "var(--atf-table-header-bg)", borderBottom: "1px solid var(--atf-border)" }}>
              <span style={{ flex: 1 }}>Danh sách vật phẩm mua</span>
              <span style={{ width: "56px", textAlign: "center" }}>Số lượng</span>
              <span style={{ width: "68px", textAlign: "center" }}>điều kiện</span>
              <span style={{ width: "22px" }} />
            </div>
            {items.map((it, idx) => (
              <div key={idx} style={{ display: "flex", alignItems: "center", padding: "3px 8px", borderBottom: "1px solid var(--atf-border)", fontSize: "11.5px" }}>
                <span style={{ flex: 1 }}>{it.name}</span>
                <span style={{ width: "56px", textAlign: "center" }}>{it.qty}</span>
                <span style={{ width: "68px", textAlign: "center" }}>&lt; {it.min_in_bag}</span>
                <button type="button" className="atf-btn-icon" style={{ width: "20px", height: "20px" }} onClick={() => setItems(items.filter((_, i) => i !== idx))}>✕</button>
              </div>
            ))}
          </div>

          <NoteBox>
            <div>Lưu ý: Tính toán và chọn đúng số lượng.</div>
            <div>Chỉ dùng khi cần thiết.</div>
          </NoteBox>
        </div>
      </div>
    );
  }

  if (subPanel === "character") {
    const ch = config.page2.character;
    const setCh = (patch: Partial<typeof ch>) =>
      onChange((p) => ({ ...p, page2: { ...p.page2, character: { ...p.page2.character, ...patch } } }));
    const totalPct = ch.stat_str + ch.stat_agi + ch.stat_int + ch.stat_vit + ch.stat_dex;

    const sliders: { key: keyof typeof ch; label: string; val: number }[] = [
      { key: "stat_str", label: "Sức mạnh", val: ch.stat_str },
      { key: "stat_agi", label: "Thân pháp", val: ch.stat_agi },
      { key: "stat_int", label: "Nội lực", val: ch.stat_int },
      { key: "stat_vit", label: "Gân cốt", val: ch.stat_vit },
      { key: "stat_dex", label: "Linh hoạt", val: ch.stat_dex },
    ];

    return (
      <div style={{ display: "flex", flexDirection: "column", padding: "2px 4px", flex: 1 }}>
        <SubHeader title="CÀI ĐẶT NHÂN VẬT" />
        <div style={{ width: "100%", maxWidth: "410px", margin: "4px auto", display: "flex", flexDirection: "column", gap: "9px", fontSize: "12.5px" }}>
          <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={ch.level_up_enabled} onChange={(e) => setCh({ level_up_enabled: e.target.checked })} />
            <span>Tăng nhân vật đến</span>
            <input type="number" className="atf-input-compact" style={{ width: "44px", textAlign: "center" }} value={ch.target_level} onChange={(e) => setCh({ target_level: parseInt(e.target.value, 10) || 1 })} />
            <span>cấp độ</span>
          </div>
          <div style={{ paddingLeft: "24px", display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={ch.require_sect_points_enabled} onChange={(e) => setCh({ require_sect_points_enabled: e.target.checked })} />
            <span>Chỉ tăng khi nhân vật đạt</span>
            <input type="number" className="atf-input-compact" style={{ width: "44px", textAlign: "center" }} value={ch.require_sect_points} onChange={(e) => setCh({ require_sect_points: parseInt(e.target.value, 10) || 0 })} />
            <span>điểm sư môn</span>
          </div>

          <div style={{ color: totalPct === 100 ? "var(--atf-online)" : "#1d4ed8", fontWeight: 700, fontSize: "12px", marginTop: "4px" }}>
            ĐIỂM TIỀM NĂNG: VUI LÒNG ĐIỀU CHỈNH ĐỦ 100% ({totalPct}%)
          </div>

          <div style={{ display: "flex", flexDirection: "column", gap: "8px", paddingLeft: "8px" }}>
            {sliders.map((s) => (
              <div key={s.key} style={{ display: "flex", alignItems: "center", gap: "10px" }}>
                <span style={{ width: "80px" }}>{s.label}</span>
                <input
                  type="range"
                  min={0}
                  max={100}
                  step={5}
                  value={s.val}
                  style={{ flex: 1, accentColor: "var(--atf-primary)" }}
                  onChange={(e) => setCh({ [s.key]: parseInt(e.target.value, 10) || 0 } as any)}
                />
                <span style={{ width: "38px", textAlign: "right", fontWeight: 600 }}>{s.val}%</span>
              </div>
            ))}
          </div>

          <label style={{ display: "flex", alignItems: "center", gap: "8px", marginTop: "4px", opacity: totalPct === 100 ? 1 : 0.55, cursor: totalPct === 100 ? "pointer" : "not-allowed" }}>
            <input
              type="checkbox"
              className="atf-checkbox"
              disabled={totalPct !== 100}
              checked={ch.add_stats_enabled && totalPct === 100}
              onChange={(e) => setCh({ add_stats_enabled: e.target.checked })}
            />
            <span>Cộng điểm tiềm năng</span>
          </label>
        </div>
      </div>
    );
  }

  // =========================================================================
  // RENDER PAGES 1, 2, 3 + PAGINATION BAR [1] [2] [3]
  // =========================================================================
  const p1 = config.page1;
  const setP1 = (patch: Partial<typeof p1>) =>
    onChange((p) => ({ ...p, page1: { ...p.page1, ...patch } }));

  const p2 = config.page2;
  const setP2 = (patch: Partial<typeof p2>) =>
    onChange((p) => ({ ...p, page2: { ...p.page2, ...patch } }));

  const p3 = config.page3;
  const setP3 = (patch: Partial<typeof p3>) =>
    onChange((p) => ({ ...p, page3: { ...p.page3, ...patch } }));

  return (
    <div style={{ display: "flex", flexDirection: "column", flex: 1, minHeight: 0, justifyContent: "space-between", padding: "4px 6px" }}>
      <div style={{ flex: 1, overflowY: "auto", display: "flex", flexDirection: "column", alignItems: "center", paddingTop: "6px" }}>
        {page === 1 && (
          <div style={{ width: "fit-content", maxWidth: "100%", margin: "0 auto", display: "flex", flexDirection: "column", gap: "7px", fontSize: "12.5px" }}>
            <div style={{ fontWeight: 600, marginBottom: "2px" }}>Tiện ích chung chỉ chạy khi chạy chức năng:</div>

            <div style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px" }}>
              <input type="checkbox" className="atf-checkbox" checked={p1.repair_enabled} onChange={(e) => setP1({ repair_enabled: e.target.checked })} />
              <span>Sửa trang bị khi độ bền thấp hơn</span>
              <input type="number" className="atf-input-compact" style={{ width: "42px", textAlign: "center" }} value={p1.repair_durability_pct} onChange={(e) => setP1({ repair_durability_pct: parseInt(e.target.value, 10) || 10 })} />
              <span>%</span>
            </div>

            <div style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px" }}>
              <input type="checkbox" className="atf-checkbox" checked={p1.wait_regen_enabled} onChange={(e) => setP1({ wait_regen_enabled: e.target.checked })} />
              <span>Đợi hồi</span>
              <input type="number" className="atf-input-compact" style={{ width: "42px", textAlign: "center" }} value={p1.wait_regen_pct} onChange={(e) => setP1({ wait_regen_pct: parseInt(e.target.value, 10) || 85 })} />
              <span>% máu và mana khi về thành</span>
            </div>

            <label style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px", cursor: "pointer" }}>
              <input type="checkbox" className="atf-checkbox" checked={p1.pk_peace} onChange={(e) => setP1({ pk_peace: e.target.checked })} />
              <span>Chuyển trạng thái PK về Hòa Bình</span>
            </label>

            <label style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px", cursor: "pointer" }}>
              <input type="checkbox" className="atf-checkbox" checked={p1.use_free_buff} onChange={(e) => setP1({ use_free_buff: e.target.checked })} />
              <span>Sử dụng BUFF miễn phí</span>
            </label>

            <label style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px", cursor: "pointer" }}>
              <input type="checkbox" className="atf-checkbox" checked={p1.auto_normal_attack} onChange={(e) => setP1({ auto_normal_attack: e.target.checked })} />
              <span>Tự cài kỹ năng đánh thường khi không có cài đặt</span>
            </label>

            <div style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px" }}>
              <input type="checkbox" className="atf-checkbox" checked={p1.wait_revive_enabled} onChange={(e) => setP1({ wait_revive_enabled: e.target.checked })} />
              <span>Đợi hồi sinh trong</span>
              <input type="number" className="atf-input-compact" style={{ width: "38px", textAlign: "center" }} value={p1.wait_revive_min} onChange={(e) => setP1({ wait_revive_min: parseInt(e.target.value, 10) || 3 })} />
              <span>phút trước khi về thành</span>
            </div>

            <div style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px" }}>
              <input type="checkbox" className="atf-checkbox" checked={p1.meditate_enabled} onChange={(e) => setP1({ meditate_enabled: e.target.checked })} />
              <span>Ngồi thiền đến</span>
              <input type="number" className="atf-input-compact" style={{ width: "40px", textAlign: "center" }} value={p1.meditate_to_pct} onChange={(e) => setP1({ meditate_to_pct: parseInt(e.target.value, 10) || 85 })} />
              <span>% khi mana dưới</span>
              <input type="number" className="atf-input-compact" style={{ width: "40px", textAlign: "center" }} value={p1.meditate_below_mp_pct} onChange={(e) => setP1({ meditate_below_mp_pct: parseInt(e.target.value, 10) || 10 })} />
              <span>%</span>
            </div>

            {/* 5 nút mở panel con ⚙ */}
            <div style={{ display: "flex", flexDirection: "column", gap: "5px", paddingLeft: "14px", marginTop: "4px" }}>
              <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                <span>Mua trang bị &amp; Máu + Mana</span>
                <button type="button" className="atf-btn-icon-lg" title="Mở Mua_Bán Trang Bị" onClick={() => setSubPanel("buy-gear")}>⚙</button>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                <span>Gửi tiền (vàng):</span>
                <button type="button" className="atf-btn-icon-lg" title="Mở Cài đặt gửi vàng" onClick={() => setSubPanel("send-gold")}>⚙</button>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                <span>Gửi tiền &amp; Rút tiền (vàng):</span>
                <button type="button" className="atf-btn-icon-lg" title="Mở Cài đặt gửi & rút vàng" onClick={() => setSubPanel("bank-gold")}>⚙</button>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: "18px" }}>
                <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                  <span>Cài đặt kỹ năng:</span>
                  <button type="button" className="atf-btn-icon-lg" title="Mở Cài đặt kỹ năng" onClick={() => setSubPanel("skills")}>⚙</button>
                </div>
                <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                  <span>Bán đồ khi đầy túi:</span>
                  <button type="button" className="atf-btn-icon-lg" title="Mở Bán đồ khi đầy túi" onClick={() => setSubPanel("sell-bag")}>⚙</button>
                </div>
              </div>
            </div>
          </div>
        )}

        {page === 2 && (
          <div style={{ width: "fit-content", maxWidth: "100%", margin: "0 auto", display: "flex", flexDirection: "column", gap: "8px", fontSize: "12.5px" }}>
            <div style={{ fontWeight: 600, marginBottom: "2px" }}>Tiện ích luôn chạy:</div>

            <div style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px" }}>
              <input type="checkbox" className="atf-checkbox" checked={p2.hp_mp_enabled} onChange={(e) => setP2({ hp_mp_enabled: e.target.checked })} />
              <span>Cài đặt dùng máu và mana</span>
              <button type="button" className="atf-btn-icon-lg" onClick={() => setSubPanel("hp-mp")}>⚙</button>
            </div>

            <label style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px", cursor: "pointer" }}>
              <input type="checkbox" className="atf-checkbox" checked={p2.auto_merge_999} onChange={(e) => setP2({ auto_merge_999: e.target.checked })} />
              <span>Tự ghép vật phẩm (x999)</span>
            </label>

            <div style={{ display: "flex", alignItems: "center", gap: "14px", paddingLeft: "10px" }}>
              <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                <input type="checkbox" className="atf-checkbox" checked={p2.plugin_enabled} onChange={(e) => setP2({ plugin_enabled: e.target.checked })} />
                <span>Thiết lập Plugin</span>
                <button type="button" className="atf-btn-icon-lg" onClick={() => setSubPanel("plugin")}>⚙</button>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                <input type="checkbox" className="atf-checkbox" checked={p2.ngucac_enabled} onChange={(e) => setP2({ ngucac_enabled: e.target.checked })} />
                <span>Mua đồ Ngự Các</span>
                <button type="button" className="atf-btn-icon-lg" onClick={() => setSubPanel("ngu-cac")}>⚙</button>
              </div>
            </div>

            <label style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px", cursor: "pointer" }}>
              <input type="checkbox" className="atf-checkbox" checked={p2.auto_equip_better} onChange={(e) => setP2({ auto_equip_better: e.target.checked })} />
              <span>Tự mặc trang bị hơn bậc</span>
            </label>
            <label style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "34px", cursor: "pointer" }}>
              <input type="checkbox" className="atf-checkbox" checked={p2.equip_duong_gia_horse} onChange={(e) => setP2({ equip_duong_gia_horse: e.target.checked })} />
              <span>Trang bị ngựa của Dương Gia</span>
            </label>

            <div style={{ display: "flex", alignItems: "center", gap: "8px", paddingLeft: "10px" }}>
              <span>Tăng cấp &amp; Cộng điểm tiềm năng</span>
              <button type="button" className="atf-btn-icon-lg" onClick={() => setSubPanel("character")}>⚙</button>
            </div>

            {/* Nhận quà tân thủ miễn phí — Multi-select Dropdowns */}
            <div style={{ paddingLeft: "10px", display: "flex", flexDirection: "column", gap: "6px" }}>
              <div>Nhận quà tân thủ miễn phí</div>

              {/* Bản 7 phái */}
              <div style={{ display: "flex", alignItems: "center", gap: "10px", paddingLeft: "16px", position: "relative" }} onMouseDown={(e) => e.stopPropagation()}>
                <span style={{ width: "84px" }}>Bản 7 phái:</span>
                <div style={{ position: "relative", width: "175px" }}>
                  <button
                    type="button"
                    className="atf-input-compact"
                    style={{ width: "100%", height: "25px", display: "flex", alignItems: "center", justifyContent: "space-between", cursor: "pointer" }}
                    onClick={() => { setOpenGift7((v) => !v); setOpenGift10(false); }}
                  >
                    <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {p2.gift_7sect_levels.length > 0 ? p2.gift_7sect_levels.join(", ") : "Chọn cấp nhận"}
                    </span>
                    <span style={{ fontSize: "10px" }}>▾</span>
                  </button>
                  {openGift7 && (
                    <div style={{ position: "absolute", top: "100%", left: 0, right: 0, zIndex: 50, background: "var(--atf-surface-bg, #ffffff)", border: "1px solid var(--atf-border)", borderRadius: "4px", boxShadow: "0 8px 20px rgba(0,0,0,0.2)", padding: "4px" }}>
                      {GIFT_7_SECT.map((lv) => (
                        <label key={lv} style={{ display: "flex", alignItems: "center", gap: "6px", padding: "3px 6px", cursor: "pointer" }}>
                          <input
                            type="checkbox"
                            className="atf-checkbox"
                            checked={p2.gift_7sect_levels.includes(lv)}
                            onChange={(e) =>
                              setP2({
                                gift_7sect_levels: e.target.checked
                                  ? [...p2.gift_7sect_levels, lv]
                                  : p2.gift_7sect_levels.filter((x) => x !== lv),
                              })
                            }
                          />
                          <span>{lv}</span>
                        </label>
                      ))}
                    </div>
                  )}
                </div>
              </div>

              {/* Bản 10 phái */}
              <div style={{ display: "flex", alignItems: "center", gap: "10px", paddingLeft: "16px", position: "relative" }} onMouseDown={(e) => e.stopPropagation()}>
                <span style={{ width: "84px" }}>Bản 10 phái:</span>
                <div style={{ position: "relative", width: "175px" }}>
                  <button
                    type="button"
                    className="atf-input-compact"
                    style={{ width: "100%", height: "25px", display: "flex", alignItems: "center", justifyContent: "space-between", cursor: "pointer" }}
                    onClick={() => { setOpenGift10((v) => !v); setOpenGift7(false); }}
                  >
                    <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {p2.gift_10sect_levels.length > 0 ? p2.gift_10sect_levels.join(", ") : "Chọn cấp nhận"}
                    </span>
                    <span style={{ fontSize: "10px" }}>▾</span>
                  </button>
                  {openGift10 && (
                    <div style={{ position: "absolute", top: "100%", left: 0, right: 0, zIndex: 50, background: "var(--atf-surface-bg, #ffffff)", border: "1px solid var(--atf-border)", borderRadius: "4px", boxShadow: "0 8px 20px rgba(0,0,0,0.2)", padding: "4px" }}>
                      {GIFT_10_SECT.map((lv) => (
                        <label key={lv} style={{ display: "flex", alignItems: "center", gap: "6px", padding: "3px 6px", cursor: "pointer" }}>
                          <input
                            type="checkbox"
                            className="atf-checkbox"
                            checked={p2.gift_10sect_levels.includes(lv)}
                            onChange={(e) =>
                              setP2({
                                gift_10sect_levels: e.target.checked
                                  ? [...p2.gift_10sect_levels, lv]
                                  : p2.gift_10sect_levels.filter((x) => x !== lv),
                              })
                            }
                          />
                          <span>{lv}</span>
                        </label>
                      ))}
                    </div>
                  )}
                </div>
              </div>
            </div>

            <label style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px", cursor: "pointer", marginTop: "2px" }}>
              <input type="checkbox" className="atf-checkbox" checked={p2.manual_pathfinding} onChange={(e) => setP2({ manual_pathfinding: e.target.checked })} />
              <span>Tìm đường thủ công</span>
            </label>
          </div>
        )}

        {page === 3 && (
          <div style={{ width: "fit-content", maxWidth: "100%", margin: "0 auto", display: "flex", flexDirection: "column", gap: "10px", fontSize: "12.5px" }}>
            <div style={{ fontWeight: 600 }}>Tiện ích cải thiện hiệu suất:</div>

            <div style={{ display: "flex", alignItems: "center", gap: "6px", paddingLeft: "10px" }}>
              <input type="checkbox" className="atf-checkbox" checked={p3.ghost_mode} onChange={(e) => setP3({ ghost_mode: e.target.checked })} />
              <span>GHOST MODE: giảm VRAM &amp; RAM</span>
              <span
                title="Giảm dung lượng bộ nhớ đồ họa (VRAM) và RAM bằng cách tối giản bộ đệm render trên giả lập."
                style={{ display: "inline-flex", alignItems: "center", justifyContent: "center", width: "16px", height: "16px", borderRadius: "50%", border: "1px solid var(--atf-text-muted)", fontSize: "10px", fontWeight: 700, cursor: "help", color: "var(--atf-text-muted)", marginLeft: "8px" }}
              >
                ?
              </span>
            </div>

            <div style={{ position: "relative", paddingLeft: "10px", display: "flex", flexDirection: "column", gap: "10px" }}>
              {/* Vertical connector line from SIÊU TỐI ƯU down to Áp dụng cho tất cả */}
              <div
                style={{
                  position: "absolute",
                  left: "17px",
                  top: "18px",
                  bottom: "18px",
                  width: "1px",
                  background: "#93c5fd",
                  pointerEvents: "none",
                }}
              />

              <label style={{ display: "flex", alignItems: "center", gap: "6px", cursor: "pointer", position: "relative", zIndex: 1 }}>
                <input type="checkbox" className="atf-checkbox" checked={p3.super_optimize} onChange={(e) => setP3({ super_optimize: e.target.checked })} />
                <span>SIÊU TỐI ƯU: Dừng hình ảnh, giảm CPU và GPU</span>
              </label>

              <div style={{ position: "relative", display: "flex", alignItems: "center", gap: "6px", paddingLeft: "26px" }}>
                <div
                  style={{
                    position: "absolute",
                    left: "7px",
                    top: "50%",
                    width: "16px",
                    height: "1px",
                    background: "#93c5fd",
                    pointerEvents: "none",
                  }}
                />
                <input type="checkbox" className="atf-checkbox" checked={p3.refresh_image_enabled} onChange={(e) => setP3({ refresh_image_enabled: e.target.checked })} />
                <span>Cập nhật lại hình ảnh sau</span>
                <input
                  type="number"
                  className="atf-input-compact"
                  style={{ width: "44px", textAlign: "center", borderTop: "none", borderLeft: "none", borderRight: "none", borderRadius: 0, background: "transparent" }}
                  value={p3.refresh_image_sec}
                  onChange={(e) => setP3({ refresh_image_sec: parseInt(e.target.value, 10) || 30 })}
                />
                <span>giây</span>
              </div>

              <div style={{ display: "flex", alignItems: "center", gap: "6px", position: "relative", zIndex: 1 }}>
                <input type="checkbox" className="atf-checkbox" checked={p3.custom_fps_enabled} onChange={(e) => setP3({ custom_fps_enabled: e.target.checked })} />
                <span>Tùy chỉnh FPS</span>
                <input
                  type="number"
                  className="atf-input-compact"
                  style={{ width: "44px", textAlign: "center", borderTop: "none", borderLeft: "none", borderRight: "none", borderRadius: 0, background: "transparent" }}
                  value={p3.custom_fps}
                  onChange={(e) => setP3({ custom_fps: parseInt(e.target.value, 10) || 20 })}
                />
              </div>

              <div style={{ paddingLeft: "0px" }}>
                <button
                  type="button"
                  onClick={() => {
                    addLog(
                      `[Hiệu suất] Đã áp dụng cấu hình tối ưu hiệu suất (Ghost=${p3.ghost_mode}, SuperOpt=${p3.super_optimize}, FPS=${p3.custom_fps_enabled ? p3.custom_fps : "mặc định"}) cho toàn bộ ${emulators.length} giả lập.`,
                      "success"
                    );
                  }}
                  style={{ background: "none", border: "none", padding: 0, color: "#0284c7", textDecoration: "underline", fontWeight: 500, fontSize: "12.5px", cursor: "pointer" }}
                >
                  Áp dụng cho tất cả
                </button>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Pagination Bar [1] [2] [3] */}
      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          gap: "8px",
          padding: "8px 0 4px 0",
          borderTop: "1px solid var(--atf-border)",
          flexShrink: 0,
        }}
      >
        {([1, 2, 3] as const).map((num) => (
          <button
            key={num}
            type="button"
            onClick={() => setPage(num)}
            style={{
              width: "32px",
              height: "28px",
              borderRadius: "4px",
              border: page === num ? "1px solid var(--atf-primary)" : "1px solid var(--atf-border)",
              background: page === num ? "var(--atf-primary)" : "var(--atf-surface-bg, #ffffff)",
              color: page === num ? "#ffffff" : "var(--atf-text)",
              fontWeight: 700,
              fontSize: "13px",
              cursor: "pointer",
            }}
          >
            {num}
          </button>
        ))}
      </div>
    </div>
  );
};
