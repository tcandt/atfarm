# ADR-0001 — Compact V5 Checkbox Auto Run & Process-Scoped Arming

- **Status:** Accepted (Blueprint v1.1)
- **Date:** 2026-11-26

## Context
ATFarm V5 replaces multi-panel dashboards and manual Start/Pause/Stop buttons with a single compact operator window (`660×720` DIP default, `520×580` DIP minimum).

## Decision
1. **Checkbox Auto Run as sole initiation surface (`ATF-V5-11`, `ATF-V5-12`):**
   - Device checkbox represents `armed` (process-scoped run authorization).
   - Task checkbox represents `enabled` (persisted task preference).
   - Ticking both in either order automatically triggers `Preflight -> Running` when eligibility conditions pass.
   - Unchecking the active task revokes that task's dispatch lease and advances to the next eligible task if the device remains armed.
   - Unchecking the device immediately revokes all dispatch for that device.
2. **Process-scoped `armed` (`ATF-V5-16`):**
   - `armed` never persists across application restarts or crashes. On launch, all devices start `armed = false` and any left-over non-terminal runs in SQLite are reconciled to `Blocked (INTERRUPTED_BY_RESTART)`.

## Consequences
- Eliminates accidental immediate execution upon app launch or after crash recovery.
- Simplifies the compact UI while maintaining strict cancellation guarantees in the Rust runtime service.
