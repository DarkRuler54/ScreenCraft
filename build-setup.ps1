# Builds ScreenCraft (release) and the setup program, then packs both into one file:
#   dist\ScreenCraft-Setup-<version>.exe
# Layout of that file: [setup program][ScreenCraft.exe][length of ScreenCraft.exe, 8 bytes][SCSETUP1]
$ErrorActionPreference = "Stop"
Set-Location -LiteralPath $PSScriptRoot
. (Join-Path $PSScriptRoot "setup\release-flags.ps1")

foreach ($file in @('LICENSE','DATENSCHUTZ.md','THIRD_PARTY_NOTICES.txt')) {
    if ((Get-Item -LiteralPath $file).Length -eq 0) { throw "$file ist leer" }
}

Write-Host "1/3  ScreenCraft wird gebaut (Release) ..."
cargo build --release --locked --target-dir target
if ($LASTEXITCODE -ne 0) { throw "Build von ScreenCraft fehlgeschlagen" }

Write-Host "2/3  Setup-Programm wird gebaut ..."
cargo build --release --locked --manifest-path setup\Cargo.toml --target-dir setup\target
if ($LASTEXITCODE -ne 0) { throw "Build des Setups fehlgeschlagen" }

Write-Host "3/3  Setup-Datei wird zusammengestellt ..."
$appFile = Get-Item -LiteralPath "target\release\ScreenCraft.exe"
$setupFile = Get-Item -LiteralPath "setup\target\release\ScreenCraft-Setup.exe"
$version = [Version]$appFile.VersionInfo.FileVersion
if ($version -ne [Version]$setupFile.VersionInfo.FileVersion) { throw "Versionskonflikt zwischen Programm und Setup" }
$app   = [IO.File]::ReadAllBytes($appFile.FullName)
$setup = [IO.File]::ReadAllBytes($setupFile.FullName)
$dist  = Join-Path $PSScriptRoot "dist"
New-Item -ItemType Directory -Force $dist | Out-Null
$out   = Join-Path $dist "ScreenCraft-Setup-$($version.ToString(3)).exe"
$fs = [IO.File]::Create($out)
try {
    $fs.Write($setup, 0, $setup.Length)
    $fs.Write($app, 0, $app.Length)
    $len = [BitConverter]::GetBytes([UInt64]$app.Length)
    $fs.Write($len, 0, 8)
    $magic = [Text.Encoding]::ASCII.GetBytes("SCSETUP1")
    $fs.Write($magic, 0, 8)
} finally { $fs.Close() }
$mb = [Math]::Round((Get-Item -LiteralPath $out).Length / 1MB, 1)
Write-Host "Fertig: $out ($mb MB)"
