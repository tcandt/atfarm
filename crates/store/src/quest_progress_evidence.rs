//! Display observations have no foreign key to execution progress or workflows.
use super::*;
use atfarm_contracts::{quest_safety::QuestProgressObservation, WorldSnapshot};

impl SqliteStore {
    pub fn record_quest_progress_evidence(&self, snapshot: &WorldSnapshot) -> Result<(), String> {
        if snapshot.quest_progress_observations.is_empty() { return Ok(()); }
        if !snapshot.sha256_verified || !snapshot.integrity_ok || snapshot.device_id.is_empty()
            || snapshot.pid == 0 || snapshot.captured_at_ms > i64::MAX as u64
            || snapshot.quest_progress_observations.len() > 128
        { return Err("PROGRESS_EVIDENCE_CONTEXT_INVALID".into()); }
        let mut ids: Vec<_> = snapshot.task_sources.iter().filter(|t| t.task_id > 0)
            .map(|t| t.task_id).collect();
        ids.sort_unstable();
        ids.dedup();
        let context = serde_json::to_string(&ids).map_err(|e| e.to_string())?;
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for observation in &snapshot.quest_progress_observations {
            // This writer accepts only the currently verified history layout.
            // A future identity-bearing source requires its own reviewed writer.
            if observation.source != "PINNED_GAME_HISTORY" || observation.evidence_id.is_empty()
                || observation.evidence_id.len() > 1024 || observation.target.is_empty()
                || observation.target.len() > 512
                || observation.captured_at_ms == 0
                || observation.captured_at_ms > snapshot.captured_at_ms
                || observation.reported_required == 0
                || observation.reported_current > observation.reported_required
                || observation.quest_id.is_some() || observation.objective_id.is_some()
                || observation.target_template_key.is_some() || observation.quest_epoch.is_some()
                || observation.received_at_ms.is_some()
            { return Err("PROGRESS_EVIDENCE_BINDING_INVALID".into()); }
            let mut comparable = observation.clone();
            comparable.captured_at_ms = 0;
            let json = serde_json::to_string(&comparable).map_err(|e| e.to_string())?;
            let previous: Option<(String, u32, u64, String)> = tx.query_row(
                "SELECT device_id,game_pid,lib_base_va,observation_json FROM quest_progress_evidence
                 WHERE evidence_id=?1", [&observation.evidence_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            ).optional().map_err(|e| e.to_string())?;
            if previous.as_ref().is_some_and(|(device, pid, base, payload)|
                device != &snapshot.device_id || *pid != snapshot.pid
                    || *base != snapshot.lib_base_va || payload != &json)
            { return Err("PROGRESS_EVIDENCE_ID_CONFLICT".into()); }
            tx.execute(
                "INSERT INTO quest_progress_evidence VALUES (?1,?2,?3,?4,?5,?5,?6,?7,'UNBOUND_PROGRESS')
                 ON CONFLICT(evidence_id) DO UPDATE SET
                 last_read_at_ms=MAX(last_read_at_ms,excluded.last_read_at_ms)",
                params![observation.evidence_id, snapshot.device_id, snapshot.pid,
                    snapshot.lib_base_va, observation.captured_at_ms, json, context],
            ).map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    }

    /// Archive only. Callers must never insert this result into a live snapshot.
    pub fn quest_progress_evidence(&self, device_id: &str, limit: u32)
        -> Result<Vec<QuestProgressObservation>, String>
    {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT observation_json,first_read_at_ms FROM quest_progress_evidence
             WHERE device_id=?1 ORDER BY last_read_at_ms DESC,evidence_id LIMIT ?2"
        ).map_err(|e| e.to_string())?;
        let rows = stmt.query_map(params![device_id, limit.min(128)], |r|
            Ok((r.get::<_, String>(0)?, r.get::<_, u64>(1)?))).map_err(|e| e.to_string())?;
        rows.map(|row| {
            let (json, first_read) = row.map_err(|e| e.to_string())?;
            let mut o: QuestProgressObservation = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            o.captured_at_ms = first_read;
            Ok(o)
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evidence_survives_reopen_without_entering_execution_progress() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("progress.db");
        let store = SqliteStore::open_file(&path, directory.path()).unwrap();
        let mut snapshot = WorldSnapshot::empty(100, 0x100000, true, 100);
        snapshot.device_id = "test".into();
        snapshot.integrity_ok = true;
        snapshot.quest_progress_observations = vec![QuestProgressObservation {
            evidence_id: "history-session:record".into(), source: "PINNED_GAME_HISTORY".into(),
            target: "Côn đồ".into(), reported_current: 3, reported_required: 10,
            captured_at_ms: 100, received_at_ms: None, quest_id: None, objective_id: None,
            target_template_key: None, quest_epoch: None,
        }];
        store.record_quest_progress_evidence(&snapshot).unwrap();
        snapshot.captured_at_ms = 200;
        snapshot.quest_progress_observations[0].captured_at_ms = 200;
        store.record_quest_progress_evidence(&snapshot).unwrap();
        drop(store);
        let store = SqliteStore::open_file(&path, directory.path()).unwrap();
        let evidence = store.quest_progress_evidence("test", 10).unwrap();
        assert_eq!(evidence.len(), 1);
        assert_eq!(evidence[0].captured_at_ms, 100);
        assert!(evidence[0].quest_id.is_none() && evidence[0].quest_epoch.is_none());
        assert!(store.quest_progress_evidence("other", 10).unwrap().is_empty());
        snapshot.quest_progress_observations[0].reported_current = 4;
        assert!(store.record_quest_progress_evidence(&snapshot).is_err());
        snapshot.quest_progress_observations[0].quest_id = Some(742);
        assert!(store.record_quest_progress_evidence(&snapshot).is_err());
        let conn = store.conn.lock().unwrap();
        assert_eq!(conn.query_row("SELECT count(*) FROM quest_objective_progress", [],
            |r| r.get::<_, i64>(0)).unwrap(), 0);
    }
}
