CREATE TABLE IF NOT EXISTS quest_progress_evidence (
    evidence_id TEXT PRIMARY KEY,
    device_id TEXT NOT NULL,
    game_pid INTEGER NOT NULL,
    lib_base_va INTEGER NOT NULL,
    first_read_at_ms INTEGER NOT NULL,
    last_read_at_ms INTEGER NOT NULL,
    observation_json TEXT NOT NULL,
    context_task_ids_json TEXT NOT NULL,
    verification TEXT NOT NULL CHECK (verification = 'UNBOUND_PROGRESS')
);
CREATE INDEX IF NOT EXISTS progress_evidence_device
    ON quest_progress_evidence(device_id, last_read_at_ms DESC);
