use atfarm_contracts::{
    CharacterSnapshot, DeviceRecord, DeviceStatus, GoldAggregateSummary, Observation,
    ObservationQuality, ObservationSource, ServiceError,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const MIN_VERIFIED_OCR_CONFIDENCE: f64 = 0.85;

/// Parses a Level string from HUD or character panel (ATF-12-01, E2E-007).
/// Rejects ambiguous glyphs like O/0, l/1, missing digits, or out-of-range values.
pub fn parse_level_observation(
    raw_text: Option<&str>,
    confidence: f64,
    from_verified_badge_crop: bool,
    frame_id: Option<String>,
    observed_at: &str,
    evidence_ids: Vec<String>,
) -> Observation<u32> {
    let Some(raw) = raw_text else {
        return Observation::unknown("Không có văn bản OCR cho Level", observed_at);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Observation::unknown("Chuỗi Level rỗng", observed_at);
    }
    if confidence < MIN_VERIFIED_OCR_CONFIDENCE {
        return Observation::unknown(
            format!("Độ tin cậy OCR Level thấp ({confidence:.2})"),
            observed_at,
        );
    }

    // Check for ambiguous O/0 or I/l mixed with digits
    let lower = trimmed.to_lowercase();
    let stripped = if let Some(rest) = lower.strip_prefix("lv.") {
        rest.trim()
    } else if let Some(rest) = lower.strip_prefix("lv") {
        rest.trim()
    } else if let Some(rest) = lower.strip_prefix("cấp") {
        rest.trim()
    } else if let Some(rest) = lower.strip_prefix("cap") {
        rest.trim()
    } else if from_verified_badge_crop {
        trimmed
    } else {
        return Observation::unknown(
            format!("Thiếu nhãn Level hợp lệ trong '{trimmed}'"),
            observed_at,
        );
    };

    if stripped.is_empty() || !stripped.chars().all(|c| c.is_ascii_digit()) {
        return Observation::unknown(
            format!("Ký tự Level mơ hồ hoặc không phải số nguyên chuẩn: '{trimmed}'"),
            observed_at,
        );
    }

    match stripped.parse::<u32>() {
        Ok(lv) if (1..=250).contains(&lv) => Observation::verified(
            lv,
            ObservationSource::Screen,
            frame_id,
            observed_at,
            confidence,
            evidence_ids,
        ),
        _ => Observation::unknown(
            format!("Giá trị Level nằm ngoài phạm vi hợp lệ: '{trimmed}'"),
            observed_at,
        ),
    }
}

/// Formats a canonical decimal integer string into `vi-VN` dot-separated thousands (e.g. "128650" -> "128.650").
pub fn format_gold_vi_vn(canonical_decimal: &str) -> String {
    let clean = canonical_decimal.trim();
    if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_digit()) {
        return "—".to_string();
    }
    let bytes = clean.as_bytes();
    let mut out = String::with_capacity(bytes.len() + bytes.len() / 3);
    for (idx, &b) in bytes.iter().enumerate() {
        if idx > 0 && (bytes.len() - idx).is_multiple_of(3) {
            out.push('.');
        }
        out.push(b as char);
    }
    out
}

/// Parses and validates a Gold string into canonical decimal string and currency kind (ATF-12-02, ATF-V5-05, ATF-V5-09).
/// Supports exact 128-bit integer precision (> JS Number.MAX_SAFE_INTEGER 9007199254740991).
pub fn parse_gold_observation(
    raw_text: Option<&str>,
    confidence: f64,
    frame_id: Option<String>,
    observed_at: &str,
    evidence_ids: Vec<String>,
) -> (Observation<String>, Option<String>) {
    let Some(raw) = raw_text else {
        return (
            Observation::unknown("Không có văn bản OCR cho Vàng", observed_at),
            None,
        );
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (Observation::unknown("Chuỗi Vàng rỗng", observed_at), None);
    }
    if confidence < MIN_VERIFIED_OCR_CONFIDENCE {
        return (
            Observation::unknown(
                format!("Độ tin cậy OCR Vàng thấp ({confidence:.2})"),
                observed_at,
            ),
            None,
        );
    }

    // Reject negative signs or multiple distinct values
    if trimmed.contains('-') {
        return (
            Observation::unknown("Số vàng âm không hợp lệ", observed_at),
            None,
        );
    }

    let lower = trimmed.to_lowercase();
    let has_gold_label =
        lower.contains("vàng") || lower.contains("vang") || lower.contains("lượng") || lower.contains("luong");
    let has_conflicting_currency =
        lower.contains("xu") || lower.contains("ngân phiếu") || lower.contains("kim phiếu");

    if has_gold_label && has_conflicting_currency {
        return (
            Observation::unknown("Chuỗi chứa nhiều loại tiền tệ mơ hồ", observed_at),
            None,
        );
    }
    if !has_gold_label {
        return (
            Observation::unknown("Không nhận diện được nhãn tiền tệ Vàng/Lượng", observed_at),
            None,
        );
    }

    // Extract token containing digits and optional grouping separators (. or ,)
    let mut number_tokens = Vec::new();
    for tok in trimmed.split_whitespace() {
        let cleaned_tok = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != ',');
        if cleaned_tok.chars().any(|c| c.is_ascii_digit()) {
            number_tokens.push(cleaned_tok);
        }
    }

    if number_tokens.len() != 1 {
        return (
            Observation::unknown("Có nhiều hơn một cụm số hoặc không có số vàng rõ ràng", observed_at),
            None,
        );
    }

    let num_tok = number_tokens[0];
    let canonical = match normalize_decimal_grouping(num_tok) {
        Some(c) => c,
        None => {
            return (
                Observation::unknown(
                    format!("Định dạng dấu phân cách hàng nghìn mơ hồ: '{num_tok}'"),
                    observed_at,
                ),
                None,
            )
        }
    };

    // Validate with u128 so values > 2^53 - 1 (9007199254740993) preserve exact integer precision (ATF-V5-09)
    let Ok(parsed_u128) = canonical.parse::<u128>() else {
        return (
            Observation::unknown("Số vàng vượt giới hạn u128 hoặc không hợp lệ", observed_at),
            None,
        );
    };

    let normalized_str = parsed_u128.to_string();
    (
        Observation::verified(
            normalized_str,
            ObservationSource::Screen,
            frame_id,
            observed_at,
            confidence,
            evidence_ids,
        ),
        Some("gold_standard".to_string()),
    )
}

fn normalize_decimal_grouping(token: &str) -> Option<String> {
    if token.chars().all(|c| c.is_ascii_digit()) {
        return Some(token.to_string());
    }
    let has_dot = token.contains('.');
    let has_comma = token.contains(',');
    if has_dot && has_comma {
        return None; // Ambiguous mixed separators
    }
    let sep = if has_dot { '.' } else { ',' };
    let groups: Vec<&str> = token.split(sep).collect();
    if groups.is_empty() || groups[0].is_empty() || groups[0].len() > 3 {
        return None;
    }
    if !groups[0].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    for g in &groups[1..] {
        if g.len() != 3 || !g.chars().all(|c| c.is_ascii_digit()) {
            return None; // Must be exact 3-digit thousands groups
        }
    }
    Some(groups.concat())
}

/// Computes Online Gold Aggregate with provenance, TTL freshness, currency matching, and character deduplication
/// (Section 03.2, Section 17, ATF-V5-06, ATF-V5-07, ATF-V5-09).
pub fn aggregate_online_gold(
    devices: &[DeviceRecord],
    snapshots: &HashMap<String, CharacterSnapshot>,
    now_epoch_sec: i64,
    ttl_seconds: u64,
) -> GoldAggregateSummary {
    let online_devices: Vec<&DeviceRecord> = devices
        .iter()
        .filter(|d| d.status == DeviceStatus::Online)
        .collect();
    let eligible_online_count = online_devices.len();

    let mut sum: u128 = 0;
    let mut verified_count: usize = 0;
    let mut seen_characters: HashSet<String> = HashSet::new();
    let target_currency = "gold_standard";

    for dev in &online_devices {
        let Some(snap) = snapshots.get(&dev.id) else {
            continue;
        };
        if snap.session_generation != dev.generation {
            continue;
        }
        if snap.gold.quality != ObservationQuality::Verified {
            continue;
        }
        if snap.currency_kind.as_deref() != Some(target_currency) {
            continue;
        }
        // Check TTL freshness
        if let Ok(obs_dt) = chrono::DateTime::parse_from_rfc3339(&snap.gold.observed_at) {
            let age = now_epoch_sec.saturating_sub(obs_dt.timestamp());
            if age > ttl_seconds as i64 {
                continue;
            }
        }
        // Deduplicate by character_key if known
        if let Some(ref char_key) = snap.character_key {
            if !char_key.is_empty() && !seen_characters.insert(char_key.clone()) {
                continue;
            }
        }
        if let Some(ref val_str) = snap.gold.value {
            if let Ok(val) = val_str.parse::<u128>() {
                sum = sum.saturating_add(val);
                verified_count += 1;
            }
        }
    }

    if verified_count == 0 {
        let coverage_label = if eligible_online_count > 0 {
            format!("Tổng vàng online (0/{eligible_online_count}): —")
        } else {
            "Tổng vàng online: —".to_string()
        };
        return GoldAggregateSummary {
            total_decimal: None,
            formatted_vi_vn: "—".to_string(),
            verified_count: 0,
            eligible_online_count,
            currency_kind: None,
            coverage_label,
        };
    }

    let total_str = sum.to_string();
    let formatted = format_gold_vi_vn(&total_str);
    let coverage_label = if verified_count < eligible_online_count {
        format!("Tổng vàng online ({verified_count}/{eligible_online_count}): {formatted}")
    } else {
        format!("Tổng vàng online: {formatted}")
    };

    GoldAggregateSummary {
        total_decimal: Some(total_str),
        formatted_vi_vn: formatted,
        verified_count,
        eligible_online_count,
        currency_kind: Some(target_currency.to_string()),
        coverage_label,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceSortField {
    Level,
    Gold,
}

/// Numerically sorts device IDs by Level or Gold; Unknown values always sort last (ATF-V5-08).
pub fn sort_devices_numeric(
    devices: &[DeviceRecord],
    snapshots: &HashMap<String, CharacterSnapshot>,
    field: DeviceSortField,
    ascending: bool,
) -> Vec<String> {
    let mut items: Vec<(String, Option<u128>)> = devices
        .iter()
        .map(|d| {
            let numeric_val = snapshots.get(&d.id).and_then(|snap| match field {
                DeviceSortField::Level => {
                    if snap.level.quality == ObservationQuality::Verified {
                        snap.level.value.map(|v| v as u128)
                    } else {
                        None
                    }
                }
                DeviceSortField::Gold => {
                    if snap.gold.quality == ObservationQuality::Verified {
                        snap.gold
                            .value
                            .as_ref()
                            .and_then(|s| s.parse::<u128>().ok())
                    } else {
                        None
                    }
                }
            });
            (d.id.clone(), numeric_val)
        })
        .collect();

    items.sort_by(|a, b| match (a.1, b.1) {
        (Some(va), Some(vb)) => {
            if ascending {
                va.cmp(&vb)
            } else {
                vb.cmp(&va)
            }
        }
        (Some(_), None) => std::cmp::Ordering::Less, // Unknown always last
        (None, Some(_)) => std::cmp::Ordering::Greater, // Unknown always last
        (None, None) => a.0.cmp(&b.0),
    });

    items.into_iter().map(|(id, _)| id).collect()
}

/// Parses EXP string (e.g. "0(0.00%)/10" or "EXP: 45%") with unit verification (ATF-12-03).
pub fn parse_exp_observation(
    raw_text: Option<&str>,
    confidence: f64,
    frame_id: Option<String>,
    observed_at: &str,
    evidence_ids: Vec<String>,
) -> Observation<String> {
    let Some(raw) = raw_text else {
        return Observation::unknown("Không có văn bản EXP", observed_at);
    };
    let trimmed = raw.trim();
    if confidence < MIN_VERIFIED_OCR_CONFIDENCE || trimmed.is_empty() {
        return Observation::unknown("Độ tin cậy EXP thấp hoặc rỗng", observed_at);
    }
    let has_digit = trimmed.chars().any(|c| c.is_ascii_digit());
    let has_unit = trimmed.contains('%') || trimmed.contains('/');
    if !has_digit || !has_unit {
        return Observation::unknown(
            "Thanh EXP không có số hoặc tỷ lệ phần trăm rõ ràng",
            observed_at,
        );
    }
    Observation::verified(
        trimmed.to_string(),
        ObservationSource::Screen,
        frame_id,
        observed_at,
        confidence,
        evidence_ids,
    )
}

/// Parses HP string (e.g. "100/100" or "HP 850/1000") (ATF-12-04).
pub fn parse_hp_observation(
    raw_text: Option<&str>,
    confidence: f64,
    frame_id: Option<String>,
    observed_at: &str,
    evidence_ids: Vec<String>,
) -> (Observation<u32>, Option<u32>) {
    let Some(raw) = raw_text else {
        return (Observation::unknown("Không có văn bản HP", observed_at), None);
    };
    let trimmed = raw.trim();
    if confidence < MIN_VERIFIED_OCR_CONFIDENCE || trimmed.is_empty() {
        return (Observation::unknown("HP bị che khuất hoặc độ tin cậy thấp", observed_at), None);
    };

    let clean = trimmed
        .trim_start_matches("HP")
        .trim_start_matches("hp")
        .trim_start_matches(':')
        .trim();
    if let Some((cur_s, max_s)) = clean.split_once('/') {
        if let (Ok(cur), Ok(max)) = (cur_s.trim().parse::<u32>(), max_s.trim().parse::<u32>()) {
            if max > 0 && cur <= max {
                return (
                    Observation::verified(
                        cur,
                        ObservationSource::Screen,
                        frame_id,
                        observed_at,
                        confidence,
                        evidence_ids,
                    ),
                    Some(max),
                );
            }
        }
    }
    (
        Observation::unknown(format!("Định dạng HP không hợp lệ: '{trimmed}'"), observed_at),
        None,
    )
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectorCandidate {
    pub selector_id: String,
    pub score: f64,
    pub x: u32,
    pub y: u32,
}

/// Evaluates visual selector candidates and rejects ambiguous ties (ATF-13-02).
pub fn resolve_unique_selector(
    candidates: &[SelectorCandidate],
    min_threshold: f64,
    min_margin: f64,
    correlation_id: &str,
) -> Result<SelectorCandidate, ServiceError> {
    let mut qualified: Vec<&SelectorCandidate> = candidates
        .iter()
        .filter(|c| c.score >= min_threshold)
        .collect();
    if qualified.is_empty() {
        return Err(ServiceError::new(
            "SELECTOR_NOT_FOUND",
            "Không tìm thấy phần tử UI nào đạt ngưỡng nhận diện",
            true,
            correlation_id,
        ));
    }
    qualified.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    if qualified.len() >= 2 && (qualified[0].score - qualified[1].score).abs() < min_margin {
        return Err(ServiceError::new(
            "SELECTOR_AMBIGUOUS_CANDIDATES",
            format!(
                "Có 2 ứng viên UI điểm tương đương ({:.3} vs {:.3}), từ chối thao tác",
                qualified[0].score, qualified[1].score
            ),
            false,
            correlation_id,
        ));
    }
    Ok(qualified[0].clone())
}

/// Marks a CharacterSnapshot stale if session generation changed or observation age > respective TTL seconds (ATF-12-05, ATF-13-04, ATF-V5-06).
pub fn expire_character_snapshot_if_needed(
    snap: &mut CharacterSnapshot,
    active_generation: u64,
    device_status: DeviceStatus,
    now_epoch_sec: i64,
    gold_ttl_seconds: u64,
    level_ttl_seconds: u64,
) {
    let is_offline_or_old_gen =
        device_status != DeviceStatus::Online || snap.session_generation != active_generation;

    let check_expired = |observed_at: &str, ttl: u64| -> bool {
        if is_offline_or_old_gen {
            return true;
        }
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(observed_at) {
            return now_epoch_sec.saturating_sub(dt.timestamp()) > ttl as i64;
        }
        false
    };

    if snap.level.quality == ObservationQuality::Verified
        && check_expired(&snap.level.observed_at, level_ttl_seconds)
    {
        snap.level.quality = ObservationQuality::Stale;
    }
    if snap.gold.quality == ObservationQuality::Verified
        && check_expired(&snap.gold.observed_at, gold_ttl_seconds)
    {
        snap.gold.quality = ObservationQuality::Stale;
    }
    if snap.hp.quality == ObservationQuality::Verified
        && check_expired(&snap.hp.observed_at, level_ttl_seconds)
    {
        snap.hp.quality = ObservationQuality::Stale;
    }
    if let Some(ref mut mp) = snap.mp {
        if mp.quality == ObservationQuality::Verified
            && check_expired(&mp.observed_at, level_ttl_seconds)
        {
            mp.quality = ObservationQuality::Stale;
        }
    }
    if snap.exp.quality == ObservationQuality::Verified
        && check_expired(&snap.exp.observed_at, level_ttl_seconds)
    {
        snap.exp.quality = ObservationQuality::Stale;
    }
    if let Some(ref mut silver) = snap.silver {
        if silver.quality == ObservationQuality::Verified
            && check_expired(&silver.observed_at, gold_ttl_seconds)
        {
            silver.quality = ObservationQuality::Stale;
        }
    }
    if let Some(ref mut map) = snap.map {
        if map.quality == ObservationQuality::Verified
            && check_expired(&map.observed_at, level_ttl_seconds)
        {
            map.quality = ObservationQuality::Stale;
        }
    }
    if let Some(ref mut cq) = snap.current_quest {
        if cq.quality == ObservationQuality::Verified
            && check_expired(&cq.observed_at, level_ttl_seconds)
        {
            cq.quality = ObservationQuality::Stale;
        }
    }
    if let Some(ref mut qp) = snap.quest_progress {
        if qp.quality == ObservationQuality::Verified
            && check_expired(&qp.observed_at, level_ttl_seconds)
        {
            qp.quality = ObservationQuality::Stale;
        }
    }
    if let Some(ref mut inv) = snap.inventory_summary {
        if inv.quality == ObservationQuality::Verified
            && check_expired(&inv.observed_at, level_ttl_seconds)
        {
            inv.quality = ObservationQuality::Stale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_level_and_gold_parsing_and_precision_atf_12_01_atf_v5_05_atf_v5_09() {
        // Level valid & ambiguous O/0 rejected (ATF-12-01, E2E-007)
        let lv_ok = parse_level_observation(
            Some("Lv.10"),
            0.96,
            false,
            Some("frm-1".into()),
            "2026-11-26T08:00:00Z",
            vec!["ev-1".into()],
        );
        assert_eq!(lv_ok.quality, ObservationQuality::Verified);
        assert_eq!(lv_ok.value, Some(10));

        let lv_ambig = parse_level_observation(
            Some("Lv.1O"),
            0.96,
            false,
            Some("frm-1".into()),
            "2026-11-26T08:00:00Z",
            vec![],
        );
        assert_eq!(lv_ambig.quality, ObservationQuality::Unknown);
        assert_eq!(lv_ambig.value, None);

        // Gold precision > 2^53 - 1 (9007199254740993) (ATF-V5-09-T01)
        let (gold_big, curr) = parse_gold_observation(
            Some("Vàng: 9.007.199.254.740.993"),
            0.99,
            Some("frm-2".into()),
            "2026-11-26T08:00:00Z",
            vec!["ev-2".into()],
        );
        assert_eq!(gold_big.quality, ObservationQuality::Verified);
        assert_eq!(gold_big.value.as_deref(), Some("9007199254740993"));
        assert_eq!(curr.as_deref(), Some("gold_standard"));
        assert_eq!(
            format_gold_vi_vn("9007199254740993"),
            "9.007.199.254.740.993"
        );

        // Ambiguous currency or digits -> Unknown, never 0 (ATF-V5-05-T02)
        let (gold_bad, _) = parse_gold_observation(
            Some("Vàng: 12.34"),
            0.99,
            None,
            "2026-11-26T08:00:00Z",
            vec![],
        );
        assert_eq!(gold_bad.quality, ObservationQuality::Unknown);
        assert_eq!(gold_bad.value, None);
    }

    #[test]
    fn test_total_gold_coverage_and_numeric_sort_atf_v5_06_atf_v5_07_atf_v5_08() {
        let mk_dev = |id: &str, status: DeviceStatus, gen: u64| DeviceRecord {
            enabled_preference: false,
            armed: false,
            intent_revision: 1,
            id: id.to_string(),
            endpoint: format!("192.168.1.{gen}:5555"),
            label: id.to_string(),
            status,
            generation: gen,
            first_seen_at: "2026-11-26T08:00:00Z".to_string(),
            last_seen_at: None,
            identity_fingerprint: None,
            approved: true,
            capabilities: None,
        };

        let devices = vec![
            mk_dev("d1", DeviceStatus::Online, 1),
            mk_dev("d2", DeviceStatus::Online, 1),
            mk_dev("d3", DeviceStatus::Online, 1),
            mk_dev("d4", DeviceStatus::Offline, 1),
        ];

        let now_str = "2026-11-26T08:00:10Z";
        let now_ts = chrono::DateTime::parse_from_rfc3339(now_str)
            .unwrap()
            .timestamp();

        let mut snaps = HashMap::new();
        let mut s1 = CharacterSnapshot::unknown(1, now_str);
        s1.gold = Observation::verified(
            "12580".to_string(),
            ObservationSource::Screen,
            None,
            now_str,
            0.99,
            vec![],
        );
        s1.level = Observation::verified(100, ObservationSource::Screen, None, now_str, 0.99, vec![]);
        s1.currency_kind = Some("gold_standard".to_string());
        s1.character_key = Some("char_a".to_string());

        let mut s2 = CharacterSnapshot::unknown(1, now_str);
        s2.gold = Observation::verified(
            "45320".to_string(),
            ObservationSource::Screen,
            None,
            now_str,
            0.99,
            vec![],
        );
        s2.level = Observation::verified(9, ObservationSource::Screen, None, now_str, 0.99, vec![]);
        s2.currency_kind = Some("gold_standard".to_string());
        s2.character_key = Some("char_b".to_string());

        // d3 has unknown gold
        let s3 = CharacterSnapshot::unknown(1, now_str);

        // d4 is offline with prior gold 128650 (must be excluded from online total!)
        let mut s4 = CharacterSnapshot::unknown(1, now_str);
        s4.gold = Observation::verified(
            "128650".to_string(),
            ObservationSource::Screen,
            None,
            now_str,
            0.99,
            vec![],
        );
        s4.level = Observation::verified(1000, ObservationSource::Screen, None, now_str, 0.99, vec![]);
        s4.currency_kind = Some("gold_standard".to_string());

        snaps.insert("d1".to_string(), s1);
        snaps.insert("d2".to_string(), s2);
        snaps.insert("d3".to_string(), s3);
        snaps.insert("d4".to_string(), s4);

        let agg = aggregate_online_gold(&devices, &snaps, now_ts, 30);
        assert_eq!(agg.total_decimal.as_deref(), Some("57900"));
        assert_eq!(agg.formatted_vi_vn, "57.900");
        assert_eq!(agg.verified_count, 2);
        assert_eq!(agg.eligible_online_count, 3);
        assert_eq!(agg.coverage_label, "Tổng vàng online (2/3): 57.900");

        // Numeric sort (9, 100, 1000, and Unknown last) (ATF-V5-08)
        let asc_ids = sort_devices_numeric(&devices, &snaps, DeviceSortField::Level, true);
        assert_eq!(asc_ids, vec!["d2", "d1", "d4", "d3"]);
        let desc_ids = sort_devices_numeric(&devices, &snaps, DeviceSortField::Level, false);
        assert_eq!(desc_ids, vec!["d4", "d1", "d2", "d3"]);
    }

    #[test]
    fn test_selector_ambiguity_atf_13_02() {
        let cands = vec![
            SelectorCandidate {
                selector_id: "btn_a".to_string(),
                score: 0.91,
                x: 100,
                y: 200,
            },
            SelectorCandidate {
                selector_id: "btn_b".to_string(),
                score: 0.90,
                x: 300,
                y: 200,
            },
        ];
        assert_eq!(
            resolve_unique_selector(&cands, 0.85, 0.05, "c1")
                .unwrap_err()
                .code,
            "SELECTOR_AMBIGUOUS_CANDIDATES"
        );
    }
}
