# Workflow And Acknowledgements

The active mission is checked before the new-acceptance cap. The tenth active
mission continues through hunting and turn-in. Without an active mission,
completed 10/10 stops only Sư Môn; accepted 10/10 blocks another acceptance.
Unknown accepted count or server day blocks new acceptance and leaves other
runnable workflows available to the existing scheduler.

| Implemented phase | Input / entry | Exit evidence | Bound / failure |
|---|---|---|---|
| SYNC_PLAYER | Pinned coherent InGame snapshot | Verified screen/root identity | No action on unknown |
| SYNC_DAILY_COUNTER | No active quest | Accepted/completed/day known | Unknown blocks new acceptance |
| READ_QUEST / EXECUTE_QUEST | Active mission with RAM progress | Progress changes / complete | Existing target/route budgets |
| ACCEPT_QUEST / VERIFY_ACCEPT | Reviewed accept option, daily allowed | Active mission appears | 15s, no repeated accept click |
| RETURN_TO_SCHOOL | Required count reached | Current map / exact NPC / dialog | Existing Dijkstra and bounded fallback |
| SUBMIT_QUEST / VERIFY_REWARD | Reviewed turn-in option | Bound quest disappears, completed +1, contribution rises | 15s, no repeated turn-in click |
| DAILY_COMPLETED | No active quest, completed 10 | Fresh RAM on a later run | No local reset assumption |
| RECOVERY / PAUSED | Unknown, failed precondition or cap | Fresh verified state / operator action | Existing fail-closed path |

The contract declares the remaining requested FSM phase vocabulary for future
completion. INIT, CHECK_ACTIVE_QUEST, CHECK_DAILY_LIMIT, CLASSIFY_QUEST,
VALIDATE_TARGET, VERIFY_PROGRESS, CHECK_COMPLETION and PLAN_RETURN_ROUTE are not
all separate persisted execution states yet. Do not interpret the enum as full
implementation of every requested subtype.

Reward history contains only observed acknowledgements in this process session,
bounded to 10 entries. It is not a reconstructed complete server-day history.
Changing character/process/base/day discards pending ACKs and session history.
No RAM write, OCR, screen-coordinate automation or binary patch is added.

Three observed target deaths without quest credit stop repeated hunting with
`QUEST_TARGET_NO_CREDIT`. Pool disappearance is not a death witness and does not
authorize exclusion of official targets. Progress credit alone is not kill
attribution. Shared-party or ambiguous observations cannot certify target mapping.

Return routes reuse the existing navigator: own-school direct approach, other-school
reviewed exit, city envoy, or verified multi-map graph. Missing skills/charms and
unknown NPC dialogue are never manufactured as fallback methods.

An exhausted ActionPoint now routes toward the catalog-backed hunting destination.
It only falls back to the master when that destination is unknown. On the observed
incomplete master page, the exact continue-hunt choice requires an active incomplete
mission, matching RAM progress, own-master speaker/map and the complete reviewed
three-option page. Cancellation and paid completion are not authorized.
