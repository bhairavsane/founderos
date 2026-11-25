# A2: Packet Capture & Per-Process Network Attribution Script
[CmdletBinding()]
param(
    [switch]$AuditOnly,
    [string]$LogFile = "docs/benchmarks/packet_capture_audit.log"
)

Write-Host "=== A2: Packet Capture & Process Network Attribution ===" -ForegroundColor Cyan

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$targetNames = @("founderos-tauri", "founderos", "msedgewebview2", "llama-server")

# 1. Discover target processes
$processes = Get-Process -ErrorAction SilentlyContinue | Where-Object {
    $procName = $_.ProcessName.ToLower()
    $targetNames | Where-Object { $procName -like "*$_*" }
}

$pids = $processes | Select-Object -ExpandProperty Id -Unique
Write-Host "Monitored Targets: $($processes.Count) process instance(s) detected (PIDs: $($pids -join ', '))" -ForegroundColor Gray

# 2. Inspect active TCP connections using Get-NetTCPConnection
$connections = Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object {
    $pids -contains $_.OwningProcess
}

$auditEntries = @()
$externalCount = 0

foreach ($conn in $connections) {
    $proc = $processes | Where-Object { $_.Id -eq $conn.OwningProcess } | Select-Object -First 1
    $procName = if ($proc) { $proc.ProcessName } else { "Unknown" }
    $isLoopback = ($conn.RemoteAddress -in @("127.0.0.1", "::1", "0.0.0.0", "::"))
    
    $entry = [PSCustomObject]@{
        Timestamp     = (Get-Date).ToString("o")
        PID           = $conn.OwningProcess
        ProcessName   = $procName
        LocalAddress  = "$($conn.LocalAddress):$($conn.LocalPort)"
        RemoteAddress = "$($conn.RemoteAddress):$($conn.RemotePort)"
        State         = $conn.State
        IsLoopback    = $isLoopback
    }
    $auditEntries += $entry

    if (-not $isLoopback -and $conn.State -in @("Established", "SynSent")) {
        $externalCount++
    }
}

# 3. Log results cleanly
New-Item -ItemType Directory -Path (Split-Path $LogFile) -Force | Out-Null
$logHeader = "# FounderOS Process Network Attribution Audit Log`n# Generated: $(Get-Date)`n"
if (-not (Test-Path $LogFile)) { Set-Content -Path $LogFile -Value $logHeader }
$auditEntries | Out-String | Add-Content -Path $LogFile

Write-Host "Tracked Connections: $($auditEntries.Count) total connection(s)" -ForegroundColor Gray
Write-Host "External Outbound: $externalCount connection(s)" -ForegroundColor $(if ($externalCount -eq 0) { "Green" } else { "Red" })

# 4. Elevated pktmon instructions (HUMAN-REQUIRED)
if (-not $isAdmin) {
    Write-Host "`n[HUMAN-REQUIRED STEP: Packet Capture with pktmon]" -ForegroundColor Magenta
    Write-Host "Kernel-level packet capture requires an Elevated PowerShell prompt:" -ForegroundColor Yellow
    Write-Host "  1. Open PowerShell as Administrator."
    Write-Host "  2. Run the following commands to trace packets for FounderOS & WebView:"
    Write-Host "     pktmon filter remove"
    Write-Host "     pktmon filter add -p $($pids -join ' -p ')"
    Write-Host "     pktmon start --etw -m real-time"
    Write-Host "     # Execute queries in FounderOS"
    Write-Host "     pktmon stop"
    Write-Host "     pktmon format pktmon.etl -o docs/benchmarks/pktmon_summary.txt"
}

if ($externalCount -eq 0) {
    Write-Host "`n[PASS] A2: Zero unauthorized outbound external network sockets detected across target processes." -ForegroundColor Green
    exit 0
} else {
    Write-Host "`n[FAIL] A2: Detected $externalCount external connection(s)!" -ForegroundColor Red
    exit 1
}
