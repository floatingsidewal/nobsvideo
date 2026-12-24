# Builds dist\NoBSVideo-<version>-windows-<arch>.zip (nbv.exe, libmpv-2.dll, when
# built vulkan-1.dll, and the licences; see runtime-files.txt) and leaves a
# runnable copy in dist\<arch>\nbv. Run from the repo root:
#   pwsh ./build.ps1                 this machine's architecture
#   pwsh ./build.ps1 -Arch arm64     Windows on ARM (needs the VS ARM64 build tools
#                                    when cross-compiling from x64)
# -Test also runs the tests, including the ones that encode real video. Tests
# only run when building for the machine's own architecture.
# -Vulkan builds the Vulkan loader (fetch-vulkan.ps1, GitHub Actions only) and
# ships it next to libmpv-2.dll, for PCs with no graphics driver. Without it, a copy
# already in vendor\vulkan-<arch> is shipped if there is one.
param(
    [ValidateSet('x64', 'arm64')][string]$Arch = $(if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }),
    [switch]$Test,
    [switch]$Vulkan
)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }

$target = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch]
$mpvDir = @{ x64 = 'vendor\mpv'; arm64 = 'vendor\mpv-arm64' }[$Arch]
$native = ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') -eq ($Arch -eq 'arm64')

& "$PSScriptRoot\fetch-mpv.ps1" -Arch $Arch
if ($Vulkan) { & "$PSScriptRoot\fetch-vulkan.ps1" -Arch $Arch }
rustup target add $target | Out-Null

if ($Test) {
    if (-not $native) { throw "-Test needs a $Arch machine (this one is $env:PROCESSOR_ARCHITECTURE)" }
    $env:PATH = "$PSScriptRoot\$mpvDir;$env:PATH"
    cargo test --locked --target $target -- --include-ignored
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
cargo build --release --locked --target $target
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$out = "dist\$Arch\nbv"
Remove-Item -Recurse -Force "dist\$Arch" -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out | Out-Null
$vk = "vendor\vulkan-$Arch"
# runtime-files.txt is also what "Register locally" copies, so the two can't differ.
foreach ($line in Get-Content runtime-files.txt) {
    if ($line -match '^\s*(#|$)') { continue }
    $name, $tags = -split $line
    $from = if ($name -eq 'LICENSE-vulkan-loader.txt') { "$vk\LICENSE.txt" }
            else { '.', 'packaging', "target\$target\release", $mpvDir, $vk | ForEach-Object { "$_\$name" } | Where-Object { Test-Path $_ } | Select-Object -First 1 }
    if ($from -and (Test-Path $from)) { Copy-Item $from "$out\$name" }
    elseif ($tags -notcontains 'optional') { throw "$name is missing from this build" }
}
if (-not (Test-Path "$out\vulkan-1.dll")) {
    Write-Warning 'No Vulkan loader in this build: it will not play on a PC without a graphics driver.'
} elseif (-not (Test-Path "$out\LICENSE-vulkan-loader.txt")) {
    throw 'vulkan-1.dll is in this build without its licence'
}
$zip = "dist\NoBSVideo-$version-windows-$Arch.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path "$out\*" -DestinationPath $zip -CompressionLevel Optimal
Write-Host ("{0} ({1:N1} MB)" -f $zip, ((Get-Item $zip).Length / 1MB))
