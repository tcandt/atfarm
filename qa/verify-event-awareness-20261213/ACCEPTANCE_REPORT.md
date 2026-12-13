# Event Awareness Acceptance

Overall: **PARTIAL_BLOCKED**. Main quest Level 76 is not accepted.
Full requested scope: **FAIL_INCOMPLETE**.

- Five offline gates: PASS_OFFLINE.
- Rust: 324 passed. Frontend: 37 passed.
- Browser: 20 assertions passed on the existing six-tab roadmap.
- Cargo.lock SHA-256: `c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de`.
- Canonical atfarm.exe SHA-256: `51079e06ace6a4b96153ca40057e428a9e63a0e6f14b077cacadf2bdc7559298`.

Latest pinned observation: Level 19, Map 200,
Task 742, PK LUYEN_CONG.
Task 742 authoritative count remains UNKNOWN. Historical operator UI 1/10 stays
separate. Read-only probe game actions: 0.

Live safe-return result: OBSERVED_LIVE.
Safe map acknowledgement: 200.
See `live-safe-return-final.json` for actual actions, failure and cleanup.
No automatic quest completion is claimed.
This resumed return began after the earlier 60-second attempt; it is not a
controlled before/after navigation benchmark.
Latest engine recovery state: RECOVERY_COOLDOWN.
SQLite checkpoint verification: PASS_LIVE_CHECKPOINT (checkpoint #10).
The isolated read-only probe does not restore the engine recovery session;
its derived safety state cannot replace the durable gameplay checkpoint.

Implemented and tested offline: shared event catalog, route/faction guards,
safe-return/cooldown/training-ACK state machine, persistent recovery checkpoint,
objective authority/staleness/conflict handling, shared desktop telemetry.

The official ten-faction guide was successfully retrieved after earlier failed
attempts. It confirms weekend windows and the two affected maps. Server/build
applicability and server time remain unverified; the guide does not grant live
event clearance. Safe return has a configured 180-second total timeout.

Blockers: authoritative server time and server/build event applicability;
Task 742 progress mapping and combat/turn-in verification; executable alternative
workflows. Native in-flight combat cancellation, independent PK-source conflict
resolution and the remaining objective bindings are incomplete.

No CPU/RAM improvement or PASS_AUTO main quest is claimed.
Raw gate logs are in `final-check/`; earlier gate attempts are retained
in `offline/`, `offline-final/` and `validated/`.

The repository already contained extensive uncommitted source integration.
The milestone commit scopes new components and review artifacts; it does not
absorb that inherited work or claim to reproduce the integrated binary alone.
