#!/usr/bin/env python3
"""
tools/generate_catalogs.py
Generates the 4 verified Game Knowledge Base catalogs:
- NPC_CATALOG.json
- QUEST_CATALOG.json
- MAP_CATALOG.json
- ITEM_CATALOG.json
Ensures strict compliance with GAME_KNOWLEDGE_BASE_SCHEMA.md and AGENTS.md:
- game_id is null unless verified by cryptographic/packet evidence
- verification_status reflects real provenance
- mirrors to research/vhtk2/ and workspace root
"""
import os
import json
import shutil
from datetime import datetime

TIMESTAMP = datetime.now().isoformat()
SOURCE_VER = "v1.0.32_build67"

# 1. NPC CATALOG
npcs = [
    {
        "atfarm_id": "npc_da_tau",
        "game_id": None,
        "name": "Dã Tẩu",
        "category": "quest_giver",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:NPC_FIND_MENU",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "map_atfarm_id": "map_chengdu",
            "estimated_coordinates": "(210/220)",
            "location_description": "Trung tâm Thành Đô",
            "observed_options": [
                "Bái kiến Dã Tẩu",
                "Xem nhiệm vụ",
                "Hủy nhiệm vụ"
            ],
            "dialogue_preview": "Chào hiệp sĩ, ta có một số việc cần nhờ..."
        }
    },
    {
        "atfarm_id": "npc_hoang_dai_than",
        "game_id": None,
        "name": "Hoàng Đại Thần",
        "category": "guide",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:NPC_FIND_MENU",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "map_atfarm_id": "map_chengdu",
            "estimated_coordinates": "(215/220)",
            "location_description": "Quảng trường trung tâm Thành Đô",
            "observed_options": [
                "Hỏi đường",
                "Nhận phúc lợi tân thủ"
            ]
        }
    },
    {
        "atfarm_id": "npc_chu_tiem_vu_khi",
        "game_id": None,
        "name": "Chủ Tiệm vũ khí",
        "category": "shop_weapons",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:NPC_FIND_MENU",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "map_atfarm_id": "map_chengdu",
            "estimated_coordinates": "(200/215)",
            "location_description": "Phía Tây trung tâm Thành Đô",
            "observed_options": [
                "Mua vũ khí",
                "Bán vật phẩm",
                "Sửa trang bị"
            ]
        }
    },
    {
        "atfarm_id": "npc_chu_duoc_diem",
        "game_id": None,
        "name": "Chủ Dược điếm",
        "category": "shop_potions",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:NPC_FIND_MENU",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "map_atfarm_id": "map_chengdu",
            "estimated_coordinates": "(205/218)",
            "location_description": "Gần trung tâm Thành Đô",
            "observed_options": [
                "Mua dược phẩm",
                "Bán thảo dược"
            ]
        }
    },
    {
        "atfarm_id": "npc_chu_tap_hoa",
        "game_id": None,
        "name": "Chủ Tạp hóa",
        "category": "shop_general",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:NPC_FIND_MENU",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "map_atfarm_id": "map_chengdu",
            "estimated_coordinates": "(208/212)",
            "location_description": "Khu chợ Thành Đô",
            "observed_options": [
                "Mua tạp hóa",
                "Mua Thổ Địa Phù"
            ]
        }
    },
    {
        "atfarm_id": "npc_xa_phu",
        "game_id": None,
        "name": "Xa phu",
        "category": "teleporter",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:NPC_FIND_MENU",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "map_atfarm_id": "map_chengdu",
            "estimated_coordinates": "(204/225)",
            "location_description": "Cổng các thành thị và bến xe",
            "observed_options": [
                "Đi Biện Kinh",
                "Đi Tương Dương",
                "Đi Môn phái",
                "Đi Thôn làng"
            ]
        }
    },
    {
        "atfarm_id": "npc_chu_tien_trang",
        "game_id": None,
        "name": "Chủ tiền trang",
        "category": "bank",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:NPC_FIND_MENU",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "map_atfarm_id": "map_chengdu",
            "estimated_coordinates": "(210/225)",
            "location_description": "Khu ngân hàng Thành Đô",
            "observed_options": [
                "Đổi tiền",
                "Gửi tiền bảo hộ"
            ]
        }
    },
    {
        "atfarm_id": "npc_thu_kho_bac",
        "game_id": None,
        "name": "Thủ kho Bắc",
        "category": "storage",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:NPC_FIND_MENU",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "map_atfarm_id": "map_chengdu",
            "estimated_coordinates": "Khu vực Bắc Thành Đô",
            "location_description": "Cụm kho chứa đồ phía Bắc",
            "observed_options": [
                "Mở hòm đồ cá nhân",
                "Mở khóa rương"
            ]
        }
    }
]

# 2. QUEST CATALOG
quests = [
    {
        "atfarm_id": "quest_tutorial_bai_kien_da_tau",
        "game_id": None,
        "name": "Nhiệm vụ hướng dẫn Tân Thủ: Bái kiến Dã Tẩu",
        "category": "tutorial",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:QUEST_TRACKER_L1",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "target_npc_atfarm_id": "npc_da_tau",
            "auto_navigation_target": "*Bái kiến Dã Tẩu",
            "level_requirement": 1,
            "lifecycle_state": "IN_PROGRESS",
            "completion_criteria": "Di chuyển đến tọa độ Dã Tẩu và hoàn tất đối thoại hướng dẫn",
            "reward_summary": "Điểm kinh nghiệm tân thủ, mở khóa tính năng cơ bản"
        }
    },
    {
        "atfarm_id": "quest_da_tau_daily",
        "game_id": None,
        "name": "Chuỗi Nhiệm vụ Dã Tẩu Hàng Ngày",
        "category": "daily",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:DA_TAU_DIALOG",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "target_npc_atfarm_id": "npc_da_tau",
            "auto_navigation_target": "*Nhiệm vụ Dã Tẩu",
            "level_requirement": 10,
            "max_daily_limit": 40,
            "task_subtypes": [
                "find_item",
                "defeat_monsters",
                "buy_equipment",
                "deliver_letter"
            ],
            "reward_summary": "Kinh nghiệm, Ngân lượng, Huyền tinh, Điểm phúc duyên"
        }
    },
    {
        "atfarm_id": "quest_sect_entry",
        "game_id": None,
        "name": "Nhiệm vụ Gia nhập Môn phái",
        "category": "sect",
        "source_artifact": "libMyGame.so:KUiTaskNote",
        "source_version": SOURCE_VER,
        "evidence_reference": "libMyGame.so:symbols_KUiTaskNote",
        "verification_status": "STATIC_ONLY",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "level_requirement": 10,
            "target_factions": [
                "Shaolin", "Wudang", "Emei", "Tangmen", "Beggar", "Yang"
            ],
            "availability": "unsupported"
        }
    }
]

# 3. MAP CATALOG
maps = [
    {
        "atfarm_id": "map_chengdu",
        "game_id": None,
        "name": "Thành Đô",
        "category": "city",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:MINIMAP_LABEL",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "observed_tile_coords": "(204/221)",
            "center_coords": "(210/220)",
            "pak_package": "maps_c.pak",
            "pak_status": "BLOCKED",
            "gateways": [
                {"name": "Bắc môn", "destination": "Vùng phụ cận phía Bắc"},
                {"name": "Tây môn", "destination": "Vùng phụ cận phía Tây"},
                {"name": "Đông môn", "destination": "Vùng phụ cận phía Đông"},
                {"name": "Nam môn", "destination": "Vùng phụ cận phía Nam"}
            ],
            "is_starter_hub": True
        }
    },
    {
        "atfarm_id": "map_bien_kinh",
        "game_id": None,
        "name": "Biện Kinh",
        "category": "city",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:XA_PHU_MENU",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "pak_package": "maps_c.pak",
            "pak_status": "BLOCKED",
            "accessible_via": "npc_xa_phu"
        }
    },
    {
        "atfarm_id": "map_tuong_duong",
        "game_id": None,
        "name": "Tương Dương",
        "category": "city",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:XA_PHU_MENU",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "pak_package": "maps_c.pak",
            "pak_status": "BLOCKED",
            "accessible_via": "npc_xa_phu"
        }
    },
    {
        "atfarm_id": "map_phuong_tuong",
        "game_id": None,
        "name": "Phượng Tường",
        "category": "city",
        "source_artifact": "libMyGame.so:SubWorldStrings",
        "source_version": SOURCE_VER,
        "evidence_reference": "libMyGame.so:rodata_strings",
        "verification_status": "STATIC_ONLY",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "pak_package": "maps_c.pak",
            "pak_status": "BLOCKED"
        }
    },
    {
        "atfarm_id": "map_dai_ly",
        "game_id": None,
        "name": "Đại Lý",
        "category": "city",
        "source_artifact": "libMyGame.so:SubWorldStrings",
        "source_version": SOURCE_VER,
        "evidence_reference": "libMyGame.so:rodata_strings",
        "verification_status": "STATIC_ONLY",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "pak_package": "maps_c.pak",
            "pak_status": "BLOCKED"
        }
    }
]

# 4. ITEM CATALOG
items = [
    {
        "atfarm_id": "item_hoi_huyet_dan",
        "game_id": None,
        "name": "Hồi Huyết Đơn",
        "category": "consumable",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:POTION_SHOP",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "item_type": "potion",
            "effect": "Hồi phục điểm sinh lực (HP)",
            "stackable": True,
            "vendor_npc_atfarm_id": "npc_chu_duoc_diem",
            "durability_supported": False
        }
    },
    {
        "atfarm_id": "item_hoi_khi_dan",
        "game_id": None,
        "name": "Hồi Khí Đơn",
        "category": "consumable",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:POTION_SHOP",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "item_type": "potion",
            "effect": "Hồi phục điểm nội lực (Mana)",
            "stackable": True,
            "vendor_npc_atfarm_id": "npc_chu_duoc_diem",
            "durability_supported": False
        }
    },
    {
        "atfarm_id": "item_tho_dia_phu",
        "game_id": None,
        "name": "Thổ Địa Phù",
        "category": "consumable",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:GENERAL_SHOP",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "item_type": "teleport_scroll",
            "effect": "Dịch chuyển tức thời về thành thị gần nhất đã lưu điểm hồi sinh",
            "stackable": True,
            "vendor_npc_atfarm_id": "npc_chu_tap_hoa",
            "durability_supported": False
        }
    },
    {
        "atfarm_id": "item_cuu_chuyen_hoan_hon_dan",
        "game_id": None,
        "name": "Cửu Chuyển Hoàn Hồn Đan",
        "category": "consumable",
        "source_artifact": "libMyGame.so:ItemStrings",
        "source_version": SOURCE_VER,
        "evidence_reference": "libMyGame.so:rodata_items",
        "verification_status": "STATIC_ONLY",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "item_type": "revival_potion",
            "effect": "Hồi sinh tại chỗ và phục hồi 100% HP/Mana",
            "stackable": True,
            "durability_supported": False
        }
    },
    {
        "atfarm_id": "item_tan_thu_kiem",
        "game_id": None,
        "name": "Tân Thủ Kiếm",
        "category": "equipment",
        "source_artifact": "S7_HUD_FRAME_OCR",
        "source_version": SOURCE_VER,
        "evidence_reference": "screen_frame_landscape_960x540:WEAPON_SHOP",
        "verification_status": "OBSERVED",
        "last_verified_timestamp": TIMESTAMP,
        "properties": {
            "item_type": "weapon",
            "equipment_slot": "weapon",
            "durability_supported": True,
            "durability_default": "100/100",
            "vendor_npc_atfarm_id": "npc_chu_tiem_vu_khi",
            "stackable": False
        }
    }
]

def main():
    catalogs = [
        ("NPC_CATALOG.json", {"catalog_type": "NPC", "version": "1.0", "entries_count": len(npcs), "data": npcs}),
        ("QUEST_CATALOG.json", {"catalog_type": "QUEST", "version": "1.0", "entries_count": len(quests), "data": quests}),
        ("MAP_CATALOG.json", {"catalog_type": "MAP", "version": "1.0", "entries_count": len(maps), "data": maps}),
        ("ITEM_CATALOG.json", {"catalog_type": "ITEM", "version": "1.0", "entries_count": len(items), "data": items})
    ]

    for fname, payload in catalogs:
        p_res = os.path.join(r"research/vhtk2", fname)
        p_root = fname

        with open(p_res, "w", encoding="utf-8") as f:
            json.dump(payload, f, indent=2, ensure_ascii=False)
        with open(p_root, "w", encoding="utf-8") as f:
            json.dump(payload, f, indent=2, ensure_ascii=False)
        print(f"Generated {fname} ({payload['entries_count']} entries) -> {p_res} and {p_root}")

if __name__ == "__main__":
    main()
