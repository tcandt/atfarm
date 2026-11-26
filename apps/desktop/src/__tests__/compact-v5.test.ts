import { describe, expect, it } from "vitest";
import {
  CharacterSnapshot,
  DeviceRecord,
  computeOnlineGoldAggregate,
  createInitialRuntimeSnapshot,
  formatGoldViVn,
  sortDevicesNumeric,
} from "../contracts";

describe("ATFarm Compact V5 TypeScript Contracts & Gold Precision", () => {
  it("preserves exact integer precision beyond JS Number.MAX_SAFE_INTEGER (ATF-V5-05, ATF-V5-09)", () => {
    expect(formatGoldViVn("128650")).toBe("128.650");
    expect(formatGoldViVn("9007199254740993")).toBe("9.007.199.254.740.993");
    expect(formatGoldViVn(null)).toBe("—");
    expect(formatGoldViVn("")).toBe("—");
    expect(formatGoldViVn("-100")).toBe("—");
  });

  it("computes online gold total with partial coverage and excludes offline/stale/duplicate records (ATF-V5-06, ATF-V5-07)", () => {
    const now = new Date().toISOString();
    const nowMs = Date.parse(now);

    const devices: DeviceRecord[] = [
      {
        id: "d1",
        endpoint: "192.168.1.168:5555",
        label: "S7 #1",
        status: "online",
        approved: true,
        armed: false,
        enabledPreference: false,
        intentRevision: 1,
        generation: 1,
        firstSeenAt: now,
      },
      {
        id: "d2",
        endpoint: "192.168.1.169:5555",
        label: "S7 #2",
        status: "online",
        approved: false,
        armed: false,
        enabledPreference: false,
        intentRevision: 1,
        generation: 1,
        firstSeenAt: now,
      },
      {
        id: "d3",
        endpoint: "192.168.1.170:5555",
        label: "S7 #3 (Unknown gold)",
        status: "online",
        approved: false,
        armed: false,
        enabledPreference: false,
        intentRevision: 1,
        generation: 1,
        firstSeenAt: now,
      },
      {
        id: "d4",
        endpoint: "192.168.1.171:5555",
        label: "S7 #4 (Offline prior gold)",
        status: "offline",
        approved: false,
        armed: false,
        enabledPreference: false,
        intentRevision: 1,
        generation: 1,
        firstSeenAt: now,
      },
    ];

    const mkChar = (
      goldVal: string | null,
      quality: "verified" | "unknown" | "stale",
      levelVal: number | null,
      charKey: string
    ): CharacterSnapshot => ({
      level: {
        value: levelVal,
        quality: levelVal !== null ? "verified" : "unknown",
        source: "screen",
        observedAt: now,
        evidenceIds: [],
      },
      gold: {
        value: goldVal,
        quality,
        source: "screen",
        observedAt: now,
        evidenceIds: [],
      },
      hp: { value: null, quality: "unknown", source: "screen", observedAt: now, evidenceIds: [] },
      exp: { value: null, quality: "unknown", source: "screen", observedAt: now, evidenceIds: [] },
      name: { value: null, quality: "unknown", source: "screen", observedAt: now, evidenceIds: [] },
      currencyKind: "gold_standard",
      characterKey: charKey,
      sessionGeneration: 1,
    });

    const characters: Record<string, CharacterSnapshot> = {
      d1: mkChar("12580", "verified", 100, "char1"),
      d2: mkChar("45320", "verified", 9, "char2"),
      d3: mkChar(null, "unknown", null, "char3"),
      d4: mkChar("128650", "verified", 1000, "char4"),
    };

    const agg = computeOnlineGoldAggregate(devices, characters, nowMs, 30);
    expect(agg.totalDecimal).toBe("57900");
    expect(agg.formattedViVn).toBe("57.900");
    expect(agg.verifiedCount).toBe(2);
    expect(agg.eligibleOnlineCount).toBe(3);
    expect(agg.coverageLabel).toBe("Tổng vàng online (2/3): 57.900");

    // Numeric sorting places Unknown last regardless of asc/desc (ATF-V5-08)
    const asc = sortDevicesNumeric(devices, characters, "level", "asc");
    expect(asc.map((d) => d.id)).toEqual(["d2", "d1", "d4", "d3"]);

    const desc = sortDevicesNumeric(devices, characters, "level", "desc");
    expect(desc.map((d) => d.id)).toEqual(["d4", "d1", "d2", "d3"]);
  });

  it("initializes disarmed with Unknown level and gold (ATF-V5-16)", () => {
    const snap = createInitialRuntimeSnapshot();
    expect(snap.devices[0].armed).toBe(false);
    expect(snap.characters["dev-s7"].level.value).toBeNull();
    expect(snap.characters["dev-s7"].gold.value).toBeNull();
    expect(snap.goldAggregate.formattedViVn).toBe("—");
  });
});
