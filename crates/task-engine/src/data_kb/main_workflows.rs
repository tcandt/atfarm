//! Resource definitions and approved execution workflows have separate authority.
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::OnceLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "source")]
pub enum ObjectiveBinding {
    #[serde(rename = "INVENTORY")]
    Inventory {
        genre: u8,
        detail: u8,
        particular: u16,
    },
    #[serde(rename = "KILLER_CONDITION")]
    KillerCondition {
        condition_index: i32,
        event_key: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectiveDefinition {
    pub objective_id: String,
    pub kind: String,
    pub target_name: String,
    pub required_count: u32,
    pub binding: Option<ObjectiveBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat_entity: Option<CombatEntityBinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatEntityBinding {
    pub catalog_template_id: u32,
    pub template_key: u32,
    pub evidence_refs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MainWorkflow {
    pub quest_id: u32,
    pub title: String,
    pub branch_id: String,
    pub version: u32,
    pub verification: String,
    pub execution_ready: bool,
    pub next_quest_id: Option<u32>,
    pub evidence_ids: Vec<String>,
    pub evidence_refs: Vec<String>,
    pub objectives: Vec<ObjectiveDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat_validation: Option<CombatValidationDefinition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatValidationDefinition {
    pub objective_id: String,
    pub map_id: u32,
    pub evidence_refs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowCatalog {
    pub schema_version: u32,
    pub game_build: String,
    pub workflows: Vec<MainWorkflow>,
}

impl WorkflowCatalog {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let catalog: Self = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut ids = HashSet::new();
        if catalog.schema_version != 1 || catalog.game_build.is_empty() {
            return Err("MAIN_WORKFLOW_SCHEMA_UNSUPPORTED".into());
        }
        for workflow in &catalog.workflows {
            let mut objectives = HashSet::new();
            if workflow.quest_id == 0
                || !ids.insert(workflow.quest_id)
                || workflow.version == 0
                || workflow.objectives.is_empty()
                || workflow.evidence_ids.is_empty()
                || workflow.objectives.iter().any(|o| {
                    o.required_count == 0
                        || o.target_name.is_empty()
                        || o.objective_id.is_empty()
                        || !objectives.insert(&o.objective_id)
                        || o.combat_entity.as_ref().is_some_and(|entity|
                            o.kind != "KILL" || entity.catalog_template_id == 0
                                || entity.template_key == 0 || entity.evidence_refs.is_empty()
                                || entity.evidence_refs.iter().any(|r| r.trim().is_empty()))
                        || !matches!(
                            (&*o.kind, &o.binding),
                            (
                                "KILL",
                                None | Some(ObjectiveBinding::KillerCondition { .. })
                            ) | ("COLLECT", None | Some(ObjectiveBinding::Inventory { .. }))
                                | ("BUY" | "CRAFT" | "TALK" | "ESCORT" | "USE_ITEM" | "QUEST_COMPLETION", None)
                        )
                })
            {
                return Err("MAIN_WORKFLOW_INVALID_DEFINITION".into());
            }
            // Approval requires observed execution proof; resource identity alone cannot enable it.
            if workflow.execution_ready {
                return Err("MAIN_WORKFLOW_EXECUTOR_UNVERIFIED".into());
            }
            if let Some(combat) = &workflow.combat_validation {
                if combat.map_id == 0 || combat.evidence_refs.is_empty()
                    || !workflow.objectives.iter().any(|objective|
                        objective.objective_id == combat.objective_id && objective.kind == "KILL")
                {
                    return Err("MAIN_WORKFLOW_COMBAT_VALIDATION_INVALID".into());
                }
            }
        }
        Ok(catalog)
    }

    pub fn global() -> &'static Self {
        static CATALOG: OnceLock<WorkflowCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            Self::parse(include_str!(
                "../../../../profiles/kht2/data/main-quest/execution-workflows.json"
            ))
            .expect("Embedded main workflow catalog must pass validation")
        })
    }

    pub fn find(&self, quest_id: u32) -> Option<&MainWorkflow> {
        self.workflows
            .iter()
            .find(|workflow| workflow.quest_id == quest_id)
    }
}
