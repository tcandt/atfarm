# ADR-0002 — Canonical Decimal Gold Provenance, TTL, and Coverage Aggregation

- **Status:** Accepted (Blueprint v1.1)
- **Date:** 2026-11-26

## Context
JavaScript `Number` loses integer precision above `Number.MAX_SAFE_INTEGER` (`9007199254740991`), and unverified or offline gold values must never be conflated with zero or summed across incompatible currencies.

## Decision
1. **Canonical Decimal String & 128-bit Precision (`ATF-V5-05`, `ATF-V5-09`):**
   - Gold observations are transmitted across IPC and stored in SQLite as canonical decimal strings and validated/summed in Rust using `u128` (and `BigInt` in TypeScript).
2. **Fail-Closed Unknown & Stale Handling (`ATF-V5-06`, `ATF-V5-07`):**
   - Unknown gold is stored as SQL `NULL` and displayed as `—`, never `0`.
   - Default freshness TTL is `30` seconds; when a device goes offline or exceeds TTL, prior verified gold is marked `stale` and excluded from `Tổng vàng online`.
   - Partial online coverage displays `(verifiedCount/eligibleOnlineCount)`, e.g. `Tổng vàng online (2/3): 57.900`.
