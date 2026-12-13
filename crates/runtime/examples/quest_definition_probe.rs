//! QA-only task-definition lookup, reconstructed from pinned 0x905330/0x909330.
//! No native function calls, game input, memory writes, or execution authorization.
use atfarm_contracts::TelemetryManifest;
use atfarm_device_adb::{AdbProcessMemoryClient, ProcessMemoryClient};
use atfarm_runtime::readers::{i32_at, ptr_at, roots::Roots, RamReader};
use std::{collections::BTreeSet, path::PathBuf};

#[tokio::main]
async fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("quest_definition_probe <explicit-pin> <new-output.json> <task-id>...".into());
    }
    let ids: Vec<i32> = args[2..]
        .iter()
        .map(|value| value.parse::<i32>().map_err(|error| error.to_string()))
        .collect::<Result<_, _>>()?;
    if ids.len() > 16 || ids.iter().any(|id| *id <= 0) {
        return Err("At most 16 positive task IDs are allowed".into());
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join(&args[1]);
    if output.exists() {
        return Err("Output exists; preserve earlier evidence".into());
    }
    let mut manifest = TelemetryManifest::from_json_value(
        &serde_json::from_slice(
            &std::fs::read(root.join("profiles/kht2/telemetry.json"))
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?,
    );
    manifest.apply_explicit_kht2_pin_profile(&args[0])?;
    let serial = "emulator-5556";
    let client = AdbProcessMemoryClient::new("C:/LDPlayer/LDPlayer9/adb.exe");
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
    let roots = Roots::resolve(&reader, true).await.ok_or("No roots")?;
    // 9093fe..909418 passes core+2ad4dc to 905330; its tree root is +4.
    let manager = roots.core + 0x2ad4dc;
    let header = reader.read(manager, 12).await.ok_or("No definition tree")?;
    let tree_root = ptr_at(&header, 4).ok_or("Definition tree is empty")?;
    let mut observations = Vec::new();
    for task_id in ids {
        let mut node = tree_root;
        let mut visited = BTreeSet::new();
        let mut found = None;
        while visited.len() < 64 {
            if !visited.insert(node) {
                return Err("Cycle in definition tree".into());
            }
            let bytes = reader.read(node, 0x208).await.ok_or("No tree node")?;
            let key = i32_at(&bytes, 0x10).ok_or("No definition key")?;
            if key == task_id {
                let definition = &bytes[0x14..];
                if i32_at(definition, 0) != Some(task_id) {
                    return Err("Tree key does not match definition task ID".into());
                }
                let primary = (0..10)
                    .map(|index| i32_at(definition, 4 + index * 4).ok_or("No primary ID"))
                    .collect::<Result<Vec<_>, _>>()?;
                let secondary = (0..10)
                    .map(|index| i32_at(definition, 0x2c + index * 4).ok_or("No secondary ID"))
                    .collect::<Result<Vec<_>, _>>()?;
                if reader.read(node, bytes.len()).await.as_ref() != Some(&bytes) {
                    return Err("Definition changed during capture".into());
                }
                found = Some(serde_json::json!({
                    "task_id": task_id,
                    "primary_condition_ids": primary,
                    "secondary_condition_ids": secondary,
                    "tree_key_matches_payload": true,
                    "current": null,
                    "authorizes_execution": false,
                }));
                break;
            }
            let child = if key < task_id { 4 } else { 0 };
            let Some(next) = ptr_at(&bytes, child) else {
                break;
            };
            node = next;
        }
        if visited.len() == 64 && found.is_none() {
            return Err("Definition traversal exceeded budget".into());
        }
        observations.push(serde_json::json!({
            "requested_task_id": task_id,
            "nodes_read": visited.len(),
            "definition": found,
        }));
    }
    // 9922a0 -> 8d5c50 writes a separate keyed structure at P+434c.
    // Payload meaning is unknown; record it only as diagnostic bytes.
    let update_header = reader
        .read(roots.player + 0x434c, 12)
        .await
        .ok_or("No structured-update header")?;
    let update_count = i32_at(&update_header, 8).ok_or("No structured-update count")?;
    if !(0..=256).contains(&update_count) {
        return Err("Structured-update tree exceeds QA budget".into());
    }
    let mut pending: Vec<u64> = ptr_at(&update_header, 4).into_iter().collect();
    let mut update_seen = BTreeSet::new();
    let mut update_nodes = Vec::new();
    while let Some(address) = pending.pop() {
        if !update_seen.insert(address) || update_seen.len() > update_count as usize {
            return Err("Structured-update tree count or cycle mismatch".into());
        }
        let bytes = reader
            .read(address, 0x24)
            .await
            .ok_or("No structured-update node")?;
        for offset in [0, 4] {
            if let Some(child) = ptr_at(&bytes, offset) {
                pending.push(child);
            }
        }
        update_nodes.push(serde_json::json!({
            "key": i32_at(&bytes, 0x10),
            "uninterpreted_payload_hex": bytes[0x14..0x22].iter()
                .map(|value| format!("{value:02x}")).collect::<String>(),
            "task_binding": null,
        }));
        if reader.read(address, bytes.len()).await.as_ref() != Some(&bytes) {
            return Err("Structured-update node changed during capture".into());
        }
    }
    if update_seen.len() != update_count as usize
        || reader.read(roots.player + 0x434c, 12).await.as_ref() != Some(&update_header)
    {
        return Err("Structured-update tree changed or has missing nodes".into());
    }
    if reader.read(manager, 12).await.as_ref() != Some(&header)
        || Roots::resolve(&reader, true).await.map(|value| value.core) != Some(roots.core)
        || client.pidof(serial, &manifest.target_package).await? != Some(pid)
        || client
            .find_library_mapping(serial, pid, &manifest.native_library)
            .await?
            .as_ref()
            != Some(&mapping)
    {
        return Err("Definition tree, core, mapping, or process changed".into());
    }
    client.reset_device_stream(serial).await;
    let report = serde_json::json!({
        "mode": "MANUAL_QA_READ_ONLY_DEFINITION",
        "game_actions": 0, "pin_profile": args[0], "sha256": hash, "pid": pid,
        "observed_at_ms": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).map_err(|error| error.to_string())?.as_millis(),
        "source": "905330 copies tree node+0x14 (0x1f4 bytes); 909330 copies to source+0x58",
        "condition_materializer": "908650 stops at the first zero condition ID",
        "observations": observations,
        "separate_structured_update_tree": {
            "source": "9922a0 -> 8d5c50; P+434c/+4350/+4354",
            "count": update_count, "nodes": update_nodes,
            "semantics": "UNVERIFIED; not an objective counter",
        },
        "limitation": "Definition metadata is not live progress or server completion state",
    });
    std::fs::write(
        output,
        serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    println!("Saved pinned read-only task definitions; no progress binding created");
    Ok(())
}
