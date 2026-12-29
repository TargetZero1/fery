param(
  [string]$OutDir = ''
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

$version = (Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $OutDir) {
  $OutDir = "release\v$version"
}
if (-not $env:CARGO_BUILD_JOBS) {
  $env:CARGO_BUILD_JOBS = '4'
}

cargo build --locked --release -p fery-cli -p fery-desktop
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Copy-Item 'target\release\fery-desktop.exe' (Join-Path $OutDir 'Fery-Portable.exe') -Force
Copy-Item 'target\release\fery.exe' (Join-Path $OutDir 'fery-cli.exe') -Force

$cliStage = Join-Path ([System.IO.Path]::GetTempPath()) ("fery-cli-zip-" + [Guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Force -Path $cliStage | Out-Null
try {
  Copy-Item 'target\release\fery.exe' (Join-Path $cliStage 'fery.exe') -Force
  Copy-Item 'README.md' (Join-Path $cliStage 'README.md') -Force
  Copy-Item 'LICENSE' (Join-Path $cliStage 'LICENSE') -Force
  $zipPath = Join-Path $OutDir 'fery-cli-x86_64-pc-windows-msvc.zip'
  if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
  Compress-Archive -Path "$cliStage\*" -DestinationPath $zipPath -Force
} finally {
  Remove-Item -Recurse -Force $cliStage -ErrorAction SilentlyContinue
}

$makensis = $null
$cmd = Get-Command makensis -ErrorAction SilentlyContinue
if ($cmd) {
  $makensis = $cmd.Source
} else {
  foreach ($cand in @(
    (Join-Path $env:LOCALAPPDATA 'tauri\NSIS-3.13\makensis.exe'),
    'C:\Program Files (x86)\NSIS\makensis.exe',
    'C:\Program Files\NSIS\makensis.exe'
  )) {
    if (Test-Path $cand) { $makensis = $cand; break }
  }
}

$absOutDir = (Resolve-Path $OutDir).Path
if ($makensis) {
  & $makensis "/DVERSION=$version" "/DOUTDIR=$absOutDir" 'packaging\windows\fery.nsi'
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} else {
  Write-Host 'makensis not found; skipping NSIS installer build.'
}

$files = Get-ChildItem $OutDir -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' } | Sort-Object Name
$sums = foreach ($f in $files) {
  $h = (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLower()
  "$h  $($f.Name)"
}
$sums | Set-Content -Path (Join-Path $OutDir 'SHA256SUMS.txt') -Encoding ascii
Write-Host "Staged Windows release artifacts for Fery v$version in $OutDir"
Get-Content (Join-Path $OutDir 'SHA256SUMS.txt')
