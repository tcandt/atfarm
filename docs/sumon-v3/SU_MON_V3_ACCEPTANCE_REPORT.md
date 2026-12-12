# Auto Su Mon V3 Acceptance Record

Date: 2026-12-12, Asia/Bangkok.

Implementation: **PARTIAL**. Full V3 acceptance: **NOT ACCEPTED**.
The pre-travel prerequisite stop is verified live. A successful hunt/return/
reward cycle, automated item purchase and 10/10 day are not claimed.

## Implemented Milestone

| Change | Actual verification | Remaining limit |
|---|---|---|
| Shared exact-selector prerequisite engine and cached JSON catalogs | Rust regression tests; production RAM probe; live prerequisite stop | Only supported condition types are implemented; the Giang Tan unlock binding is unknown |
| Complete, timestamped bag observations | Three production probe samples read 11 Phá Ma Chú with refreshed timestamps; partial/stale scan regressions | Does not prove purchase or consumption mechanics |
| Shared item acquisition through existing navigation and native shop action | Deficit, opt-in, cap, price, cash, free-slot, delayed ACK and timeout regressions | Current supplier remains UNVERIFIED; no live buy was attempted |
| Route-wide paid-leg budget | Dijkstra regression covers 0/100/200/300/599/600 cash and premium-only/unknown cash | Current-server 300-dong debit plus arrival witness is pending |
| Existing movement lease persists during observed progress | Regression covers movement beyond the old 1500-ms lease, bounded stall and changed terrain | A complete native final-NPC route is not implemented or verified |
| Backend warnings rendered red/yellow; per-task purchase settings | Desktop tests/build; actual ATFarm warning inspected | Alternate-route yellow state was tested offline, not on a live journey |
| Correct currency labels and attached library SHA display | Desktop regression and live UI inspection: 248 cash, 0 premium gold, coexist digest | Unknown facts remain dashes |

The existing Rust scheduler, native primitives, entity identity checks, map
settler, terrain/occupancy checks and daily/reward ACK logic remain in use.
No OCR/OpenCV, runtime screenshots, blind dialogue selection, APK/SO patch,
raw RAM assignment or dependency crate was added.

## Offline Gates

Authoritative receipt:
`qa/verify-sumon-v3-20261212/offline-r3/offline-gates.json`.
Complete command output is retained in the adjacent `.log` files.

| Command | Result |
|---|---|
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | Exit 0 |
| `cargo test --offline --workspace` | Exit 0; 290 passed, 0 failed |
| `pnpm.cmd --dir apps/desktop test` | Exit 0; 35 passed |
| `pnpm.cmd --dir apps/desktop build` | Exit 0 |
| `cargo build --offline -p atfarm-desktop-host --bin atfarm` | Exit 0 |

Build inputs remained unchanged during these gates.

Cargo.lock SHA-256:
`c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de`.

Canonical target/debug/atfarm.exe SHA-256:
`5cf910afb18c57422d75ddb1014b41160aec57dc875d89c0e74862fe7c8aea47`.

## Live Evidence

Pin: explicit `coexist_autokht_10384`.
Library SHA-256:
`e96f37bc06924a095b45299bace3bbdc1a346271bc4c2b5f671ac4f9b62ea12e`.

The observer checked that the AutoKHT desktop process was absent and ATFarm
was initially unchecked, with only nv-sumon enabled. The coexist library
remained installed. This establishes the recorded process isolation check;
it does not claim every injected Oracle component was absent.

The read-only production-provider probe rechecked PID and SHA before memory
access, sent zero gameplay actions and observed three samples on map 350:
level 19, 248 cash, 11 required items, Hủ thi 11/30, daily completed 1.
Read latencies were 230/110/93 ms. This is not a <=150-ms SLA pass.

The canonical r3 live run stopped after about 3.35 seconds at the prerequisite
gate, before the observer's maximum 20-second window. Backend warning:
QUEST_STATE_UNKNOWN, because the unlock binding is missing. The exact quest
remained 1714 at 11/30. Both published execution-audit samples recorded zero
walk actions; sampled position and cash stayed unchanged. The observer
unchecked LDPlayer-1 in its finally block. LDPlayer and game were not restarted.

Evidence:

- `qa/verify-sumon-v3-20261212/read-only-probe-r2.json`
- `qa/verify-sumon-v3-20261212/live-r3/session.json`
- `qa/verify-sumon-v3-20261212/live-r3/observations.jsonl`
- `qa/verify-sumon-v3-20261212/live-r3/logs.json`
- `qa/verify-sumon-v3-20261212/live-r3/stopped.json`
- `qa/verify-sumon-v3-20261212/screenshots/ui-check.json`
- `qa/verify-sumon-v3-20261212/screenshots/atfarm-r3.png`
- `qa/verify-sumon-v3-20261212/screenshots/ldplayer-r3.png`

The earlier `live/` run used r2. It is preserved separately and is not
attributed to the final r3 executable.

## Reference Findings And Unresolved Requirements

Static AutoKHT evidence `d0b72e02a766b862.json`, PCs 2906/2927, connects main
quest 761 with BuyShopItem(Phá Ma Chú, 10, Tổ Văn Đạt, Trương Đình).
This supports a supplier investigation, not a verified Sư Môn consumption rule.

`02505301ffdcfc86.json` includes the inaccessible-Giang-Tan information text,
with a suggestion to ask refugees in Thanh Do, followed by failed-route state.
It does not establish an unlock KTask or a threshold. No offset or threshold
was invented from the text. Static location evidence places Tổ Văn Đạt in
map 204, but current stock, exact shop option, currency and price remain unknown.

Full acceptance still needs:

- A verified main-quest/map-unlock binding and positive/negative live witnesses.
- Current-server supplier dialogue/stock/price/currency and purchase inventory/
  cash ACK, with insufficient-cash and full-bag cases.
- One high-level final-NPC movement mechanism, including exact reachability and
  map postconditions. Existing guarded waypoints remain in use.
- Matched before/after route benchmarks on the five requested routes. Short
  process samples from a blocked workflow cannot prove smoother movement or
  lower CPU/RAM use.
- An authoritative daily accepted counter, server day/reset and full 10/10
  acceptance/reward witness. These V2 gaps remain open.
- A new live witness for the earlier V2 exact-NPC-identity failure after the
  prerequisite gate is satisfied.

All unavailable live scenarios remain UNVERIFIED in SU_MON_V3_TEST_REPORT.json.
The active Sư Môn quest is retained and no new main-quest workflow is enabled
without the user's existing configuration.

## Artifacts And Git Scope

The four runtime catalogs are under `profiles/kht2/data/`, not duplicated here:
QUEST_PREREQUISITES.json, ITEM_ACQUISITION_CATALOG.json,
TRAVEL_COST_CATALOG.json and MAIN_QUEST_DEPENDENCIES.json.

This directory contains NAVIGATION_STATE_MACHINE.md,
NAVIGATION_COMMAND_TRACE.json, NAVIGATION_BENCHMARK_BEFORE_AFTER.json,
SU_MON_V3_FLOWCHART.html and SU_MON_V3_TEST_REPORT.json.

The manual HTML fallback passed browser checks at seven mobile/desktop widths;
390px and 1440px captures were visually inspected. This is not an Archify
showcase delivery: its candidate retained a route-crossing diagnostic after
the skill's bounded repairs. No Archify pass is claimed.

The repository began with substantial modified and untracked V2/core files.
The V3 milestone stages only dedicated new V3 modules/catalogs/docs/QA scripts.
Existing integration files remain in the working tree to avoid folding the
unrelated baseline into this commit. Test evidence therefore describes the
complete working tree, not a standalone clean checkout of the scoped commit.
Raw process logs, screenshots, profiles with account state, diagnostics and
binaries are not included in the milestone.
