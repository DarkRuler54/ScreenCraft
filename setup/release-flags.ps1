# Dot-source before building both Windows binaries. Rust includes source locations
# in error messages, including paths to the developer's local crate registry.
# The separator preserves paths containing spaces. Keep the static CRT setting
# from .cargo/config.toml, as Cargo's environment flags override that file.
$releaseFlags = @('-C', 'target-feature=+crt-static')
if ($env:USERPROFILE) { $releaseFlags += "--remap-path-prefix=$env:USERPROFILE=/home" }
if ($env:CARGO_HOME) { $releaseFlags += "--remap-path-prefix=$env:CARGO_HOME=/cargo" }
$releaseFlags += "--remap-path-prefix=$(Split-Path -Parent $PSScriptRoot)=/screencraft"
$env:CARGO_ENCODED_RUSTFLAGS = $releaseFlags -join [char]31
