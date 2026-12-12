//! ============================================================================
//! MODULE NHIEM VU : Shared quest item acquisition with inventory ACK
//! FILE            : crates/task-engine/src/game_api/item_acquisition.rs
//! NGUON DOI CHIEU : AutoKHT BuyShopItem; existing native shop primitive
//! MOC CAP DO      : Catalog
//! MISSION IDS     : Caller-selected catalog requirements
//! RAM ANCHORS     : Timestamped bag scan, KUiShop rows, cash, exact supplier
//! DIEU KIEN VAO   : Verified supplier/currency/price and explicit purchase limit
//! DIEU KIEN XONG  : Fresh matching item delta AND exact cash debit
//! DIEM LUU Y / FIX:
//!   - [2026-12-12] No repeat buy while ACK pending; timeout stays blocked.
//!
//! ============================================================================
use atfarm_contracts::{sumon::WorkflowWarning, InstanceProfile, QuestAction, WorldSnapshot};
use crate::{data_kb::prerequisites::{self, AcquisitionItem}, plugins::StepPlan};

#[derive(Debug, Clone)]
struct Purchase {
    item_id: String,
    name: String,
    before: u32,
    count: u32,
    cash_before: u32,
    cost: u32,
    at_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ItemAcquisition {
    pending: Option<Purchase>,
}

fn blocked(code: &str, reason: &str, remedy: &str) -> WorkflowWarning {
    WorkflowWarning::blocking(code, reason.into(), remedy.into())
}

impl ItemAcquisition {
    pub fn pending(&self) -> bool { self.pending.is_some() }

    pub fn plan(&mut self, s: &WorldSnapshot, profile: &InstanceProfile,
        item: &AcquisitionItem, minimum: u32) -> Result<Option<StepPlan>, WorkflowWarning>
    {
        if let Some(p) = &self.pending {
            if p.item_id != item.id {
                return Err(blocked("ITEM_PURCHASE_FAILED", "Giao dịch trước chưa được xác minh", "Kiểm tra hành lý và số dư trước khi đổi vật phẩm."));
            }
            let count = prerequisites::inventory_count(s, &p.name);
            let cash = s.cash.and_then(|cash| u32::try_from(cash).ok());
            if s.inventory_observed_at_ms.is_some_and(|at| at > p.at_ms)
                && count.is_some_and(|count| count >= p.before.saturating_add(p.count))
                && cash == p.cash_before.checked_sub(p.cost)
            {
                self.pending = None;
            } else if s.captured_at_ms.saturating_sub(p.at_ms) >= 15_000 {
                return Err(blocked("ITEM_PURCHASE_FAILED", "Chưa có ACK hành lý và tiền sau mua", "Kiểm tra giao dịch; không tự gửi mua lại."));
            } else {
                return Ok(Some(StepPlan::WaitObserving {
                    reason: "Đang xác minh hành lý và tiền sau mua vật phẩm".into(), wait_ms: 250,
                }));
            }
        }
        let Some(count) = prerequisites::inventory_count(s, &item.name) else {
            return Err(blocked("QUEST_STATE_UNKNOWN", "Chưa có bản đọc hành lý đầy đủ và mới", "Chờ đồng bộ hành lý từ RAM."));
        };
        if count >= minimum { return Ok(None); }
        let Some(source) = item.supplier.as_ref().filter(|src| src.verification == "VERIFIED") else {
            return Err(blocked("REQUIRED_ITEM_MISSING", &format!("Thiếu {}: {count}/{minimum}; nguồn mua chưa xác minh", item.name), "Xác minh NPC, hội thoại, mặt hàng và giá; hoặc bổ sung thủ công."));
        };
        let config = profile.extensions.get("quest_acquisition").or_else(|| profile.extensions
            .get("task_configs")?.get("nv-sumon")?.get("item_acquisition"));
        let limit = config.and_then(|c| c.get("max_cash_per_purchase")).and_then(|v| v.as_u64());
        if config.and_then(|c| c.get("enabled")).and_then(|v| v.as_bool()) != Some(true)
            || limit.is_none()
        {
            return Err(blocked("REQUIRED_ITEM_MISSING", "Chưa cho phép tự mua vật phẩm nhiệm vụ", "Bật mua vật phẩm nhiệm vụ và đặt hạn mức tiền."));
        }
        if s.free_bag_slots == Some(0) {
            return Err(blocked("INVENTORY_FULL", "Hành lý đầy", "Dọn chỗ trống trước khi mua."));
        }
        if s.free_bag_slots.is_none() {
            return Err(blocked("QUEST_STATE_UNKNOWN", "Chưa xác minh chỗ trống hành lý", "Đồng bộ lại hành lý."));
        }
        if source.currency.as_deref() != Some("cash_dong") || source.unit_price.is_none() {
            return Err(blocked("ITEM_PURCHASE_FAILED", "Chưa xác minh loại tiền hoặc giá mua", "Xác minh giá bằng đúng loại tiền; không quy đổi vàng."));
        }
        let price = source.unit_price.unwrap();
        let needed = minimum - count;
        let cost = price.checked_mul(needed).ok_or_else(||
            blocked("ITEM_PURCHASE_FAILED", "Chi phí vượt giới hạn số", "Kiểm tra catalog giá."))?;
        if u64::from(cost) > limit.unwrap() {
            return Err(blocked("ITEM_PURCHASE_FAILED", "Chi phí vượt hạn mức đã cấu hình", "Điều chỉnh hạn mức hoặc bổ sung vật phẩm thủ công."));
        }
        let Some(cash) = s.cash.and_then(|cash| u32::try_from(cash).ok()) else {
            return Err(blocked("QUEST_STATE_UNKNOWN", "Chưa đọc được tiền mặt", "Chờ đồng bộ tiền mặt."));
        };
        if cash < cost {
            return Err(blocked("INSUFFICIENT_SILVER", "Không đủ tiền mua vật phẩm nhiệm vụ", "Bổ sung tiền mặt hoặc vật phẩm."));
        }
        if s.map_id != Some(source.map_id) || !s.ui_shop_open {
            // The same shared navigator owns every leg; no second queue.
            return match super::nav::move_to(s, source.map_id, &source.npc, None,
                Some(&atfarm_contracts::InstanceUtilityConfig::from_extensions(&profile.extensions))) {
                super::nav::NavOutcome::Plan(plan) => Ok(Some(plan)),
                super::nav::NavOutcome::NoRoute(reason) =>
                    Err(blocked("NPC_NOT_FOUND", &reason, "Kiểm tra tuyến đến NPC cung cấp.")),
                super::nav::NavOutcome::ArrivedDialogOpen(dialog_id) => {
                    if let Some(index) = source.shop_dialog_label.as_ref().and_then(|label|
                        s.dialog_options.iter().position(|option| option == label)).and_then(|index| u8::try_from(index).ok())
                    {
                        Ok(Some(StepPlan::Execute(QuestAction::SelectDialogOption {dialog_id,option_index:index})))
                    } else {
                        Err(blocked("ITEM_PURCHASE_FAILED", "Chưa xác minh giao diện cửa hàng của NPC", "Đối chiếu hội thoại trong whitelist trước khi mở cửa hàng."))
                    }
                }
            };
        }
        if !s.execution_audit.as_ref().is_some_and(|audit|
            audit.last_interact_npc_name.as_deref() == Some(source.npc.as_str())
                && audit.last_interact_map_id == Some(source.map_id))
        {
            return Err(blocked("ITEM_PURCHASE_FAILED", "Cửa hàng chưa gắn đúng NPC cung cấp", "Mở lại cửa hàng từ NPC đã xác minh."));
        }
        let matches: Vec<_> = s.shop_items.iter().filter(|row| row.name == item.name
            && row.price_xu == price && row.n_idx > 0).collect();
        if matches.len() != 1 {
            return Err(blocked("ITEM_PURCHASE_FAILED", "Không có đúng một mặt hàng khớp tên và giá", "Kiểm tra tồn kho và giá tại NPC."));
        }
        self.pending = Some(Purchase { item_id:item.id.clone(), name:item.name.clone(), before:count,
            count:needed, cash_before:cash, cost, at_ms:s.captured_at_ms });
        Ok(Some(StepPlan::Execute(QuestAction::NativeBuyItem { shop_n_idx:matches[0].n_idx, count:needed })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn purchase_is_bounded_and_ack_needs_fresh_item_and_cash() {
        let mut s = crate::test_support::snapshot(260, 0x100000, true, 1000);
        s.inventory_observed_at_ms = Some(1000);
        s.free_bag_slots = Some(5); s.cash = Some(100); s.map_id = Some(204); s.ui_shop_open = true;
        s.execution_audit = Some(atfarm_contracts::game_state::QuestExecutionAudit {
            last_interact_npc_name:Some("fixture supplier".into()), last_interact_map_id:Some(204), ..Default::default()
        });
        let item = AcquisitionItem {id:"fixture".into(),name:"fixture item".into(),
            supplier:Some(prerequisites::Supplier {npc:"fixture supplier".into(),map_id:204,verification:"VERIFIED".into(),
                shop_dialog_label:None,currency:Some("cash_dong".into()),unit_price:Some(10)})};
        s.shop_items.push(atfarm_contracts::ShopItemSnapshot {n_idx:5,name:item.name.clone(),price_xu:10,..Default::default()});
        s.bag_items.push(atfarm_contracts::BagItemSnapshot {place:2,name:item.name.clone(),count:5,..Default::default()});
        let mut p = InstanceProfile { schema_version:InstanceProfile::CURRENT_SCHEMA_VERSION,app_id:"kht2".into(),
            device_id:s.device_id.clone(), ld_index:1, display_name:"fixture".into(),enabled:true,tasks:vec![],
            extensions:serde_json::json!({}) };
        let mut engine = ItemAcquisition::default();
        assert!(engine.plan(&s,&p,&item,10).is_err());
        p.extensions = serde_json::json!({"quest_acquisition":{"enabled":true,"max_cash_per_purchase":50}});
        for cash in [0, 1, 49] {
            s.cash = Some(cash);
            assert_eq!(engine.plan(&s,&p,&item,10).unwrap_err().code, "INSUFFICIENT_SILVER");
            assert!(!engine.pending());
        }
        s.cash=Some(100);
        s.free_bag_slots=Some(0);
        assert_eq!(engine.plan(&s,&p,&item,10).unwrap_err().code,"INVENTORY_FULL");
        s.free_bag_slots=Some(5);
        s.shop_items[0].price_xu=11;
        assert_eq!(engine.plan(&s,&p,&item,10).unwrap_err().code,"ITEM_PURCHASE_FAILED");
        s.shop_items[0].price_xu=10;
        assert_eq!(engine.plan(&s,&p,&item,10).unwrap(),Some(StepPlan::Execute(QuestAction::NativeBuyItem {shop_n_idx:5,count:5})));
        s.captured_at_ms += 500;
        assert!(matches!(engine.plan(&s,&p,&item,10).unwrap(),Some(StepPlan::WaitObserving{..})));
        s.bag_items[0].count=10; s.cash=Some(50);
        assert!(engine.plan(&s,&p,&item,10).unwrap().is_some());
        s.inventory_observed_at_ms=Some(s.captured_at_ms);
        assert_eq!(engine.plan(&s,&p,&item,10).unwrap(),None);
        assert!(!engine.pending());
    }

    #[test]
    fn unknown_supplier_never_travels_and_timeout_never_buys_again() {
        let mut s=crate::test_support::snapshot(303,0x100000,true,1_000);
        s.inventory_observed_at_ms=Some(1000);
        let item=&prerequisites::items()[0];
        let p=InstanceProfile {schema_version:InstanceProfile::CURRENT_SCHEMA_VERSION,app_id:"kht2".into(),
            device_id:s.device_id.clone(),ld_index:1,display_name:"fixture".into(),enabled:true,tasks:vec![],
            extensions:serde_json::json!({"quest_acquisition":{"enabled":true,"max_cash_per_purchase":1000}})};
        let mut engine=ItemAcquisition::default();
        for count in [0,5,9,10,11] {
            s.bag_items=vec![atfarm_contracts::BagItemSnapshot {place:2,name:item.name.clone(),count,..Default::default()}];
            if count < 10 {assert_eq!(engine.plan(&s,&p,item,10).unwrap_err().code,"REQUIRED_ITEM_MISSING");}
            else {assert_eq!(engine.plan(&s,&p,item,10).unwrap(),None);}
        }
        engine.pending=Some(Purchase {item_id:item.id.clone(),name:item.name.clone(),before:5,count:5,cash_before:100,cost:50,at_ms:1000});
        s.captured_at_ms=16_000;
        for _ in 0..3 {
            assert_eq!(engine.plan(&s,&p,item,10).unwrap_err().code,"ITEM_PURCHASE_FAILED");
            assert!(engine.pending());
        }
    }
}
