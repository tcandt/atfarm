# Event Safety and Objective Validation

Status: PARTIAL. The Level 76 objective remains incomplete.

Shared Rust logic now evaluates event schedules, rejects forced PK faction
selection, blocks affected destinations and transit, preserves a recovery
checkpoint, waits for safe-map/time/training acknowledgements, and keeps
authoritative objective counts separate from UI observations.

The schedule lives in `profiles/kht2/data/EVENT_SCHEDULE_CATALOG.json`.
The embedded catalog is loaded once per process; changing it currently requires
a rebuild/restart of ATFarm. It is not hot-reloaded. Do not restart the game.

The official ten-faction guide was retrieved after earlier failed attempts.
It confirms weekend windows and the two affected maps; source facts are in
`qa/verify-event-awareness-20261213/official-schedule-evidence.json`.
Server applicability and clock binding remain UNVERIFIED. No host clock is substituted for server authority.
Missing event clearance blocks entry to the affected maps.

Safe return has a catalog-configured 180-second total timeout. Continuing to
move cannot extend it indefinitely. Expiry preserves the pending recovery and
escalates to NEEDS_ATTENTION without further movement. Reopening the controller
starts a new bounded attempt; it cannot grant safe residence or event clearance.

The read-only probe runs the production provider and pure Rust safety/objective
observers, without executing a recovery plan or issuing game actions.
`CURRENT_QUEST_SAFETY.json` can be exported from that probe or a bounded
canonical-host trial, with explicit provenance and action audit. Its latest
export uses the successful safe-return trial and preserves RECOVERY_COOLDOWN.
An isolated probe has no persisted recovery session and cannot replace that
engine checkpoint. The existing SQLite gameplay checkpoint remains separately
labelled in the roadmap.

Task 742 has no verified current kill counter binding. Its historical UI
observation of 1/10 is operator evidence only, with unknown observation time.
It must not become an authoritative count or unlock turn-in.

Remaining live blockers:

- Map the server clock and confirm the event schedule for this server/build.
- Establish the authoritative Task 742 counter and validate combat/turn-in.
- Safe return to Map 200 was observed on the final binary in 69.594 seconds,
  with 32 walk dispatches, zero combat/loot and confirmed disarm. Cancellation
  of an already-issued native attack and training recovery remain unverified.
  Clearing queued Rust actions alone does not
  prove cancellation of the client's current action.
- Add a verified executable alternative quest before claiming automatic branch
  switching. The current workflow registry contains drafts only.
- BUY/CRAFT/TALK/ESCORT/USE_ITEM/completion telemetry supports unknown values, but
  those objective kinds still require authoritative runtime bindings.
- Independent PK-source conflict resolution is not yet available; only the
  mapped RAM PK source is used.

Offline fixtures are PASS_OFFLINE only. A read-only device observation is not
PASS_AUTO. See `qa/verify-event-awareness-20261213/` for raw gates, observation,
browser checks and the acceptance report.
