param(
    [switch]$SkipBuild,
    [string]$OutputDir = "dist"
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$manifest = Get-Content (Join-Path $root "Cargo.toml") -Raw
if ($manifest -notmatch '(?m)^version\s*=\s*"([^"]+)"') { throw "version not found in Cargo.toml" }
$version = $Matches[1]

if (-not $SkipBuild) {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}
$exe = Join-Path $root "target\release\pomar.exe"
if (-not (Test-Path $exe)) { throw "missing $exe" }

$candidates = @(
    (Get-Command iscc -ErrorAction SilentlyContinue).Source,
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) }
if (-not $candidates) { throw "Inno Setup 6 not found. Install it from https://jrsoftware.org/isdl.php or run: winget install JRSoftware.InnoSetup" }
$iscc = $candidates | Select-Object -First 1

$out = Join-Path $root $OutputDir
New-Item -ItemType Directory -Force $out | Out-Null
& $iscc "/DAppVersion=$version" "/DSourceExe=$exe" "/DOutputDir=$out" (Join-Path $root "installer\pomar.iss")
if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }

$stage = Join-Path $out "stage"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $exe $stage
Copy-Item (Join-Path $root "LICENSE") $stage
Copy-Item (Join-Path $root "README.md") $stage
$zip = Join-Path $out "pomar-$version-windows-x64.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip
Remove-Item -Recurse -Force $stage

$setup = Join-Path $out "pomar-setup-$version.exe"
$hashes = foreach ($file in @($setup, $zip)) {
    $hash = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
    "$hash  $(Split-Path -Leaf $file)"
}
$hashes | Set-Content (Join-Path $out "SHA256SUMS.txt") -Encoding ascii
Write-Output "installer: $setup"
Write-Output "zip: $zip"
Write-Output "checksums: $(Join-Path $out 'SHA256SUMS.txt')"
