CREATE TABLE IF NOT EXISTS event_safety_checkpoints (
    device_id TEXT PRIMARY KEY,
    updated_at_ms INTEGER NOT NULL,
    checkpoint_json TEXT NOT NULL,
    evidence_source TEXT NOT NULL
);
