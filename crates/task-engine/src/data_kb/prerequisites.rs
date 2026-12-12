//! ============================================================================
//! MODULE NHIEM VU : Shared catalog-driven quest prerequisites
//! FILE            : crates/task-engine/src/data_kb/prerequisites.rs
//! NGUON DOI CHIEU : AutoKHT BuyShopItem / route gate evidence cited in catalogs
//! MOC CAP DO      : Catalog
//! MISSION IDS     : Exact target and destination selectors from JSON
//! RAM ANCHORS     : KTask, level, coherent timestamped inventory
//! DIEU KIEN VAO   : Pinned coherent WorldSnapshot
//! DIEU KIEN XONG  : Every applicable condition has an observed positive result
//! DIEM LUU Y / FIX:
//!   - [2026-12-12] Unknown facts block only the dependent workflow.
//!
//! ============================================================================
use atfarm_contracts::{sumon::WorkflowWarning, WorldSnapshot};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
pub struct QuestRule {
    pub id: String,
    pub target_name: String,
    pub target_map: u32,
    pub requirements: Vec<Requirement>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Requirement {
    MainQuest { dependency: String },
    MapUnlock { dependency: String },
    Item { item: String, minimum: u32 },
    MinLevel { minimum: u32 },
}

#[derive(Debug, Deserialize)]
pub struct Dependency {
    pub id: String,
    pub map_id: u32,
    pub name: String,
    pub verification: String,
    pub ktask_var: Option<u32>,
    pub minimum: Option<i32>,
    pub remedy: String,
}

#[derive(Debug, Deserialize)]
pub struct Supplier {
    pub npc: String,
    pub map_id: u32,
    pub verification: String,
    pub shop_dialog_label: Option<String>,
    pub currency: Option<String>,
    pub unit_price: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct AcquisitionItem {
    pub id: String,
    pub name: String,
    pub supplier: Option<Supplier>,
}

#[derive(Deserialize)]
struct Rules { schema_version: u32, rules: Vec<QuestRule> }
#[derive(Deserialize)]
struct Dependencies { schema_version: u32, dependencies: Vec<Dependency> }
#[derive(Deserialize)]
struct Items { schema_version: u32, items: Vec<AcquisitionItem> }

pub fn rules() -> &'static [QuestRule] {
    static DATA: OnceLock<Rules> = OnceLock::new();
    &DATA.get_or_init(|| {
        let data: Rules = serde_json::from_str(include_str!("../../../../profiles/kht2/data/QUEST_PREREQUISITES.json")).expect("quest prerequisites");
        assert_eq!(data.schema_version, 1);
        data
    }).rules
}
pub fn dependencies() -> &'static [Dependency] {
    static DATA: OnceLock<Dependencies> = OnceLock::new();
    &DATA.get_or_init(|| {
        let data: Dependencies = serde_json::from_str(include_str!("../../../../profiles/kht2/data/MAIN_QUEST_DEPENDENCIES.json")).expect("main quest dependencies");
        assert_eq!(data.schema_version, 1);
        data
    }).dependencies
}
pub fn items() -> &'static [AcquisitionItem] {
    static DATA: OnceLock<Items> = OnceLock::new();
    &DATA.get_or_init(|| {
        let data: Items = serde_json::from_str(include_str!("../../../../profiles/kht2/data/ITEM_ACQUISITION_CATALOG.json")).expect("item acquisition catalog");
        assert_eq!(data.schema_version, 1);
        data
    }).items
}

pub fn rule(target: &str, map: u32) -> Option<&'static QuestRule> {
    rules().iter().find(|r| r.target_map == map
        && crate::goals::sumon::resolver::exact_name_matches(&r.target_name, target))
}

pub fn inventory_count(s: &WorldSnapshot, name: &str) -> Option<u32> {
    if !s.integrity_ok || !s.sha256_verified { return None; }
    let at = s.inventory_observed_at_ms?;
    if at > s.captured_at_ms || s.captured_at_ms - at > 1_000 { return None; }
    s.bag_items.iter().filter(|item| item.place == 2 && item.name == name)
        .try_fold(0u32, |total, item| total.checked_add(item.count))
}

pub fn evaluate(s: &WorldSnapshot, requirements: &[Requirement]) -> Vec<WorkflowWarning> {
    requirements.iter().filter_map(|requirement| {
        let (code, reason, remedy) = match requirement {
            Requirement::MainQuest { dependency } | Requirement::MapUnlock { dependency } => {
                let d = dependencies().iter().find(|d| &d.id == dependency);
                let value = d.filter(|d| d.verification == "VERIFIED")
                    .and_then(|d| d.ktask_var.zip(d.minimum))
                    .and_then(|(var, min)| s.ktask_vars.get(&var).map(|value| *value >= min));
                if value == Some(true) && s.integrity_ok && s.sha256_verified { return None; }
                (if value.is_none() { "QUEST_STATE_UNKNOWN" }
                    else if matches!(requirement, Requirement::MainQuest { .. }) { "MAIN_QUEST_REQUIRED" } else { "MAP_LOCKED" },
                    format!("{}: {}", d.map_or(dependency.as_str(), |d| d.name.as_str()),
                        if value == Some(false) { "chưa đủ điều kiện" } else { "chưa xác minh được điều kiện RAM" }),
                    d.map_or("Xác minh catalog điều kiện".into(), |d| d.remedy.clone()))
            }
            Requirement::Item { item, minimum } => {
                let entry = items().iter().find(|entry| &entry.id == item);
                let count = entry.and_then(|entry| inventory_count(s, &entry.name));
                if count.is_some_and(|count| count >= *minimum) { return None; }
                ("REQUIRED_ITEM_MISSING",
                    format!("{}: {}/{}", entry.map_or(item.as_str(), |e| e.name.as_str()),
                        count.map_or("UNKNOWN".into(), |n| n.to_string()), minimum),
                    "Đọc lại hành lý; bổ sung qua nguồn đã xác minh và cấu hình cho phép.".into())
            }
            Requirement::MinLevel { minimum } => {
                if s.level.is_some_and(|level| level >= *minimum) { return None; }
                ("QUEST_PREREQUISITE_LEVEL", format!("Cần cấp {minimum}"),
                    "Hoàn thành điều kiện cấp độ trước khi đi.".into())
            }
        };
        Some(WorkflowWarning::blocking(code, reason, remedy))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_unlock_is_not_inferred_from_kill_credit_or_level() {
        let mut s = crate::test_support::snapshot(260, 0x100000, true, 1000);
        s.level = Some(99);
        let r = rule("Hủ thi", 306).unwrap();
        assert_eq!(evaluate(&s, &r.requirements).len(), 2);
        assert!(rule("Hủ thi đầu lĩnh", 306).is_none());
        assert!(rule("Hủ thi", 300).is_none());
        assert_eq!(evaluate(&s, &r.requirements)[0].code, "QUEST_STATE_UNKNOWN");
    }
    #[test]
    fn item_counts_require_complete_fresh_bag_and_count_stacks_only_in_bag() {
        let mut s = crate::test_support::snapshot(260, 0x100000, true, 1000);
        assert_eq!(inventory_count(&s, "fixture"), None);
        s.inventory_observed_at_ms = Some(1000);
        for count in [0, 5, 9, 10, 11] {
            s.bag_items = vec![atfarm_contracts::BagItemSnapshot {
                place: 2, count, name: "fixture".into(), ..Default::default()
            }];
            assert_eq!(inventory_count(&s, "fixture"), Some(count));
        }
        s.bag_items[0].place = 3;
        assert_eq!(inventory_count(&s, "fixture"), Some(0));
        s.captured_at_ms = 2001;
        assert_eq!(inventory_count(&s, "fixture"), None);
    }
}
