# Quest Target And Memory Progress

Overall acceptance: **FAIL_INCOMPLETE**. The safeguards, objective ownership,
unknown-counter display and bounded event stop passed their checks. Task 742
completion, live 1:1 kill-count verification and progression to Level 76 did not.

## Identity And Authority

The game quest panel identifies Task 742 as **Nhiệm vụ Thế giới / Nhiệm vụ
Khấu Chuẩn**: Xa Thái Quân requests punishment of 10 Côn đồ.
`profiles/kht2/kb/f11_tasks.json` independently contains that requirement.
Task 742 has no item objective. The resource entry requesting five Côn đồ
khẩu cung belongs to Task 743; neither its item identity nor a transition from
742 has been verified.

The static NPC template is 46, Kind 0. Historical pinned RAM evidence binds
Côn đồ to runtime template key 225986018. Neither value is the live instance
`dwID`; instance identity and pool index must be resolved afresh. A name or
position alone cannot authorize a target.

Current mapping:

| Field | Result | Authority |
| --- | --- | --- |
| Task | 742 | Pinned task-source record and quest panel QA |
| Objective | kill-con-do | Workflow v3 / quest catalog |
| Target | template 46 / key 225986018 | Static catalog plus historical pinned entity snapshot |
| Current count | UNKNOWN | No verified live counter binding |
| Required | 10 | Quest definition, not a recovered RAM counter |
| Completion | UNVERIFIED | No completion or turn-in ACK |
| Next task | UNKNOWN | No verified transition |

Read-only captures at the verified `P+0x97B4` layout found Task 742, 1714 and
756, each with zero condition pointers. Opening the quest panel for manual QA
did not populate those conditions. The existing AutoKHT projection's
`FightCountMonster / config.tbData` does not establish a game-owned counter.
No KTask index or offset was invented.

## Changes

- Shared objective reader requires exact task, condition index, event key,
  required count and coherent completion flag, or a fresh exact inventory tuple.
- Final combat dispatch checks the objective, training ACK, exact instance,
  slot, Kind 0, map, template key and catalog name. Unknown or complete
  objectives cannot authorize combat, including an explicit validation lease.
- Pickup requires an unfinished, matching COLLECT objective and exact object
  identity/item tuple. Task 742 does not authorize quest-item pickup.
- Combat ownership preserves an existing Sư Môn execution window independently
  of an observed suspended world quest.
- Rust supplies the row objective summary. The UI displays Task 742 as
  Côn đồ UNKNOWN/10; the independent Sư Môn 1714 counter remains 11/30.
  The unscoped duplicate target-name row was removed from the detail view.
- Event uncertainty has a 30-second observation budget on a verified safe map.
  With no verified executable alternative, it persists recovery and stops with
  `EVENT_ALTERNATIVE_UNAVAILABLE`. This does not implement an alternative quest
  or assert that Vận Tiêu has ended.
- Existing pathfinder implementation was not changed.

## Verification

All five required commands exited 0 on the final build. There were 335 Rust
tests and 38 frontend tests. Commands, source fingerprint, canonical executable
SHA-256 and the unchanged Cargo.lock SHA-256 are in `ACCEPTANCE_REPORT.json`.
Complete raw command output is retained locally in `final-gates/`.
The static zero-OCR/runtime regression remains passing.

Offline fixtures cover 1/10, 2/10 and 10/10, stopping at completion, conflicting
bindings, wrong templates, players/carts, collection identity, and cross-quest
ownership. These fixtures are **not** live game progress evidence.

The final canonical executable was tested exclusively with
`coexist_autokht_10384`. AutoKHT was absent, Luyện công was confirmed in every
fresh frame, and the bounded run ended in NEEDS_ATTENTION with no combat/loot
dispatch. This is **PASS_LIVE_SAFETY_ONLY**.

After restarting only ATFarm, the persisted Task 742 UNKNOWN/10 checkpoint and
pending recovery were unchanged, all checkboxes stayed off, and the game PID
was unchanged. This is **PASS_CHECKPOINT_RESTART_ONLY**. Map-change and game
relogin continuity were not exercised live.

The ATFarm and LDPlayer screenshots were manually inspected and kept locally
under `screenshots/`. They are QA evidence and are never inputs to automation.
Raw RAM captures, logs, screenshots and runtime database are not committed.
The UI was toggled again after the controlled trial and then paused. The report
records that later profile separately; the newer operator selection is preserved.

## Remaining Blockers

Live progress 1/10, 2/10 and 10/10 has not been obtained. No kill, quest
completion, turn-in, next-task ACK or Level 76 outcome is credited to ATFarm.
The character remains Level 19 at the observed safe map.

Server time and the official ten-faction schedule's applicability to the
current server/build are still unverified. The retained official guide alone
cannot grant event clearance. No executable alternative workflow currently
passes the catalog's evidence requirements.

Workflow v3 remains DRAFT, `execution_ready=false`, with a null progress
binding. Unlocking execution requires an authoritative counter and event
clearance; name matching, elapsed local time and stored checkpoints cannot
substitute for them.

The workspace inherited extensive tracked and untracked integration before
this task. The commit includes directly edited quest/telemetry modules,
contracts, their focused tests and sanitized QA material; other inherited
changes remain in place. It is not a claim that this milestone commit alone
reproduces the integrated executable from a clean checkout.
