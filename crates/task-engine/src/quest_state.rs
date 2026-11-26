use serde::{Deserialize, Serialize};

/// Quest state tracker during task execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestStateTracker {
    pub quest_id: String,
    pub current_step: String,
    pub step_progress: String,
    pub is_started_at_goal_level: bool,
}

impl QuestStateTracker {
    pub fn new(quest_id: impl Into<String>, initial_level: u32, goal_level: u32) -> Self {
        Self {
            quest_id: quest_id.into(),
            current_step: "init".to_string(),
            step_progress: "0/1".to_string(),
            is_started_at_goal_level: initial_level >= goal_level,
        }
    }
}
