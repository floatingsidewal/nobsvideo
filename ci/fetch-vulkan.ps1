# Builds the Khronos Vulkan loader (vulkan-1.dll, Apache-2.0) from a pinned
# commit into vendor\vulkan-<arch>. Only the old libmpv that reference-engine.ps1
# fetches needs it; NoBSVideo's own engine doesn't use Vulkan, and nothing built
# here is shipped. It is built only on GitHub's runners, never on a developer's PC.
# Needs git, Python and the VS C++ build tools.
param([ValidateSet('x64', 'arm64')][string]$Arch = 'x64')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
if (-not $env:GITHUB_ACTIONS) { throw 'The Vulkan loader is built on GitHub Actions only.' }

$Tag = 'v1.4.370'
$Commit = '6e44707543b06978419e7e702f32aed9f6928b0f'

$out = Join-Path $root "vendor\vulkan-$Arch"
$dll = Join-Path $out 'vulkan-1.dll'
$stamp = Join-Path $out 'BUILD'
if ((Test-Path $dll) -and (Test-Path $stamp) -and ((Get-Content $stamp) -eq $Commit)) {
    Write-Host "Vulkan loader $Tag is already in vendor\vulkan-$Arch"
    exit 0
}

$cmake = Get-Command cmake -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $cmake) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $cmake = Join-Path $vs 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
}
if (-not (Test-Path $cmake)) { throw 'CMake not found. Install the VS 2022 C++ build tools.' }

$src = Join-Path $root 'vendor\Vulkan-Loader'
if (-not (Test-Path "$src\.git")) {
    git clone --quiet https://github.com/KhronosGroup/Vulkan-Loader.git $src
    if ($LASTEXITCODE) { throw 'git clone failed' }
}
git -C $src fetch --quiet --tags origin
git -C $src checkout --quiet --force $Commit
if ($LASTEXITCODE) { throw "Could not check out $Commit" }

$build = Join-Path $src "build-$Arch"
$platform = @{ x64 = 'x64'; arm64 = 'ARM64' }[$Arch]
# Static CRT, so the loader needs no VC++ redistributable either.
# No -G: CMake picks the newest Visual Studio on the runner.
& $cmake -S $src -B $build -A $platform `
    -DUPDATE_DEPS=ON -DBUILD_TESTS=OFF -DCMAKE_BUILD_TYPE=Release `
    -DCMAKE_POLICY_DEFAULT_CMP0091=NEW -DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded
if ($LASTEXITCODE) { throw 'CMake configure failed' }
& $cmake --build $build --config Release --target vulkan
if ($LASTEXITCODE) { throw 'Vulkan loader build failed' }

$built = Get-ChildItem $build -Recurse -Filter vulkan-1.dll | Where-Object { $_.FullName -match '\\Release\\' } | Select-Object -First 1
if (-not $built) { throw 'vulkan-1.dll not found after the build' }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item $built.FullName $dll -Force
Copy-Item (Join-Path $src 'LICENSE.txt') (Join-Path $out 'LICENSE.txt') -Force

$bytes = [IO.File]::ReadAllBytes($dll)
$machine = [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3c) + 4)
$want = @{ x64 = 0x8664; arm64 = 0xAA64 }[$Arch]
if ($machine -ne $want) { throw ("{0} vulkan-1.dll is for machine 0x{1:X4}, expected 0x{2:X4}" -f $Arch, $machine, $want) }
# The static CRT must have taken: no VC++ runtime imports.
if ([Text.Encoding]::Latin1.GetString($bytes) -match '(?i)(vcruntime|msvcp)\d+\w*\.dll') { throw "vulkan-1.dll imports $($Matches[0]); the static CRT did not take" }
Set-Content $stamp $Commit
Write-Host "Built Vulkan loader $Tag into vendor\vulkan-$Arch (SHA-256 $((Get-FileHash $dll).Hash))"
