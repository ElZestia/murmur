# Builds the portable Windows exe: dist/murmur_<version>_x64-portable.exe
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
if (-not $version) { throw "no version in Cargo.toml" }

# Link the C runtime into the exe, so it starts on a PC without the Visual C++ redistributable.
# Its own target folder keeps these flags from rebuilding the normal builds.
$oldFlags = $env:RUSTFLAGS
$env:RUSTFLAGS = "$oldFlags -C target-feature=+crt-static".Trim()
try {
    cargo build --release --locked --features portable --target x86_64-pc-windows-msvc --target-dir target/portable
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
} finally {
    $env:RUSTFLAGS = $oldFlags
}

$exe = "dist/murmur_${version}_x64-portable.exe"
New-Item -ItemType Directory dist -Force | Out-Null
Copy-Item target/portable/x86_64-pc-windows-msvc/release/murmur.exe $exe -Force
Write-Output "Built $exe"
