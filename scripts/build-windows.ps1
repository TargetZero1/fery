param(
  [string]$OutDir = 'release'
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

$version = (Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $env:CARGO_BUILD_JOBS) {
  $env:CARGO_BUILD_JOBS = '4'
}

cargo build --locked --release -p fery-cli -p fery-desktop
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
Copy-Item 'target\release\fery-desktop.exe' (Join-Path $OutDir 'Fery-Portable.exe') -Force
Copy-Item 'target\release\fery.exe' (Join-Path $OutDir 'fery-cli.exe') -Force

$nsis = Get-Command makensis -ErrorAction SilentlyContinue
if ($nsis) {
  makensis "/DVERSION=$version" "/DOUTDIR=$OutDir" 'packaging\windows\fery.nsi'
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} else {
  Write-Host 'makensis not found on PATH; skipping NSIS installer build.'
}

$files = Get-ChildItem $OutDir -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' } | Sort-Object Name
$sums = foreach ($f in $files) {
  $h = (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLower()
  "$h  $($f.Name)"
}
$sums | Set-Content -Path (Join-Path $OutDir 'SHA256SUMS.txt') -Encoding ascii
Write-Host "Staged Windows release artifacts in $OutDir (v$version)"
