param(
    [int]$Seconds = 90,
    [string]$OutputDirectory = "$PSScriptRoot/verify-sumon-v2-20261212/live"
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
function Api([string]$Path) {
    $response = Invoke-RestMethod "http://127.0.0.1:4820/api/$Path" -TimeoutSec 15
    if (-not $response.ok) { throw "ATFarm API rejected $Path" }
    return $response.data
}
$oracle = @(Get-Process -ErrorAction SilentlyContinue | Where-Object ProcessName -match '^AutoKHT')
if ($oracle.Count) { throw 'AutoKHT process present; controller isolation not established' }
$device = @(Api 'spec01/devices') | Where-Object device_id -eq 'ld-1'
if ($device.enabled) { throw 'Expected paused device before bounded QA' }
$profile = Api 'spec01/profile?device_id=ld-1'
$enabledTasks = @($profile.tasks | Where-Object enabled)
if ($enabledTasks.Count -ne 1 -or $enabledTasks[0].task_id -ne 'nv-sumon') {
    throw 'Expected only nv-sumon enabled for this QA scenario'
}
$started = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
$initial = Api 'spec02/snapshot?device_id=ld-1'
if ($null -ne $initial -and (-not $initial.sha256_verified -or -not $initial.integrity_ok)) {
    throw 'Unverified game session'
}
$completedBefore = $initial.sumon_daily_completed
[ordered]@{
    at_ms = $started
    controller_isolation = 'AutoKHT desktop process absent; ATFarm initially unchecked'
    pin_profile = $profile.extensions.kht2_pin_profile
    pid = $initial.pid
    lib_base_va = $initial.lib_base_va
    sha256_verified = $initial.sha256_verified
    canonical_binary_sha256 = (Get-FileHash "$PSScriptRoot/../target/debug/atfarm.exe" -Algorithm SHA256).Hash.ToLowerInvariant()
} | ConvertTo-Json | Set-Content -Encoding utf8 "$OutputDirectory/session.json"
try {
    Api 'spec01/toggle-device?device_id=ld-1&enabled=true' | Out-Null
    if ($null -eq $initial) {
        # The production attach hook owns pin preflight before enabling its planner.
        # This is an after-start observation, never a pre-action baseline claim.
        for ($attempt = 0; $attempt -lt 20; $attempt++) {
            Start-Sleep -Milliseconds 500
            $initial = Api 'spec02/snapshot?device_id=ld-1'
            if ($null -ne $initial) { break }
        }
        if ($null -eq $initial -or -not $initial.sha256_verified -or -not $initial.integrity_ok) {
            throw 'No verified snapshot after bounded attach wait'
        }
        $completedBefore = $initial.sumon_daily_completed
        $initial | Select-Object pid, lib_base_va, sha256_verified, integrity_ok, captured_at_ms |
            ConvertTo-Json | Set-Content -Encoding utf8 "$OutputDirectory/after-start-session.json"
    }
    do {
        $s = Api 'spec02/snapshot?device_id=ld-1'
        $device = @(Api 'spec01/devices') | Where-Object device_id -eq 'ld-1'
        $processes = @(Get-Process -ErrorAction SilentlyContinue |
            Where-Object ProcessName -in @('atfarm', 'dnplayer', 'Ld9BoxHeadless') |
            Select-Object ProcessName, Id, CPU, WorkingSet64, PrivateMemorySize64)
        $view = [ordered]@{
            at_ms = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
            captured_at_ms = $s.captured_at_ms
            state = $device.state
            enabled = $device.enabled
            pid = $s.pid
            map = $s.map_id
            position = $s.position_mps
            hp = $s.hp
            hp_max = $s.hp_max
            daily = $s.sumon_daily_completed
            contribution = $s.sect_contribution
            missions = @($s.active_missions | Where-Object { $_.mission_id -ge 1599 -and $_.mission_id -le 1736 })
            sumon = $s.sumon
            navigation = $s.navigation
            dialog = $s.dialog_text
            options = $s.dialog_options
            latest_log = $device.latest_log_line
            processes = $processes
        }
        $view | ConvertTo-Json -Depth 10 -Compress |
            Add-Content -Encoding utf8 "$OutputDirectory/observations.jsonl"
        [pscustomobject]$view | Select-Object at_ms, state, map, daily, missions, latest_log |
            ConvertTo-Json -Depth 4 -Compress | Write-Output
        if ($device.state -eq 'NEEDS_ATTENTION' -or
            ($null -ne $completedBefore -and $s.sumon_daily_completed -gt $completedBefore) -or
            $s.pid -ne $initial.pid) { break }
        Start-Sleep -Seconds 2
    } while ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - $started -lt $Seconds * 1000)
} finally {
    Api 'spec01/toggle-device?device_id=ld-1&enabled=false' |
        ConvertTo-Json -Depth 8 | Set-Content -Encoding utf8 "$OutputDirectory/stopped.json"
    Api 'spec01/logs?device_id=ld-1&limit=250' |
        ConvertTo-Json -Depth 12 | Set-Content -Encoding utf8 "$OutputDirectory/logs.json"
}
