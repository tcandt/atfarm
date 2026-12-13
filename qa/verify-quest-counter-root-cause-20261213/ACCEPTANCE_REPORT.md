# Quest Counter Root Cause Investigation

Overall acceptance: **FAIL_INCOMPLETE**. This commit adds read-only diagnostic
probes and evidence. It does not fix the runtime counter, enable Task 742,
complete the quest, or claim progression to Level 76.

## Findings

The changed library digest alone does not explain the missing counter.
The full function ranges selected in the JSON receipt, including task-source,
KillerCondition, KTask getter and chat storage paths, are byte-identical in stock
`5707deb382eb6979af03504d5238dc7deb866385b4ae38d7637bf1cc6b219b5c`
and runtime
`e96f37bc06924a095b45299bace3bbdc1a346271bc4c2b5f671ac4f9b62ea12e`.
Live observations use the explicit `coexist_autokht_10384` profile and dynamic
ASLR base. Static equality does not establish that hooks or all runtime data
are equivalent.

Task 742 is present, but its primary and secondary condition lists are empty.
The same is true of observed Tasks 1714 and 756. The tracker formatter at
`0x9088F0` iterates these lists when producing progress grains; an empty list
cannot supply a KillerCondition counter.

The task-definition tree supplies the missing explanation for this native
condition path. `0x909330` calls lookup `0x905330` with `core+0x2AD4DC`,
copies a `0x1F4`-byte definition into source record `+0x58`, and materializes
its primary and secondary condition IDs using `0x908650`. That materializer
exits immediately on the first zero condition ID.

A separate pinned read-only probe traversed the actual definition tree,
checked the tree key against the definition task ID, and re-read the selected
node, tree header, core root, library mapping and PID. Definitions 742, 1714
and 756 each contain ten zero primary IDs and ten zero secondary IDs. These
match the active source records. The materializer, lookup and source reset
function ranges are also byte-identical between both library pins.

Thus the current task definition declares no native child condition to
instantiate. Re-reading a KillerCondition offset or treating tracker
`completed` as progress cannot fix this source. This establishes why this
native provider path has no binding; it does not establish that the game has
no other task-progress source.

The reusable QA commands are:

```text
cargo run --offline -p atfarm-runtime --example quest_definition_probe -- coexist_autokht_10384 <new-output.json> 742 1714 756
cargo run --offline -p atfarm-runtime --example quest_history_probe -- coexist_autokht_10384 <new-output.json>
```

Both require an explicit authorized library pin and refuse an existing output.
Neither registers a production objective binding.

The Sư Môn 11/30 value has a separate packed `KTask[3288]` binding. It is not
evidence of a child condition and cannot be reused for Task 742. A comparison
of all 5,000 KTask words across the manual kills changed only the indices
recorded in JSON; no changed word was bound to Task 742.

## Actual Message Source

The game UI's Hệ thống channel displayed Côn đồ 1/10 and 2/10 during
**MANUAL_QA**. The local screenshot was visually inspected. A bounded heap
search found copies, but their absolute addresses were not promoted to a reader.

Static tracing identified a game-owned history root:

```text
chat = ptr32(libMyGame_base + 0x1B1D5B4)
store = chat + 0x658
store.vptr = libMyGame_base + 0x147C5A0  (RTTI: KWndMessageListBox)
array = ptr32(store + 0x78)
count = i32(store + 0x7C)
capacity = i32(store + 0x80)
record = ptr32(array + index * 4)
length = u32(record + 0x54)
text = record + 0x264
```

The `0xBA8900 -> 0x9DE1C0` writer and the active text path
`0x9E12E0 -> 0x9DE1C0` substantiate these fields. The probe verified the live
vptr, bounds, terminators, root readback, PID and library mapping. It decoded
the historical 1/10 and 2/10 messages in order, under the record label
`nhắc nhở`, without OCR, game input or memory writes.

**A later read returned neither message while Task 742 was still active,
EXP was still 1846, and the game PID was unchanged.** The observed capacity
was 120; earlier captures show the messages moving toward the beginning as
new lines arrive. This is bounded display history, not a durable task counter.
Index order is not a server sequence number. Capture time is not receive time.

The retained messages do not contain an established Task ID, Objective ID,
target template ID, acceptance epoch or completion flag. Name/required-count
matching cannot close those gaps. Selecting the last or maximum historical
count would fail after eviction or a repeated quest. Consequently the probe
labels decoded values `UNBOUND_HISTORY_MESSAGE`, with
`authorizes_execution=false`; the production binding remains unchanged.

The current probe also re-reads the complete pointer array at the end of
capture, rejecting a history shift even if count and capacity remain 120.
A separate live read with this guard succeeded. This strengthens future
observations; it does not retrospectively provide the missing simultaneous
Game/RAM/ATFarm UI evidence.

## Reference Corrections

The earlier report's implication that AutoKHT only self-increments was too
broad. Existing `GameAPI.OnProcessNetMsg` analysis casts `TASK_REV*`, reads
`current/count/npcName`, and forwards them to ThuongHoiGoal and NhiemVuPhuGoal.
Those handlers also transform internal `config.tbData`; that internal value
is not automatically an exact game counter. This static reference has not
been verified on the current Oracle or for Task 742.

The old `KWndMessageListBox` cdef describes inline `LineNum/Message` fields.
It does not describe the storage writer and RTTI-checked layout above.
Old Oracle-internal offsets also cannot be transferred from its prior digest
to the current Oracle digest without verification.

A candidate native handler matching word offsets `+5/+7` was explicitly
rejected: its referenced live template reads "Bạn đã gia nhập kênh %s!".
It handles channel joining, not quest progress. The live received-packet
binding and the meaning of the old `TASK_REV` header remain unestablished.

The other `+5/+7` candidate, `0x9922A0`, calls `0x8D5C50`. Static tracing
shows that destination updates a separate keyed tree at
`KPlayer+0x434C/+0x4350/+0x4354`, with node key `+0x10` and an uninterpreted
14-byte payload at `+0x14`. A bounded read-only traversal observed count zero
and no nodes while Task 742 remained active. This observation supplies no
task binding; it does not establish the general meaning of that protocol.
The destination function is byte-identical between both pins.

## Verification And Limits

| Required milestone | Game message | RAM history | ATFarm UI | Three-way acceptance |
| --- | --- | --- | --- | --- |
| 1/10 | Observed in MANUAL_QA | Decoded later | UNKNOWN/10 | Not passed |
| 2/10 | Observed in MANUAL_QA | Decoded later | UNKNOWN/10 | Not passed |
| 3/10 | Observed in MANUAL_QA | Decoded later | UNKNOWN/10 | Not passed |
| 10/10 | Not obtained | Not obtained | Unverified | Not passed |

The latest read after the continuation observation showed Level 19,
EXP 1848, map 203 and Luyện công. No ATFarm kill, completion, turn-in or
next-task transition is credited. AutoKHT was absent and ATFarm's device
checkbox was off. No navigation or runtime safety code was changed.

All five offline gates exited zero, including 335 Rust tests, 38 frontend
tests and the zero-OCR regression. Cargo.lock retains the required hash.
Commands, source fingerprint and canonical executable digest are in JSON;
raw logs remain local. No new fixtures substitute for live verification.

Only ATFarm was closed for rebuilding and reopened afterwards. The game and
LDPlayer were not restarted. This does not verify restoration of a known
counter after map change, tool restart, task change or relogin.

Current-server clock and Vận Tiêu schedule applicability remain unverified.
Web searches returned no usable evidence; direct access to the candidate
public site timed out. No schedule clearance, PK change or timeout change was
made. The Windows screenshot helper initially failed with an expired-continuation
error, then recovered for game QA; post-build ATFarm window placement was not
visually verified.

The remaining work is to establish a received-progress source with exact
task/objective lifetime, then obtain contemporaneous 1/2/3/10 three-way proof,
map/restart/task-transition checks and completion/turn-in ACKs. The history
reader alone does not meet those requirements. Raw RAM, screenshots, binaries,
chat context and account data are excluded from the commit.

## Continuation Observation

After the 1/10 and 2/10 history lines were evicted, another normal UI
MANUAL_QA action produced "Tiến độ nhiệm vụ: Đã diệt Côn đồ 3/10".
The screenshot `screenshots/manual-system-3.png` was visually inspected and
saved locally; the pinned owned-history probe independently decoded 3/10.
EXP changed from 1846 to 1848, Task 742 remained active, and RAM still
reported Luyện công. All 5,000 KTask words were compared again; the only
changed indices were 2597, 3299 and 3461, with no verified task-counter
semantics. The production objective counter remained null.

This supplies another actual game observation, not three-way UI acceptance.
No offset, history maximum or kill-based increment was inserted into the
runtime. Task 742 completion, turn-in, 10/10, counter continuity and Level 76
remain unverified.

The Windows helper recovered after selecting fresh returned windows.
Automatic approval review rejected a menu-coordinate click because its
meaning was not established. That action was not retried or bypassed.
Subsequent QA used separately observed controls and the pinned read-only
probes. Controller checkbox isolation was checked again through the local
API.

The scoped commit contains only this investigation's probes, analysis script,
report generator and sanitized receipts. It does not commit the inherited
integration or claim that the full tested dirty workspace can be rebuilt from
this diagnostic commit alone.
