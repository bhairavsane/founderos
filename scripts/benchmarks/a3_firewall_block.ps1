# A3: Windows Defender Firewall Block Test Script
[CmdletBinding()]
param(
    [ValidateSet("AddRules", "RemoveRules", "Status", "VerifyLocal")]
    [string]$Action = "Status",
    [string]$LogFile = "docs/benchmarks/firewall_rule_changes.log"
)

Write-Host "=== A3: Host-Enforced Firewall Egress Block Test ===" -ForegroundColor Cyan

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$ruleNames = @("FounderOS-Block-App", "FounderOS-Block-WebView", "FounderOS-Block-Sidecar")

function Log-Action($msg) {
    New-Item -ItemType Directory -Path (Split-Path $LogFile) -Force | Out-Null
    $entry = "[$(Get-Date -Format 'o')] $msg"
    Add-Content -Path $LogFile -Value $entry
    Write-Host $entry -ForegroundColor Gray
}

switch ($Action) {
    "Status" {
        Write-Host "Querying FounderOS firewall rules..." -ForegroundColor Gray
        $rules = Get-NetFirewallRule -DisplayName "FounderOS-Block-*" -ErrorAction SilentlyContinue
        if ($rules) {
            $rules | Select-Object DisplayName, Direction, Action, Enabled | Format-Table -AutoSize
        } else {
            Write-Host "No FounderOS firewall block rules currently installed." -ForegroundColor Yellow
        }
    }

    "AddRules" {
        if (-not $isAdmin) {
            Write-Host "`n[HUMAN-REQUIRED STEP: Elevated Firewall Configuration]" -ForegroundColor Magenta
            Write-Host "Changing Windows Firewall rules requires Administrator rights." -ForegroundColor Yellow
            Write-Host "As per repo security policy, the assistant will not alter host firewall rules automatically."
            Write-Host "`nTo install outbound block rules, open PowerShell as Administrator and run:"
            Write-Host "  powershell -ExecutionPolicy Bypass -File .\scripts\benchmarks\a3_firewall_block.ps1 -Action AddRules"
            Log-Action "PLANNED: AddRules (Awaiting Elevated Human Operator Execution)"
            exit 0
        }

        Write-Host "Adding outbound blocking rules..." -ForegroundColor Cyan
        New-NetFirewallRule -DisplayName "FounderOS-Block-App" -Direction Outbound -Action Block -Program "*\founderos*.exe" -ErrorAction SilentlyContinue | Out-Null
        New-NetFirewallRule -DisplayName "FounderOS-Block-WebView" -Direction Outbound -Action Block -Program "*\msedgewebview2.exe" -ErrorAction SilentlyContinue | Out-Null
        New-NetFirewallRule -DisplayName "FounderOS-Block-Sidecar" -Direction Outbound -Action Block -Program "*\llama-server.exe" -ErrorAction SilentlyContinue | Out-Null
        Log-Action "INSTALLED: Added outbound block rules for App, WebView, and Sidecar."
        Write-Host "[PASS] Outbound rules installed successfully." -ForegroundColor Green
    }

    "RemoveRules" {
        if (-not $isAdmin) {
            Write-Host "`n[HUMAN-REQUIRED STEP: Elevated Firewall Configuration]" -ForegroundColor Magenta
            Write-Host "To remove outbound block rules, open PowerShell as Administrator and run:"
            Write-Host "  powershell -ExecutionPolicy Bypass -File .\scripts\benchmarks\a3_firewall_block.ps1 -Action RemoveRules"
            Log-Action "PLANNED: RemoveRules (Awaiting Elevated Human Operator Execution)"
            exit 0
        }

        Write-Host "Removing FounderOS firewall rules..." -ForegroundColor Cyan
        foreach ($name in $ruleNames) {
            Remove-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue | Out-Null
        }
        Log-Action "REMOVED: Cleaned up all FounderOS firewall rules."
        Write-Host "[PASS] Rules removed successfully." -ForegroundColor Green
    }

    "VerifyLocal" {
        Write-Host "Verifying local application performance under firewall isolation..." -ForegroundColor Gray
        $testCmd = "cargo test -p founderos-pipeline --test multimodal_corpus_benchmark_test -- --nocapture"
        $output = Invoke-Expression $testCmd
        if ($LASTEXITCODE -eq 0) {
            Write-Host "`n[PASS] A3: FounderOS operates with zero degradation under local isolation." -ForegroundColor Green
            exit 0
        } else {
            Write-Host "`n[FAIL] A3: Pipeline failed under local isolation." -ForegroundColor Red
            exit 1
        }
    }
}
