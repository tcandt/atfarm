# Auto Su Mon V2: Acceptance Record

Date: 2026-12-12, Asia/Bangkok.

Implementation status: **PARTIAL**. Full workflow acceptance: **NOT ACCEPTED**.
Offline gates pass. No successful receive/hunt/submit cycle or live 10/10 run is
claimed. The current character retained mission 1714, Hu thi, at 11/30.

## Changes And Evidence

| Change | Verification | Limit |
|---|---|---|
| Mission 1729 description Phi tac resolves to exact Trom vat through runtime JSON mapping | Target resolver regression, exact-name and mission-scope checks | OPERATOR_REPORTED; independent live death/credit witness pending |
| Accepted/completed/server-day values have separate contracts | Daily-gate tests cover unknown, active tenth and completed cap | Accepted count, server day and reset remain None in production |
| Acceptance and reward wait for RAM acknowledgement | Bounded 15-second ACK tests; session/character reset tests | Full live reward acknowledgement not exercised |
| ActionPoint dispatch no longer counts as movement | 250ms polling regression sends exactly two attempts before fallback | Sending a native request is not arrival proof |
| Envoy page retains the intended own-school destination | Map 300 to 312 observed in live-r5; exact label/native binder tests | Later hunting route did not finish |
| Incomplete master page allows only the reviewed continue-hunt choice | live-r5 forensic reproduced the page; unit tests reject cancel, paid completion, stale progress, wrong speaker/map; live-r6 left the page | Does not authorize arbitrary master options |
| Known hunting destination uses the existing map graph after ActionPoint exhaustion | Production planner tests and live-r6-resume route observation | Route stopped on missing exact NPC identity |
| Terrain waypoint cache preserves fresh segment/occupancy validation | Cache, dispatch lease and anti-KS waypoint regression tests | No measured load-reduction claim |
| UI shows actual quest target, daily unknowns, phase, retry and session ACK history | Desktop tests/build; Rust telemetry regression maps incomplete 1714 to hunting map 306 and completed 1714 to school 312 | Process CPU/RAM display is not implemented; history is session-only |

The existing Rust scheduler remains the only tick/dispatch owner. No new runtime
OCR, image matching, screen coordinates, raw RAM writes, APK/SO patches or crates
were introduced. Unknown identity/dialog states remain fail-closed.

## Offline Gates

Latest authoritative receipt:
`qa/verify-sumon-v2-20261212/offline-r7/offline-gates.json`.
Each command's complete output is retained beside that receipt.

| Gate | Actual result |
|---|---|
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | Exit 0 |
| `cargo test --offline --workspace` | Exit 0, 284 passed, 0 failed |
| `pnpm.cmd --dir apps/desktop test` | Exit 0, 33 passed |
| `pnpm.cmd --dir apps/desktop build` | Exit 0 |
| `cargo build --offline -p atfarm-desktop-host --bin atfarm` | Exit 0 |

`Cargo.lock` SHA-256:
`c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de`.
The gate runner verified that build inputs and lock bytes did not change during
the gate run. The existing Git modification to Cargo.lock was not reverted.

Canonical `target/debug/atfarm.exe` SHA-256:
`6e7b219738b493caee2a359409cb058c695bca1f4c114c21d4b580765a2d2f9c`.

The last live control runs used the preceding r6 executable. The r7 changes after
those runs are the destination-telemetry correction, its regression test and a
read-only diagnostic example. Do not attribute the earlier live observations to
the r7 binary.

## Live Verification

Controller isolation recorded by the observer: AutoKHT desktop process absent,
ATFarm initially unchecked, only `nv-sumon` enabled. This is a process observation;
it does not establish absence of every injected Oracle component.

Explicit pin: `coexist_autokht_10384`.
Game library SHA-256:
`e96f37bc06924a095b45299bace3bbdc1a346271bc4c2b5f671ac4f9b62ea12e`.
Read-only probe rechecked PID 29615 and dynamic base 3406307328 before RAM access.
These identities are observations of this session, not future attach constants.
LDPlayer and game were not restarted or closed.

| Run | Observation | Result |
|---|---|---|
| live-r4 | Two ActionPoint requests exhausted, then approached envoy; old routing intent caused whitelist rejection | FAILED; fixed afterward |
| live-r5 | Envoy moved 300 to 312; later visited 350 and returned 312; incomplete master page stopped at 11/30 | FAILED; safe stop, zero blind selections |
| live-r6 | Exact continue-hunt option left master page; character moved; last published snapshot 312 before map-transition guard stopped | PARTIAL; `MAP_CHANGE_UNSETTLED` |
| live-r6-resume | Resynchronized map 350, planned hunting map 306, then stopped at missing exact NPC identity; still 11/30 | FAILED; `NAV_EXACT_NPC_IDENTITY_MISSING` |

Local evidence:

- `qa/verify-sumon-v2-20261212/live-r5/observations.jsonl`
- `qa/verify-sumon-v2-20261212/live-r6/observations.jsonl`
- `qa/verify-sumon-v2-20261212/live-r6-resume/observations.jsonl`
- Each run's `session.json`, `logs.json` and `stopped.json`.
- `diagnostics/unknown/ld-1_1797052251446/incident.json`
- `diagnostics/unknown/ld-1_1797052773499/incident.json`
- `diagnostics/unknown/ld-1_1797052912840/incident.json`

The final forensic snapshot had no dialog NPC identities and reported an
unavailable entity read. A later bounded read-only probe obtained 9 dialog NPCs
from both the standalone reader and the production provider in three samples,
with stable table/header guards. Therefore persistent pool corruption is not
established. The earlier failure remains unresolved; no guard was removed to
permit a nearest-NPC interaction.

Probe evidence: `qa/verify-sumon-v2-20261212/npc-reader-probe.json`.
It is a read-only diagnostic, not a successful quest execution.

## Coverage And Measurements

`DAILY_QUEST_TEST_REPORT.json` contains all 20 requested scenarios with actual
results and evidence references. Unexercised live initial states remain
UNVERIFIED. Offline fixtures are not live PASS results.

`NAVIGATION_BENCHMARK.json` contains five observer runs with sampled process CPU
time and memory. CPU percentage is CPU-seconds / elapsed seconds * 100, relative
to one logical core. For example, the 35.04-second resume sample recorded ATFarm
at 25.91% of one logical core and a peak working set of 57,581,568 bytes.
These runs have different initial maps/dialogs and include observer overhead.
They are not comparable before/after benchmarks; `improvement_claim` is null.
Move/click/read rates and full route timings remain unknown.

The later read-only provider samples took 164, 74 and 69ms. They do not establish
a production <=150ms latency guarantee.

Catalogs project 211 static maps, 370 route candidates and 83 school/envoy NPC
records with source digests. A static edge is not proof of native availability
or successful traversal. All-school cycles and non-combat quest subtypes remain
unverified. Separate persisted FSM states do not yet implement every state name
shown in the design diagram.

`SU_MON_FLOWCHART.html` passed local browser checks at widths 360, 390, 768, 1440,
1600, 1920 and 2048, including branch expansion and horizontal-overflow checks.
Desktop/mobile screenshots were visually inspected. The manual HTML fallback is
not an Archify showcase validation.

## Remaining Acceptance Blockers

1. Bind accepted-today, server-day and reset to independently verified game data.
   New acceptance stays blocked while those authoritative values are unknown.
2. Resolve intermittent dialog-NPC availability and verify the exact transit
   NPC/route through the hunting destination. Do not authorize unknown identities.
3. Exercise mission 1729 with exact Trom vat death and positive quest-credit delta.
4. Verify one complete receive/hunt/submit/reward cycle, then the daily tenth-task
   boundary, reconnect/reset cases, all schools and every supported quest subtype.
5. Complete the remaining FSM states, history and requested CPU/RAM UI; collect
   matched navigation measurements before claiming resource improvements.

Raw logs, diagnostics, game binaries, local profiles and screenshots remain local.
The generated catalogs and acceptance documents contain references to evidence,
not raw account data.
