# Quest Progress Runtime Integration

Acceptance: **FAIL_INCOMPLETE**. Task 742 still has no authoritative progress
binding. No Task 742 completion, turn-in, next quest, Level 76 or PASS_AUTO is
claimed.

## Implemented And Observed

The production memory provider now reads the previously verified game-owned
history layout. It validates the pinned vptr, pointer bounds, text lengths and
terminators, and re-reads the selected text, record headers, entire pointer array
and root. It emits structured candidate observations without raw chat, sender
names or addresses. A one-second refresh cache does not invent receive times.

Objective Tracker distinguishes VERIFIED_PROGRESS, OBSERVED_PROGRESS,
STALE_PROGRESS, UNBOUND_PROGRESS, UNKNOWN and CONFLICT. Unbound history can
provide candidate evidence references only. It cannot populate current_count,
last_confirmed_count or observed_ui_count, select a maximum/latest counter, or
authorize combat. Old references expire; cached confirmations are cleared when
character identity or integrity changes. Existing counter bindings and dispatch
guards remain in force.

A separate transactional SQLite evidence table preserves unbound observations
without inserting them into execution progress. A read-only MANUAL_QA host
session uses the actual provider and telemetry hub while the device checkbox is
disabled. It does not instantiate an action driver or Auto loop. Its checkpoints
have no persistent character identity and cannot authorize resume.

The canonical executable was built and launched with
`--manual-qa=ld-1,emulator-5556`. Its UI, localhost snapshot and SQLite checkpoint
were inspected. The live session used explicit `coexist_autokht_10384`, verified
runtime digest `e96f37bc06924a095b45299bace3bbdc1a346271bc4c2b5f671ac4f9b62ea12e`,
dynamic ASLR and an unchanged game PID. AutoKHT was absent; the ATFarm device
checkbox remained off. No gameplay input was sent during this initial
provider/restart verification; the later MANUAL_QA traversal is recorded below.

Actual live state: Task 742 active, Level 19, EXP 1848, map 200/Bien Kinh,
Luyen cong. The history reader succeeded, but the old 1/2/3 messages had been
evicted and no matching messages remained. Therefore the UI still showed
UNKNOWN/10. Independently bound Su Mon remained 11/30 VERIFIED_PROGRESS. SQLite
stored Task 742's null current count and required count 10. Evidence archive
rows were zero; nonempty archive persistence was verified only by regression,
not live.

Only ATFarm was restarted. The same read-only checks succeeded afterwards:
Task 742 stayed null/10 and the old checkpoint was not promoted into live
progress. This verifies restart behavior with an unbound counter, not continuity
of a known counter. The game and emulator were not restarted. Map/task transitions
and relogin were not exercised.

QA screenshots were visually inspected and kept locally under `screenshots/`.
They are not runtime inputs and are not committed. One initial window capture
returned unrelated content; no input was sent from it. Fresh selection recovered
the correct ATFarm window. A window drag outside the helper's coordinate bounds
was rejected without execution; final left-of-emulator placement was not verified.

## Source Interpretation

The prior definition-tree evidence remains decisive: Task 742 declares twenty
zero condition IDs, so the native materializer does not create KillerCondition.
No binding was forced onto that path.

Existing AutoKHT `OnProcessNetMsg` pseudocode casts TASK_REV and reads
current/count/npcName before forwarding to active ThuongHoiGoal and
NhiemVuPhuGoal. The extracted TASK_REV layout declares five uninterpreted bytes,
two uint16 counters and a name buffer. The reported 0x54 is its structure size,
not a verified packet opcode or Task ID. This reference supplies no established
Task 742 acceptance epoch.

The goal handlers log received counters but transform config.tbData into
current-minus-one or a completion sentinel. That table is internal goal state;
it must not be copied as an exact game counter. The source artifacts are:

- `mcp/workspace/mvmp_20_goals_logic/pseudocode/round2_conditional_275364f90f0a0383.md`,
  root.42 OnProcessNetMsg.
- `round2_conditional_72da0ce3b599ec6d.md`, root.16 HandleChatMessage.
- `round2_conditional_d0b72e02a766b862.md`, root.17 handler.

These historical Oracle internals have not been mapped onto current Oracle
9beb19f1. The game-history source lacks Task ID, Objective ID, target template,
receive time and acceptance identity. No historical line was imported into a
live counter.

An additional static caller comparison on the correct runtime pin confirmed
the full BA7E10 and BA91A0 history-store caller ranges match stock. This does not
establish a structured quest identity. A focused Ghidra decompile of BA7E10
timed out at the tool's 300-second boundary; its process/output was checked
separately rather than blindly rerunning the call.

The subsequent bounded `-noanalysis` inspection completed for both callers.
Ghidra rebased the ELF to 0x10000, so the selected provider addresses were
0xBB7E10 and 0xBB91A0. The first absolute-address output selected the wrong
function and is excluded. Corrected bodies format/distribute text and call the
shared history-store routine at provider address 0xBB8900. Neither inspection
established a Task ID or acceptance lifetime. Full FDE ranges and digest equality,
plus hashes of the corrected local decompilations, are recorded in JSON.

## Event Clock

The game UI identifies S21 Kim Quy and build v10384, but its displayed clock
has not been shown to originate from the game server. Static inspection of
exported timeGetTime at FD9170 on both pins shows gettimeofday plus a saved
initial baseline and elapsed-time arithmetic. That function is not an
established server clock.

The existing official ten-faction schedule evidence remains a guide, with empty
verified server/build bindings. This continuation obtained no new official
confirmation tying it to S21. Maps 205/604 stay guarded. In the safe city the
safety telemetry reports READY with event_status UNKNOWN; this is not clearance
for an affected route. No alternate quest with verified prerequisites was
available. No timeout, PK rule, schedule exception or Navigation code was changed.

## Verification

All five mandatory offline commands exited zero: Clippy, Rust tests (338),
frontend tests (39), frontend build and canonical host build. Cargo.lock retained
`c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de`.
Canonical executable:
`307ce89dbc768accf4fe9e06eee44bfa29145e39053967df2d35131eb69c5622`.
The original Clippy type-complexity error was fixed before the final full run.

Regression coverage checks coherent history reads, rejection of pointer/text
changes, unbound history never selecting max/latest progress, tracker identity
and age handling, separate SQLite persistence, and separate UI presentation.
Fixtures establish only those software properties.

`verify_quest_progress_runtime.py` recorded three fresh production snapshots,
checked controller isolation and actual library digest, and independently read
the checkpoint through SQLite mode=ro. It succeeded before and after restart
with the narrow label VERIFIED_OBSERVATION. Snapshot latencies included values
above 150 ms; the latency target is not claimed.

The inherited workspace contains extensive modified and untracked infrastructure.
The scoped integration commit does not include every inherited module/catalog.
These test receipts describe that workspace and do not establish that this
commit alone builds from a clean checkout.

## Missing Acceptance Evidence

Historical MANUAL_QA 1/10, 2/10 and 3/10 remain in the previous report, without
contemporaneous three-way acceptance. No new kills were credited here. Missing
work is the exact progress/lifetime binding, simultaneous Game/RAM/UI milestones
through 10/10, nonempty live archive verification, known-count map/restart/task
and relogin checks, completion/turn-in ACK and the actual next quest.

Remaining investigation includes the current received-progress producer and its
task lifetime, plus a server-derived clock and server-specific event evidence.
No claim is made that all possible permitted sources have been exhausted.

## Resumed Session

The resumed read-only verification initially failed. A local provider log
reported `MANUAL_QA_STOPPED_ON_CONTROLLER_OR_PIN_CHANGE`; the published snapshot
had become stale. No gameplay progress was inferred from that snapshot.
Only the canonical ATFarm process was reopened with the same MANUAL_QA arguments.
Three new provider samples passed the read-only integration check. The QA script
now reports explicit stale/observer/pin errors instead of an empty assertion.

Normal game UI input opened the map and selected the west-city gate. RAM
confirmed arrival on map 200 at map coordinates 153/168 in Luyen cong.
The outside map label returned the game's blocked-target message. A later
normal world-ground input did cross the west gate: the live provider and
ATFarm UI confirmed map 203, Task 742, Level 19 and Luyen cong. The target
pool contained Kind 0/template 225986018, including candidate dwID 10717.
No count was inferred from moving maps or from seeing that candidate.

Automatic approval review rejected the subsequent coordinate click to select
Con do because the screenshot did not establish an unambiguous hit on that
entity. The action was not executed or retried through another input/tool.
No combat or new kill milestone occurred. The gameplay portion now requires
approval of a concrete selection that resolves that ambiguity before resuming.
This is MANUAL_QA traversal evidence, not an ATFarm Navigation regression
result or a Task 742 progress milestone. No Navigation or event guard changed.

The initial final-map sampling attempt encountered the same snapshot twice.
The checker now waits at most five seconds for a newer provider timestamp
while still enforcing the original freshness limit; duplicate samples cannot
pass. This is bounded observation polling, not an Event Scheduler timeout fix.
