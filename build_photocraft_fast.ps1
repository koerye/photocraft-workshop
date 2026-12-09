param(
    [int]$Jobs = 12,
    [switch]$PinECores,
    [switch]$Pack,
    [switch]$Timings
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_INCREMENTAL = "0"
$env:RUST_MIN_STACK = "67108864"
$env:CRAFT_I18N_DIR = Join-Path $Root "craft-i18n"

if ($PinECores) {
    (Get-Process -Id $PID).ProcessorAffinity = [IntPtr]::new([int64]4294901760)
    Write-Host "[build-fast] Pinned to 16 E-cores (mask 4294901760)"
} else {
    Write-Host "[build-fast] Using all cores (-j $Jobs, lto=off, cgu=16)"
}

$sysroot = (rustc --print sysroot).Trim()
$lld = Join-Path $sysroot "lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe"
if (Test-Path $lld) {
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = $lld
    Write-Host "[build-fast] Linker: $lld"
} else {
    Write-Warning "[build-fast] rust-lld.exe not found at $lld; falling back to default MSVC link.exe"
}

Push-Location (Join-Path $Root "photocraft")
try {
    $cargoArgs = @("build", "--profile", "release-fast", "-p", "photocraft", "--bin", "photocraft", "-j", "$Jobs")
    if ($Timings) {
        $cargoArgs += "--timings"
    }
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & cargo @cargoArgs
    $rc = $LASTEXITCODE
    $sw.Stop()
    Write-Host "[build-fast] BUILD_RC=$rc ELAPSED=$($sw.Elapsed.ToString())"
    if ($rc -ne 0) {
        exit $rc
    }
} finally {
    Pop-Location
}

$builtExe = Join-Path $Root "photocraft\target\release-fast\photocraft.exe"
$fi = Get-Item $builtExe
$hash = (Get-FileHash $builtExe -Algorithm SHA256).Hash.ToLower()
Write-Host "[build-fast] Built: $($fi.FullName) ($([Math]::Round($fi.Length / 1MB, 2)) MiB) sha256=$hash"

if ($Pack) {
    Write-Host "[build-fast] Syncing root photocraft.exe and repackaging portable zip..."
    Get-Process -Name "photocraft" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
    Copy-Item -Path $builtExe -Destination (Join-Path $Root "photocraft.exe") -Force

    $distDir = Join-Path $Root "dist\release"
    New-Item -ItemType Directory -Force -Path $distDir | Out-Null
    $zipPath = Join-Path $distDir "photocraft-0.23.1-workshop-windows-x64-portable.zip"
    $tmpZip = "$zipPath.tmp"
    if (Test-Path $tmpZip) { Remove-Item $tmpZip -Force }

    $py = "E:\YYeGame\Github\Unlimited-SVG\.venv-svg-hf\Scripts\python.exe"
    if (-not (Test-Path $py)) { $py = "python" }
    $packCode = @"
import os, zipfile, hashlib

root = r'$Root'
zip_old = r'$zipPath'
zip_tmp = r'$tmpZip'
zip_out = r'$zipPath'

# Preserve non-binary layout from existing portable zip if present, refreshing top-level docs/scripts/i18n + all 3 binaries
replace_root_files = {
    'photocraft.exe': os.path.join(root, 'photocraft.exe'),
    'craft-studio.exe': os.path.join(root, 'craft-studio.exe'),
    'photocraft-cli.exe': os.path.join(root, 'photocraft-cli.exe'),
    'AGENT_MANUAL.md': os.path.join(root, 'AGENT_MANUAL.md'),
    'README.md': os.path.join(root, 'README.md'),
    'start_photocraft_mcp.ps1': os.path.join(root, 'start_photocraft_mcp.ps1'),
}

with zipfile.ZipFile(zip_tmp, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zout:
    written = set()
    if os.path.exists(zip_old):
        with zipfile.ZipFile(zip_old, 'r') as zin:
            for item in zin.infolist():
                if item.filename in replace_root_files:
                    continue
                if item.filename.startswith('craft-i18n/'):
                    disk_p = os.path.join(root, item.filename.replace('/', os.sep))
                    if os.path.isfile(disk_p):
                        zout.write(disk_p, item.filename)
                        written.add(item.filename)
                        continue
                zout.writestr(item, zin.read(item.filename))
                written.add(item.filename)
    for arc, disk_p in replace_root_files.items():
        if os.path.isfile(disk_p):
            zout.write(disk_p, arc)
            written.add(arc)

os.replace(zip_tmp, zip_out)

def sha256(p):
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest()

sums_path = os.path.join(root, 'dist', 'release', 'SHA256SUMS.txt')
entries = [
    ('photocraft-0.23.1-workshop-windows-x64-portable.zip', zip_out),
    ('photocraft.exe', os.path.join(root, 'photocraft.exe')),
    ('photocraft-cli.exe', os.path.join(root, 'photocraft-cli.exe')),
    ('craft-studio.exe', os.path.join(root, 'craft-studio.exe')),
]
lines = [f'{sha256(p)}  {name}' for name, p in entries]
with open(sums_path, 'w', encoding='utf-8', newline='\n') as f:
    f.write('\n'.join(lines) + '\n')

print('PACKED:', zip_out, f'{os.path.getsize(zip_out)/1024/1024:.2f} MiB', f'({len(written)} entries)')
for ln in lines:
    print(' ', ln)
"@
    & $py -c $packCode
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
