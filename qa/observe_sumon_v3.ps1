param([int]$Seconds = 20, [string]$OutputDirectory = "$PSScriptRoot/verify-sumon-v3-20261212/live")
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
function Api([string]$Path) {
    $r = Invoke-RestMethod "http://127.0.0.1:4820/api/$Path" -TimeoutSec 15
    if (-not $r.ok) { throw "API rejected $Path" }
    return $r.data
}
if (@(Get-Process -ErrorAction SilentlyContinue | Where-Object ProcessName -match '^AutoKHT').Count) {
    throw 'Oracle controller isolation not established'
}
$device = @(Api 'spec01/devices') | Where-Object device_id -eq 'ld-1'
if ($device.enabled) { throw 'Expected unchecked device' }
$profile = Api 'spec01/profile?device_id=ld-1'
$tasks = @($profile.tasks | Where-Object enabled)
if ($tasks.Count -ne 1 -or $tasks[0].task_id -ne 'nv-sumon') { throw 'Expected only Sumon enabled' }
if ($profile.extensions.kht2_pin_profile -ne 'coexist_autokht_10384') { throw 'Unexpected explicit pin' }
[ordered]@{
    mode = 'exclusive_atfarm_verification'
    controller_isolation = 'AutoKHT desktop process absent; ATFarm initially unchecked; coexist library remains installed'
    pin_profile = $profile.extensions.kht2_pin_profile
    canonical_binary_sha256 = (Get-FileHash "$PSScriptRoot/../target/debug/atfarm.exe" -Algorithm SHA256).Hash.ToLowerInvariant()
} | ConvertTo-Json | Set-Content -Encoding utf8 "$OutputDirectory/session.json"
$started = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
try {
    Api 'spec01/toggle-device?device_id=ld-1&enabled=true' | Out-Null
    do {
        $s = Api 'spec02/snapshot?device_id=ld-1'
        $device = @(Api 'spec01/devices') | Where-Object device_id -eq 'ld-1'
        $view = [ordered]@{
            at_ms = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
            captured_at_ms = $s.captured_at_ms
            state = $device.state
            pid = $s.pid
            integrity_ok = $s.integrity_ok
            sha256_verified = $s.sha256_verified
            map = $s.map_id
            position = $s.position_mps
            cash = $s.cash
            gold_coin = $s.gold_coin
            inventory_observed_at_ms = $s.inventory_observed_at_ms
            required_items = @($s.bag_items | Where-Object name -eq 'Phá Ma Chú' | Select-Object name,place,count)
            missions = $s.active_missions
            sumon = $s.sumon
            navigation = $s.navigation
            execution_audit = $s.execution_audit
            processes = @(Get-Process atfarm,dnplayer,Ld9BoxHeadless -ErrorAction SilentlyContinue |
                Select-Object ProcessName,Id,CPU,WorkingSet64,PrivateMemorySize64)
            latest_log = $device.latest_log_line
        }
        $view | ConvertTo-Json -Depth 10 -Compress | Add-Content -Encoding utf8 "$OutputDirectory/observations.jsonl"
        if ($device.state -eq 'NEEDS_ATTENTION') { break }
        Start-Sleep -Milliseconds 750
    } while ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - $started -lt $Seconds * 1000)
} finally {
    Api 'spec01/toggle-device?device_id=ld-1&enabled=false' | ConvertTo-Json -Depth 8 |
        Set-Content -Encoding utf8 "$OutputDirectory/stopped.json"
    Api 'spec01/logs?device_id=ld-1&limit=80' | ConvertTo-Json -Depth 10 |
        Set-Content -Encoding utf8 "$OutputDirectory/logs.json"
}
Write-Output "Bounded V3 observations saved: $OutputDirectory"
