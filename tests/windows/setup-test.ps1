# Silent install and uninstall of CalculatorCraftSetup.exe into a temporary folder.
# Run after the release builds of the app and the setup:
#   ./tests/windows/setup-test.ps1
# Leaves nothing behind except what a failed step could not remove.
$ErrorActionPreference = "Stop"
$root = Split-Path (Split-Path $PSScriptRoot)
$setup = Join-Path $root "installer\target\release\CalculatorCraftSetup.exe"
if (-not (Test-Path $setup)) { throw "Build the setup first: $setup not found" }

$dir = Join-Path ([IO.Path]::GetTempPath()) ("CalculatorCraft-test-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CalculatorCraft"
$hadKey = Test-Path $key
if ($hadKey) { throw "CalculatorCraft is already installed for this user: uninstall it before running this test." }

function Check($ok, $what) {
    if ($ok) { Write-Host "ok    $what" } else { Write-Host "FAIL  $what"; $script:failed = $true }
}
$failed = $false

Write-Host "Installing into $dir"
$p = Start-Process -FilePath $setup -ArgumentList "/S", "/D=$dir" -Wait -PassThru
Check ($p.ExitCode -eq 0) "setup exit code 0 (got $($p.ExitCode))"
Check (Test-Path (Join-Path $dir "CalculatorCraft.exe")) "CalculatorCraft.exe installed"
Check (Test-Path (Join-Path $dir "uninstall.exe")) "uninstall.exe installed"
Check (Test-Path (Join-Path $dir "installed.txt")) "installed.txt marker written"
Check (Test-Path $key) "entry in Settings -> Apps"
if (Test-Path $key) {
    $entry = Get-ItemProperty $key
    Check ($entry.InstallLocation -eq $dir) "InstallLocation is the chosen folder"
    Check ($entry.DisplayVersion -match '^\d+\.\d+\.\d+') "DisplayVersion set ($($entry.DisplayVersion))"
}
$startMenu = Join-Path ([Environment]::GetFolderPath("Programs")) "CalculatorCraft.lnk"
Check (Test-Path $startMenu) "Start menu shortcut"

Write-Host "Uninstalling"
$p = Start-Process -FilePath (Join-Path $dir "uninstall.exe") -ArgumentList "--uninstall", "/S", "/D=$dir" -Wait -PassThru
Check ($p.ExitCode -eq 0) "uninstall exit code 0 (got $($p.ExitCode))"
Check (-not (Test-Path $key)) "entry removed from Settings -> Apps"
Check (-not (Test-Path $startMenu)) "Start menu shortcut removed"
# uninstall.exe deletes itself and the folder a moment after it exits.
for ($i = 0; $i -lt 30 -and (Test-Path $dir); $i++) { Start-Sleep -Milliseconds 500 }
Check (-not (Test-Path $dir)) "install folder removed"

# The silent setup adds a desktop shortcut on a first install; the uninstall removes it.
$desktop = Join-Path ([Environment]::GetFolderPath("Desktop")) "CalculatorCraft.lnk"
Check (-not (Test-Path $desktop)) "desktop shortcut removed"

if ($failed) { exit 1 }
Write-Host "All setup checks passed."
