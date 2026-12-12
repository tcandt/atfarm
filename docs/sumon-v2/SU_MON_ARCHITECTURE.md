# Auto Sư Môn V2

Status: PARTIAL. Source inspection and offline tests do not establish live acceptance.

The existing Rust `auto_ai/loop_runner.rs` remains the only device tick/dispatch owner.
`LiveMemoryStateProvider` reads the pinned process, pools, KillerCondition and KTask.
`goals/sumon/runner.rs` delegates to `WorkflowState` through the existing per-device
`SumonDeviceState`; there is no second loop, queue, or local authoritative daily counter.
The frontend renders the Rust `snapshot.sumon` contract.

| Component | Baseline evidence | Reuse / change | Current limit |
|---|---|---|---|
| Player / memory | Existing pinned reader and root/frame checks | Reused | Accepted/day/reset bindings unknown |
| Quest / progress | KillerCondition, packed KTask, prior live counters | Reused | Non-combat subtype coverage incomplete |
| NPC / entity | Kind 6 identity and MsgSel vector | Reused | All-school master roles not verified |
| Monster / combat | Exact identity, MPS range, native cast, no premature loot | Shared scoped mapping correction | #1729 live credit witness pending |
| Inventory / loot | Exact object lease, bounded finite pickup batches | Reused | Full drop-source coverage not live certified |
| Maps / routes | 211 static maps, existing Dijkstra and route fallback | Reused; audited catalog projection | Static edge is not a successful live route |
| Navigation | Terrain cache, active walk observation, stall budgets | Reused | No measured CPU/RAM improvement claim |
| Dialog | Exact reviewed pages and source/destination checks | Reused | Unknown pages stay blocked |
| Daily manager | Completed counter from KTask | Separate accepted/completed/day/unknown model | Acceptance blocked without accepted/day evidence |
| Workflow | Legacy receive/hunt/return planner | RAM ACK wrapper, bounded accept/reward waits | Full proposed FSM not all implemented |
| UI | Rust telemetry snapshots | Daily/target/error/history display | Process CPU/RAM telemetry not implemented |

`profiles/kht2/data/QUEST_TARGET_MAPPING.json` is the runtime mapping source.
Its #1729 correction is explicitly authorized by the operator and marked
`OPERATOR_REPORTED`, not independently live verified. The raw F11 description is
preserved. No aliases are inferred for other missions; exact target Kind 0 is required.

`KTask[346]` and fallback `[3286]` remain completed counters. Contradictory readings
produce Unknown. They must not be relabeled as accepted counters. Accepted/day/reset
remain `None` until separate source evidence closes those bindings. Local wall time
must never reset game counters.

Generated catalogs are audit projections, not additional runtime state stores.
They retain source SHA-256 and distinguish static candidates from reviewed dialog rules.
See `SU_MON_ACCEPTANCE_REPORT.md` for the current verification result.
