# Auto Su Mon V3 Navigation And Prerequisites

Date: 2026-12-12. Implementation: PARTIAL; live route acceptance pending.

## Ownership

`auto_ai/loop_runner.rs` remains the only per-device tick and dispatch owner.
`goals/sumon/workflow.rs` evaluates the shared prerequisite catalog before the
existing quest planner. `game_api/item_acquisition.rs` uses the existing
`game_api/nav.rs` facade and typed native shop primitive. It does not start a
second movement loop or command queue.

`data_kb/prerequisites.rs` caches immutable catalogs in `OnceLock`. Current
selectors bind exact target name and map; dependency records can bind KTask
minimums, level, map unlock and bag item counts. Unsupported dependency facts
remain unknown. Adding a supported requirement means adding catalog data;
adding a new requirement type still needs code and verification.

## State Transitions

These are logical stages composed from the existing workflow, scheduler and
navigator, not a claim that a new universal navigation enum has been implemented.

| Stage | Entry / input | Exit and action | Failure / recovery |
|---|---|---|---|
| Sync | PID, dynamic base, role, pinned coherent snapshot | Continue active quest before checking new acceptance | Wait on invalid session; identity change resets workflow state |
| Daily gate | Independent accepted/completed/server-day observations | Continue active tenth; stop on confirmed completion; accept only with known remaining allowance | Unknown allowance prevents new acceptance |
| Prerequisite gate | Exact target and catalog destination | Check non-item requirements before planning a supplier trip | Missing binding: QUEST_STATE_UNKNOWN; observed failed main/map condition: MAIN_QUEST_REQUIRED / MAP_LOCKED |
| Inventory gate | Complete pinned bag scan, age <= 1000 ms | Sum exact-name stacks in bag place 2; enough means no purchase | Missing/partial/stale scan remains unknown, never an empty bag |
| Acquisition plan | VERIFIED source, explicit opt-in and cash cap | Navigate through shared navigator; require exact supplier/map/shop row/price | Unknown supplier/price/currency, insufficient cash or unknown/full bag blocks |
| Purchase pending | One emitted typed buy action and before-state | A newer bag scan confirms item delta AND exact cash debit | Wait up to 15 s; retain pending latch after timeout; never repeat an unconfirmed buy |
| Route budget | Current map, level, cash, own school, excluded edges | Dijkstra over (map, paid-hop-count); reserve all paid legs | No premium substitution; unknown balance excludes paid legs |
| Route execution | Existing native ActionPoint/portal/NPC primitives | Recheck cash per leg, exact identity, dialogue whitelist and actual map | Excluded failed edges stay excluded for the existing bounded recovery window |
| In-map movement | Goal MPS, current position, terrain/occupancy | Keep dispatched waypoint while position advances and segment stays valid | No progress triggers bounded recovery; unknown terrain still blocks |
| Arrival | RAM location/map and exact NPC/dialogue state | Advance quest only after observed postcondition | Native dispatch or elapsed delay is not arrival |
| Return / reward | Completed objective and authorized return route | Reuse school return logic; wait for reward RAM acknowledgement | No automatic cancellation or repeat submission |

The current walking planner still emits terrain-validated intermediate MPS
waypoints when needed. A single native final-NPC request for a complete route
has not been verified or implemented as a replacement. The new lease avoids
reissuing an active waypoint merely because 1500 ms elapsed; it is not proof
that the game owns the entire route.

## Data Freshness And Session Changes

Inventory cache keys include item count, map and role, and retain the original
scan timestamp. Failed complete scans clear cached bag facts. Raw active KTask
slots trigger the shorter bag TTL even before ActiveMission projection.

Map/session changes invalidate movement state through the existing context and
terrain-session reset hooks. No runtime screenshot reader or busy wait is added.
Native dialogue and entity identity checks remain authoritative at dispatch.

## Current Evidence Gaps

- The Giang Tan unlock dependency has no verified KTask binding.
- The Phá Ma Chú supplier has static location evidence, but current shop
  dialogue, stock, currency and price are not verified.
- Xa phu uses the existing 300-dong tariff reference; a matched debit/arrival
  observation on this server is still pending.
- Route weights are existing heuristic weights, not measured travel times.
- NAVIGATION_BENCHMARK_BEFORE_AFTER.json has no matched before/after route.
- NPC identity failure from V2 has not been exercised past the V3 prerequisite
  gate. It is not marked fixed by this milestone.
