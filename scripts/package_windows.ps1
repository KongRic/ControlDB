#Requires -Version 5.1
<#
.SYNOPSIS
    ControlDB Windows portable .zip packaging script.
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts/package_windows.ps1
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts/package_windows.ps1 -Target x86_64-pc-windows-msvc
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts/package_windows.ps1 -SkipBuild
#>
[CmdletBinding()]
param(
    [string]$Target = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = (Resolve-Path (Join-Path $ScriptDir "..")).Path
$AppName = if ($env:APP_NAME) { $env:APP_NAME } else { "ControlDB" }
$BinName = "ControlDB.exe"

$CargoTomlPath = Join-Path $RepoRoot "Cargo.toml"
$VersionMatch = Select-String -Path $CargoTomlPath -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
$Version = if ($VersionMatch) { $VersionMatch.Matches[0].Groups[1].Value } else { "0.1.0" }

if ($Target) {
    $ArchLabel = ($Target -split "-")[0]
    $BinPath = Join-Path $RepoRoot "target\$Target\release\$BinName"
} else {
    $ArchLabel = switch ($env:PROCESSOR_ARCHITECTURE) {
        "ARM64" { "aarch64" }
        "AMD64" { "x86_64" }
        default { $env:PROCESSOR_ARCHITECTURE.ToLowerInvariant() }
    }
    $BinPath = Join-Path $RepoRoot "target\release\$BinName"
}

$DistDir = Join-Path $RepoRoot "dist"
$StageName = "$AppName-$Version-windows-$ArchLabel"
$StageDir = Join-Path $DistDir $StageName
$ZipPath = Join-Path $DistDir "$StageName.zip"

Write-Host "==> Building $AppName v$Version for Windows ($ArchLabel)"
if (-not $SkipBuild) {
    Push-Location $RepoRoot
    try {
        if ($Target) {
            cargo build --release -p dbm-app --target $Target
        } else {
            cargo build --release -p dbm-app
        }
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path $BinPath)) {
    throw "Release binary not found at $BinPath"
}

Write-Host "==> Assembling $StageDir"
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
New-Item -ItemType Directory -Path $StageDir -Force | Out-Null

Copy-Item -Path $BinPath -Destination (Join-Path $StageDir $BinName)
$LicensePath = Join-Path $RepoRoot "LICENSE"
if (Test-Path $LicensePath) {
    Copy-Item -Path $LicensePath -Destination (Join-Path $StageDir "LICENSE")
}

Write-Host "==> Creating portable archive at $ZipPath"
Compress-Archive -Path $StageDir -DestinationPath $ZipPath -Force

$SizeMB = [Math]::Round((Get-Item $ZipPath).Length / 1MB, 2)
Write-Host ""
Write-Host "Packaging complete!"
Write-Host "  Bundle dir : $StageDir"
Write-Host "  ZIP archive: $ZipPath ($SizeMB MB)"
