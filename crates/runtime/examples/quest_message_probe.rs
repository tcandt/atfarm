//! QA-only bounded search for observed quest messages. Never authorizes execution.
use atfarm_contracts::TelemetryManifest;
use atfarm_device_adb::{AdbProcessMemoryClient, ProcessMemoryClient};
use atfarm_runtime::readers::{ptr_at, u32_at, RamReader};
use std::path::PathBuf;

const CHUNK: usize = 16_384;
const TCVN_PREFIX: &[u8] = b"Ti\xd5n \xae\xe9 nhi\xd6m v\xf4:";
const UTF8_PREFIX: &[u8] = "Tiến độ nhiệm vụ:".as_bytes();

#[tokio::main]
async fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(3..=4).contains(&args.len()) {
        return Err(
            "quest_message_probe <explicit-pin> <new-output.json> <max-MiB> [prior-search.json]"
                .into(),
        );
    }
    let budget = if args[2] == "chat-centre" {
        1
    } else {
        args[2].parse::<usize>().map_err(|e| e.to_string())?
    };
    if !(1..=512).contains(&budget) {
        return Err("Budget must be 1..512 MiB".into());
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join(&args[1]);
    if output.exists() {
        return Err("Output exists; preserve earlier observations".into());
    }
    let raw = std::fs::read_to_string(root.join("profiles/kht2/telemetry.json"))
        .map_err(|e| e.to_string())?;
    let mut manifest =
        TelemetryManifest::from_json_value(&serde_json::from_str(&raw).map_err(|e| e.to_string())?);
    manifest.apply_explicit_kht2_pin_profile(&args[0])?;
    let client = AdbProcessMemoryClient::new("C:/LDPlayer/LDPlayer9/adb.exe");
    let serial = "emulator-5556";
    let pid = client
        .pidof(serial, &manifest.target_package)
        .await?
        .ok_or("No game PID")?;
    let mapping = client
        .find_library_mapping(serial, pid, &manifest.native_library)
        .await?
        .ok_or("No game library mapping")?;
    let hash = client
        .sha256_file_cached("ld-1", serial, &mapping.lib_path)
        .await?;
    if !manifest.is_sha256_allowed(&hash) {
        return Err("Pin rejected before RAM reads".into());
    }
    if args[2] == "chat-centre" {
        // a7f5a0 factory: PIC GOT 14c43a0 + 6453a4; RTTI-derived vtable.
        let reader = RamReader::new(&client, serial, pid, mapping.base_va);
        let slot = reader
            .read(mapping.base_va + 0x1b09744, 4)
            .await
            .ok_or("No chat slot")?;
        let chat = ptr_at(&slot, 0).ok_or("Chat window has not been created")?;
        let header = reader.read(chat, 0x600).await.ok_or("No chat header")?;
        if u32_at(&header, 0).map(u64::from) != Some(mapping.base_va + 0x147f7e8) {
            return Err("Chat vtable mismatch".into());
        }
        let mut fields = Vec::new();
        for channel in 0..5 {
            // a7faeb..a7fb28 reads the selected channel's libc++ string.
            let offset = 0x18c + channel * 0xcc;
            let string_header = &header[offset..offset + 12];
            let (address, length) = if string_header[0] & 1 != 0 {
                (
                    ptr_at(string_header, 8).ok_or("Invalid chat string pointer")?,
                    u32_at(string_header, 4).ok_or("No chat string length")? as usize,
                )
            } else {
                (chat + offset as u64 + 1, usize::from(string_header[0] >> 1))
            };
            if length > 65_536 {
                return Err("Chat string budget exceeded".into());
            }
            let mut found = Vec::new();
            if length > 0 {
                let bytes = reader
                    .read(address, length)
                    .await
                    .ok_or("Unreadable chat string")?;
                for prefix in [TCVN_PREFIX, UTF8_PREFIX] {
                    for (at, window) in bytes.windows(prefix.len()).enumerate() {
                        if window != prefix {
                            continue;
                        }
                        let tail = &bytes[at..(at + 192).min(bytes.len())];
                        let end = tail
                            .iter()
                            .position(|b| matches!(b, 0 | b'\r' | b'\n'))
                            .unwrap_or(tail.len());
                        found.push(serde_json::json!({
                            "string_offset": at,
                            "bytes_hex": tail[..end].iter().map(|v| format!("{v:02x}"))
                                .collect::<String>(),
                        }));
                    }
                }
            }
            if reader.read(chat + offset as u64, 12).await.as_deref() != Some(string_header) {
                return Err("Chat string changed during read".into());
            }
            fields.push(serde_json::json!({
                "channel_index": channel, "string_address": address,
                "string_length": length, "progress_fragments": found,
            }));
        }
        if reader.read(mapping.base_va + 0x1b09744, 4).await.as_ref() != Some(&slot)
            || client.pidof(serial, &manifest.target_package).await? != Some(pid)
        {
            return Err("Chat root or game session changed".into());
        }
        client.reset_device_stream(serial).await;
        let report = serde_json::json!({
            "mode": "MANUAL_QA_READ_ONLY_CHAT_ROOT", "game_actions": 0,
            "sha256": hash, "pid": pid, "base_va": mapping.base_va,
            "chat_root_rva": "0x1b09744", "vtable_rva": "0x147f7e8",
            "selected_channel": u32_at(&header, 0x188), "fields": fields,
            "limitations": ["Rendered chat fragments remain unbound to a task and may be historical."],
        });
        std::fs::write(
            output,
            serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        println!("Saved pinned read-only chat-root observations");
        return Ok(());
    }
    if let Some(prior_path) = args.get(3) {
        let prior: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(prior_path)).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if prior["sha256"].as_str() != Some(&hash)
            || prior["pid"].as_u64() != Some(u64::from(pid))
            || prior["base_va"].as_u64() != Some(mapping.base_va)
        {
            return Err("Prior search belongs to a different session or pin".into());
        }
        let matches = prior["matches"].as_array().ok_or("No prior matches")?;
        if matches.len() > 1024 {
            return Err("Prior match budget exceeded".into());
        }
        let mut contexts = Vec::new();
        for found in matches {
            let address = found["address"].as_u64().ok_or("Invalid prior address")?;
            if !(0x10100..0xfffe0000).contains(&address) {
                return Err("Invalid prior address".into());
            }
            let bytes = client
                .read_memory_batch(serial, pid, &[(address - 128, 512)])
                .await
                .map_err(|e| e.to_string())?
                .pop()
                .flatten();
            contexts.push(serde_json::json!({
                "message_address": address, "window_address": address - 128,
                "bytes_hex": bytes.map(|b| b.iter().map(|v| format!("{v:02x}"))
                    .collect::<String>()),
                "authority": "uninterpreted_diagnostic_context",
            }));
        }
        if client.pidof(serial, &manifest.target_package).await? != Some(pid) {
            return Err("Game session changed".into());
        }
        client.reset_device_stream(serial).await;
        let report = serde_json::json!({
            "mode": "MANUAL_QA_READ_ONLY_CONTEXT", "game_actions": 0,
            "sha256": hash, "pid": pid, "base_va": mapping.base_va,
            "prior_search": prior_path, "contexts": contexts,
            "limitations": ["Raw context has no inferred layout or task binding."],
        });
        std::fs::write(
            output,
            serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        println!("Saved bounded read-only message contexts");
        return Ok(());
    }
    let maps = client.read_proc_maps(serial, pid).await?;
    let mut spans = Vec::new();
    for line in maps.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.get(1) != Some(&"rw-p")
            || !(line.ends_with("[anon:libc_malloc]") || line.ends_with("[heap]"))
        {
            continue;
        }
        let (start, end) = fields[0].split_once('-').ok_or("Invalid mapping")?;
        let start = u64::from_str_radix(start, 16).map_err(|e| e.to_string())?;
        let end = u64::from_str_radix(end, 16).map_err(|e| e.to_string())?;
        if start >= 0x10000 && end <= 0xffff0000 && end > start {
            spans.push((start, (end - start) as usize));
        }
    }
    // Smaller allocations first; coverage is reported explicitly when budgeted.
    spans.sort_by_key(|(_, size)| *size);
    let available_bytes: usize = spans.iter().map(|(_, size)| *size).sum();
    let mut requests = Vec::new();
    let mut requested_bytes = 0;
    for (start, size) in spans {
        for offset in (0..size).step_by(CHUNK - 256) {
            let length = (size - offset).min(CHUNK);
            if requested_bytes + length > budget * 1024 * 1024 {
                break;
            }
            requests.push((start + offset as u64, length));
            requested_bytes += length;
        }
    }
    let mut matches = Vec::new();
    let mut read_bytes = 0;
    let mut unreadable_chunks = 0;
    for batch in requests.chunks(64) {
        if client.pidof(serial, &manifest.target_package).await? != Some(pid)
            || client
                .find_library_mapping(serial, pid, &manifest.native_library)
                .await?
                .as_ref()
                != Some(&mapping)
        {
            return Err("Game session or mapping changed; discard capture".into());
        }
        let rows = client
            .read_memory_batch(serial, pid, batch)
            .await
            .map_err(|e| e.to_string())?;
        if rows.len() != batch.len() {
            return Err("Incomplete read batch".into());
        }
        for ((address, length), bytes) in batch.iter().zip(rows) {
            let Some(bytes) = bytes.filter(|b| b.len() == *length) else {
                unreadable_chunks += 1;
                continue;
            };
            read_bytes += bytes.len();
            for (encoding, prefix) in [("tcvn3", TCVN_PREFIX), ("utf8", UTF8_PREFIX)] {
                for (offset, window) in bytes.windows(prefix.len()).enumerate() {
                    if window != prefix {
                        continue;
                    }
                    let tail = &bytes[offset..(offset + 256).min(bytes.len())];
                    let end = tail.iter().position(|b| *b == 0).unwrap_or(tail.len());
                    matches.push(serde_json::json!({
                        "address": address + offset as u64,
                        "encoding": encoding,
                        "bytes_hex": tail[..end].iter().map(|b| format!("{b:02x}"))
                            .collect::<String>(),
                        "nul_terminated": end < tail.len(),
                    }));
                    if matches.len() > 1024 {
                        return Err("Match budget exhausted".into());
                    }
                }
            }
        }
    }
    client.reset_device_stream(serial).await;
    let report = serde_json::json!({
        "mode": "MANUAL_QA_READ_ONLY_SEARCH", "game_actions": 0,
        "authority": "byte_pattern_observation_only",
        "pin_profile": args[0], "sha256": hash, "pid": pid, "base_va": mapping.base_va,
        "observed_at_ms": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis(),
        "scope": "native malloc/heap mappings only; no raw heap persisted",
        "available_bytes": available_bytes, "requested_bytes": requested_bytes,
        "read_bytes": read_bytes, "unreadable_chunks": unreadable_chunks,
        "coverage": if requested_bytes < available_bytes { "budget_limited" } else { "selected_mappings" },
        "matches": matches,
        "limitations": [
            "A matched string is not proof of current task ownership or a stable reader.",
            "No task ID, objective ID, target ID or freshness is inferred from its address.",
            "Copies and stale chat history may coexist; this cannot authorize Auto.",
        ],
    });
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        &output,
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!("Saved bounded read-only quest-message observations");
    Ok(())
}
