//! QA-only observation of game-owned chat history. This never authorizes Auto.
use atfarm_contracts::TelemetryManifest;
use atfarm_device_adb::{AdbProcessMemoryClient, ProcessMemoryClient};
use atfarm_runtime::{
    memory_provider::decode_tcvn3_to_utf8,
    readers::{i32_at, ptr_at, u32_at, RamReader},
};
use std::path::PathBuf;

// ba95f0/ba7af0: PIC GOT 14c43a0 + 659214.
const CHAT_ROOT_RVA: u64 = 0x1b1d5b4;
// ba8900 -> 9de1c0; active text_insert 9e12e0 reaches the same store.
const STORE_OFFSET: u64 = 0x658;
const PREFIX: &[u8] = b"Ti\xd5n \xae\xe9 nhi\xd6m v\xf4:";
const MESSAGE_LIST_VPTR_RVA: u64 = 0x147c5a0;

fn kill_message_fields(text: &str) -> Option<serde_json::Value> {
    let body = text.strip_prefix("Tiến độ nhiệm vụ: Đã diệt ")?;
    let (target, fraction) = body.rsplit_once(' ')?;
    let (current, required) = fraction.split_once('/')?;
    if target.is_empty()
        || !current.bytes().all(|b| b.is_ascii_digit())
        || !required.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let current = current.parse::<u32>().ok()?;
    let required = required.parse::<u32>().ok()?;
    if required == 0 || current > required {
        return None;
    }
    Some(serde_json::json!({
        "target_label": target, "reported_current": current, "reported_required": required,
        "task_id": null, "objective_id": null, "target_template_id": null,
        "binding_status": "UNBOUND_HISTORY_MESSAGE",
        "authorizes_execution": false,
    }))
}

#[tokio::main]
async fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("quest_history_probe <explicit-pin> <new-output.json>".into());
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join(&args[1]);
    if output.exists() {
        return Err("Output exists; preserve earlier observations".into());
    }
    let mut manifest = TelemetryManifest::from_json_value(
        &serde_json::from_slice(
            &std::fs::read(root.join("profiles/kht2/telemetry.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?,
    );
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
        .ok_or("No library mapping")?;
    let hash = client
        .sha256_file_cached("ld-1", serial, &mapping.lib_path)
        .await?;
    if !manifest.is_sha256_allowed(&hash) {
        return Err("Pin rejected before RAM reads".into());
    }
    let reader = RamReader::new(&client, serial, pid, mapping.base_va);
    // 9355b3: GOT[-24cc] resolves to RVA 1b1fa18, then +28f00.
    let receive_template = reader
        .read(mapping.base_va + 0x1b48918, 256)
        .await
        .map(|bytes| decode_tcvn3_to_utf8(&bytes));
    let root_slot = reader
        .read(mapping.base_va + CHAT_ROOT_RVA, 4)
        .await
        .ok_or("No chat root slot")?;
    let chat = ptr_at(&root_slot, 0).ok_or("Chat root is null")?;
    let store = chat + STORE_OFFSET;
    let header = reader.read(store, 0x94).await.ok_or("No history header")?;
    if u32_at(&header, 0).map(u64::from) != Some(mapping.base_va + MESSAGE_LIST_VPTR_RVA) {
        return Err("KWndMessageListBox vptr mismatch".into());
    }
    let count = i32_at(&header, 0x7c).ok_or("No history count")?;
    let capacity = i32_at(&header, 0x80).ok_or("No history capacity")?;
    if !(0..=1024).contains(&count) || !(count..=1024).contains(&capacity) {
        return Err(format!(
            "History count/capacity rejected: {count}/{capacity}"
        ));
    }
    let pointers = if count == 0 {
        Vec::new()
    } else {
        reader
            .read(
                ptr_at(&header, 0x78).ok_or("Invalid history array")?,
                count as usize * 4,
            )
            .await
            .ok_or("Unreadable history array")?
    };
    let mut progress = Vec::new();
    for index in 0..count as usize {
        let address = ptr_at(&pointers, index * 4).ok_or("Invalid history entry")?;
        let record = reader
            .read(address, 0x58)
            .await
            .ok_or("Unreadable history entry")?;
        let length = u32_at(&record, 0x54).ok_or("No message length")? as usize;
        if length > 10_240 {
            return Err("History text exceeds read budget".into());
        }
        if length == 0 {
            continue;
        }
        let bytes = reader
            .read(address + 0x264, length + 1)
            .await
            .ok_or("Unreadable history text")?;
        if bytes.last() != Some(&0) {
            return Err("History text length/terminator mismatch".into());
        }
        if let Some(offset) = bytes.windows(PREFIX.len()).position(|p| p == PREFIX) {
            let tail = &bytes[offset..];
            let end = tail
                .iter()
                .position(|b| matches!(*b, 0 | b'\r' | b'\n'))
                .unwrap_or(tail.len());
            progress.push(serde_json::json!({
                "entry_index": index,
                "entry_address": address,
                "message_address": address + 0x264 + offset as u64,
                "message": decode_tcvn3_to_utf8(&tail[..end]),
                "decoded_observation": kill_message_fields(&decode_tcvn3_to_utf8(&tail[..end])),
                "sender_is_empty": record.first() == Some(&0),
                "record_label": decode_tcvn3_to_utf8(&record[..0x40]),
                "uninterpreted_argument_48": u32_at(&record, 0x48),
                "text_prefix_hex": bytes[..offset].iter()
                    .map(|v| format!("{v:02x}")).collect::<String>(),
                "text_offset": offset,
                "message_bytes": length,
            }));
        }
        if reader.read(address, 0x58).await.as_ref() != Some(&record) {
            return Err("History entry changed during capture".into());
        }
    }
    let after = reader
        .read(store, 0x94)
        .await
        .ok_or("No history readback")?;
    if !pointers.is_empty()
        && reader
            .read(
                ptr_at(&header, 0x78).ok_or("Invalid history array")?,
                pointers.len(),
            )
            .await
            .as_ref()
            != Some(&pointers)
    {
        return Err("History pointer array changed during capture".into());
    }
    if after.get(0x78..0x84) != header.get(0x78..0x84)
        || reader
            .read(mapping.base_va + CHAT_ROOT_RVA, 4)
            .await
            .as_ref()
            != Some(&root_slot)
        || client.pidof(serial, &manifest.target_package).await? != Some(pid)
        || client
            .find_library_mapping(serial, pid, &manifest.native_library)
            .await?
            .as_ref()
            != Some(&mapping)
    {
        return Err("History root, array, or game session changed".into());
    }
    client.reset_device_stream(serial).await;
    let report = serde_json::json!({
        "mode": "MANUAL_QA_READ_ONLY_HISTORY",
        "game_actions": 0,
        "pin_profile": args[0], "sha256": hash,
        "pid": pid, "base_va": mapping.base_va,
        "observed_at_ms": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis(),
        "root_rva": CHAT_ROOT_RVA,
        "store_vptr_rva": u32_at(&header, 0)
            .and_then(|v| u64::from(v).checked_sub(mapping.base_va)),
        "count": count, "capacity": capacity,
        "receive_template_9355b3": receive_template,
        "progress_messages": progress,
        "limitations": [
            "History order is observed, but task identity and lifetime are not yet established.",
            "This is not an authoritative current objective counter and does not authorize Auto.",
        ],
    });
    std::fs::write(
        output,
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    println!("Saved pinned read-only history observation");
    Ok(())
}
