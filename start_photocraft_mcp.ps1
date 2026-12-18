# PhotoCraft Live MCP Desktop Launcher (One-Click Agent-Native Studio)
# Starts PhotoCraft desktop with live loopback MCP control on 127.0.0.1:27878
# and shares .photocraft_mcp.token with ~/.gemini/config/mcp_config.json.

param(
    [int]$Port = 27878
)

$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$PortableExe = Join-Path $Root "photocraft.exe"
$ReleaseFastExe = Join-Path $Root "photocraft\target\release-fast\photocraft.exe"
$ReleaseExe = Join-Path $Root "photocraft\target\release\photocraft.exe"
$DebugExe = Join-Path $Root "photocraft\target\debug\photocraft.exe"
$Exe = if (Test-Path $PortableExe) { $PortableExe } elseif (Test-Path $ReleaseFastExe) { $ReleaseFastExe } elseif (Test-Path $ReleaseExe) { $ReleaseExe } else { $DebugExe }
$TokenFile = Join-Path $Root ".photocraft_mcp.token"
$CasesDir = Join-Path $Root "cases"
$I18nDir = Join-Path $Root "craft-i18n"

if (-not (Test-Path $Exe)) {
    Write-Error "PhotoCraft executable not found: $Exe"
    exit 1
}

$existing = Get-NetTCPConnection -LocalAddress 127.0.0.1 -LocalPort $Port -State Listen -ErrorAction SilentlyContinue
if ($existing) {
    Write-Host "PhotoCraft MCP bridge is already listening on 127.0.0.1:$Port (PID $($existing[0].OwningProcess))." -ForegroundColor Green
    exit 0
}

if (-not (Test-Path $TokenFile)) {
    $bytes = New-Object byte[] 32
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    $rng.GetBytes($bytes)
    $rng.Dispose()
    $token = ($bytes | ForEach-Object { $_.ToString("x2") }) -join ""
    [System.IO.File]::WriteAllText($TokenFile, $token, [System.Text.UTF8Encoding]::new($false))
}

$env:PHOTOCRAFT_CASES_DIR = $CasesDir
$env:CRAFT_I18N_DIR = $I18nDir
Write-Host "Starting PhotoCraft with live MCP control on 127.0.0.1:$Port ..." -ForegroundColor Cyan
Write-Host "  Cases dir : $CasesDir" -ForegroundColor Gray
Write-Host "  I18n dir  : $I18nDir" -ForegroundColor Gray
Write-Host "  Token file: $TokenFile" -ForegroundColor Gray
Write-Host "  MCP config: $env:USERPROFILE\.gemini\config\mcp_config.json" -ForegroundColor Gray

Start-Process -FilePath $Exe -ArgumentList @(
    "--new-instance",
    "--control", "$Port",
    "--control-token-file", $TokenFile,
    "--automation-read-root", $Root,
    "--automation-write-root", $Root
)
