# Windows PowerShell 5.1 or later. No upload or git operations.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
$versionLine = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') |
    Where-Object { $_ -match '^version = "' } | Select-Object -First 1
if ($versionLine -notmatch '^version = "(\d+\.\d+\.\d+)"$') { throw 'Invalid version' }
$version = $Matches[1]
$zipName = "ScreenCraft-Source-$version.zip"
$zip = Join-Path $dist $zipName
$setup = Join-Path $dist "ScreenCraft-Setup-$version.exe"

# Keep a strict allowlist. Do not copy the whole workspace, user settings or test output.
$files = @(
    '.cargo/config.toml', '.gitattributes', '.gitignore',
    'README.md', 'README.en.md', 'CHANGELOG.md', 'DATENSCHUTZ.md', 'LICENSE', 'THIRD_PARTY_NOTICES.txt',
    'Cargo.toml', 'Cargo.lock', 'build.rs', 'build_res.rs',
    'Setup-erstellen.bat', 'build-setup.ps1',
    'setup/Cargo.toml', 'setup/Cargo.lock', 'setup/build.rs', 'setup/release-flags.ps1',
    'setup/src/main.rs', 'setup/src/sys.rs', 'setup/src/tests.rs',
    'tools/generate-notices.py', 'tools/LICENSE.chromium', 'tools/package-source.ps1',
    'docs/FREIGABE.md', 'docs/editor.png', 'docs/aufnahme.png',
    'src/app.rs', 'src/canvas.rs', 'src/capture.rs', 'src/capui.rs', 'src/chrome.rs',
    'src/demo.rs', 'src/doc.rs', 'src/effects.rs', 'src/icon_px.rs', 'src/icons.rs',
    'src/main.rs', 'src/ocr.rs', 'src/panels.rs', 'src/render.rs', 'src/settings.rs',
    'src/storage.rs', 'src/style.rs', 'src/tests.rs', 'src/themes.rs', 'src/util.rs'
)
foreach ($relative in $files) {
    $file = Get-Item -Force -LiteralPath (Join-Path $root $relative)
    if ($file.Length -eq 0 -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected source file $relative"
    }
    if ($file.Extension -ne '.png') {
        $contents = [IO.File]::ReadAllText($file.FullName)
        if ($contents -match '(?i)[a-z]:[\\/]users[\\/](?!public[\\/])|-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----|github_pat_[A-Za-z0-9_]{20,}|gh[pousr]_[A-Za-z0-9]{28,}') {
            throw "Check for private data in $relative"
        }
    }
}
foreach ($dirName in 'src','setup/src') {
    foreach ($item in (Get-ChildItem -LiteralPath (Join-Path $root $dirName) -File -Filter '*.rs')) {
        if ("$dirName/$($item.Name)" -notin $files) { throw "Missing module $($item.Name)" }
    }
}
$stream = [IO.File]::Create($zip)
try {
    $archive = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create, $true)
    try {
        foreach ($relative in $files) {
            $entry = $archive.CreateEntry("ScreenCraft/$relative",[IO.Compression.CompressionLevel]::Optimal)
            $entry.LastWriteTime = [DateTimeOffset]::new(2026,1,1,0,0,0,[TimeSpan]::Zero)
            $source = [IO.File]::OpenRead((Join-Path $root $relative))
            try {
                $destination = $entry.Open()
                try { $source.CopyTo($destination) } finally { $destination.Dispose() }
            } finally { $source.Dispose() }
        }
    } finally { $archive.Dispose() }
} finally { $stream.Dispose() }
$packages = @($zip)
if (Test-Path -LiteralPath $setup -PathType Leaf) {
    $packages += $setup
}
$lines = foreach ($path in $packages) {
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $([IO.Path]::GetFileName($path))"
}
[IO.File]::WriteAllLines((Join-Path $dist "ScreenCraft-$version-SHA256.txt"),[string[]]$lines,[Text.Encoding]::ASCII)
Write-Host "Source archive contains $($files.Count) files"
$lines
