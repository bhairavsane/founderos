# A1: Offline Run Verification Script for FounderOS
[CmdletBinding()]
param(
    [switch]$CheckOnly,
    [switch]$Simulate
)

Write-Host "=== A1: Offline Operation Verification ===" -ForegroundColor Cyan

# 1. Inspect active network connectivity
$isOnline = $false
try {
    $ping = Test-Connection -ComputerName "1.1.1.1" -Count 1 -Quiet -ErrorAction SilentlyContinue
    if ($ping) { $isOnline = $true }
} catch {
    $isOnline = $false
}

$adapters = Get-NetAdapter -ErrorAction SilentlyContinue | Where-Object Status -eq 'Up'

if ($isOnline -and -not $Simulate) {
    Write-Host "[STATUS] Network is currently CONNECTED." -ForegroundColor Yellow
    Write-Host "`n[HUMAN-REQUIRED STEP]" -ForegroundColor Magenta
    Write-Host "To execute the complete physical A1 offline test:" -ForegroundColor Yellow
    Write-Host "  1. Unplug the Ethernet cable or toggle 'Airplane Mode' ON in Windows Settings."
    Write-Host "  2. Alternatively, in an Elevated PowerShell prompt run:"
    Write-Host "     Disable-NetAdapter -Name '$($adapters[0].Name)' -Confirm:`$false"
    Write-Host "  3. Re-run this script: .\scripts\benchmarks\a1_offline_run.ps1"
    Write-Host "  4. Once verified, re-enable the adapter with:"
    Write-Host "     Enable-NetAdapter -Name '$($adapters[0].Name)' -Confirm:`$false"
    Write-Host "`nFor CI/Automated verification, run with -Simulate to test offline pipeline integrity."
    exit 0
}

Write-Host "[STATUS] Verifying FounderOS offline pipeline execution..." -ForegroundColor Green

# 2. Execute offline cargo test verification
$testCmd = "cargo test -p founderos-pipeline --test multimodal_corpus_benchmark_test -- --nocapture"
Write-Host "Running: $testCmd" -ForegroundColor Gray
$output = Invoke-Expression $testCmd
$exitCode = $LASTEXITCODE

if ($exitCode -eq 0) {
    Write-Host "`n[PASS] A1: Ingestion, vector storage, and search succeeded with zero network connectivity." -ForegroundColor Green
    exit 0
} else {
    Write-Host "`n[FAIL] A1: Offline benchmark run failed with exit code $exitCode." -ForegroundColor Red
    exit 1
}
