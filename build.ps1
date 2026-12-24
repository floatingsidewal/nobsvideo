# Builds dist\NoBSVideo-<version>-windows-<arch>.zip (nbv.exe, libmpv-2.dll
# and the licences; see runtime-files.txt) and leaves a runnable copy in
# dist\<arch>\nbv. Needs Python 3 for the licence list. Run from the repo root:
#   pwsh ./build.ps1                 this machine's architecture
#   pwsh ./build.ps1 -Arch arm64     Windows on ARM (needs the VS ARM64 build tools
#                                    when cross-compiling from x64)
# -Test also runs the tests, including the ones that encode real video. Tests
# only run when building for the machine's own architecture.
param(
    [ValidateSet('x64', 'arm64')][string]$Arch = $(if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }),
    [switch]$Test
)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }

$target = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch]
$mpvDir = @{ x64 = 'vendor\mpv'; arm64 = 'vendor\mpv-arm64' }[$Arch]
$native = ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') -eq ($Arch -eq 'arm64')

& "$PSScriptRoot\fetch-mpv.ps1" -Arch $Arch
rustup target add $target | Out-Null

if ($Test) {
    if (-not $native) { throw "-Test needs a $Arch machine (this one is $env:PROCESSOR_ARCHITECTURE)" }
    $env:PATH = "$PSScriptRoot\$mpvDir;$env:PATH"
    cargo test --locked --target $target -- --include-ignored
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
cargo build --release --locked --target $target
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python packaging\crate-notices.py $target "target\$target\release\NOTICES-nbv.txt"
if ($LASTEXITCODE -ne 0) { throw 'Could not list the licences of the Rust libraries (this needs Python 3)' }

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$out = "dist\$Arch\nbv"
Remove-Item -Recurse -Force "dist\$Arch" -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out | Out-Null
# runtime-files.txt is also what "Register locally" copies, so the two can't differ.
foreach ($line in Get-Content runtime-files.txt) {
    if ($line -match '^\s*(#|$)') { continue }
    $name = (-split $line)[0]
    $from = '.', 'packaging', "target\$target\release", $mpvDir | ForEach-Object { "$_\$name" } | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $from) { throw "$name is missing from this build" }
    Copy-Item $from "$out\$name"
}
$zip = "dist\NoBSVideo-$version-windows-$Arch.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path "$out\*" -DestinationPath $zip -CompressionLevel Optimal
Write-Host ("{0} ({1:N1} MB)" -f $zip, ((Get-Item $zip).Length / 1MB))
