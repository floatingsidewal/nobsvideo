# Plays a clip on a GitHub runner, which has no GPU and no graphics driver,
# and fails unless video really played, drawn with the CPU. Then it proves
# the Vulkan loader shipped in nbv\vulkan\ is enough on its own: when the
# runner has a vulkan-1.dll of its own, a copy of libmpv is made that asks for
# "vulkax-1.dll" instead, a name only the shipped loader (renamed) can answer.
# Run from the repo root after build.ps1: pwsh ci/play-without-gpu.ps1 -Arch x64
param([Parameter(Mandatory)][ValidateSet('x64', 'arm64')][string]$Arch)
$ErrorActionPreference = 'Stop'
$dist = "dist\$Arch\nbv"
$tmp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
$clip = Join-Path $tmp 'clip.mp4'
if (-not (Test-Path "$dist\vulkan\vulkan-1.dll")) { throw "$dist has no vulkan\vulkan-1.dll; build with -Vulkan" }

function Invoke-Play([string]$dir, [string]$name, [bool]$needBundled) {
    $png = Join-Path $tmp "$name.png"
    Remove-Item $png, "$png.txt" -ErrorAction SilentlyContinue
    $env:NBV_SNAPSHOT = $png
    $env:NBV_SNAPSHOT_SETUP = 'info'
    $p = Start-Process "$dir\nbv.exe" -ArgumentList "`"$clip`"" -PassThru
    if (-not $p.WaitForExit(120000)) { $p.Kill(); throw "${name}: nbv did not finish within 2 minutes" }
    Remove-Item Env:NBV_SNAPSHOT, Env:NBV_SNAPSHOT_SETUP
    if (-not (Test-Path "$png.txt")) { throw "${name}: nbv exited ($($p.ExitCode)) without drawing its window" }
    $r = @{}
    Get-Content "$png.txt" | ForEach-Object { $k, $v = $_ -split '=', 2; $r[$k] = $v }
    Write-Host "${name}: $(($r.GetEnumerator() | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ', ')"
    if ($r.player -ne 'ok') { throw "${name}: libmpv did not start: $($r.player)" }
    if ($r.has_video -ne 'True') { throw "${name}: no video track was decoded" }
    if ($r.drawing -ne 'cpu') { throw "${name}: expected CPU drawing on a runner with no GPU, got $($r.drawing)" }
    if ([int]$r.cpu_frames -lt 2) { throw "${name}: only $($r.cpu_frames) video frames were drawn" }
    if ([double]$r.position -le 0) { throw "${name}: playback did not advance" }
    if ($needBundled -and $r.bundled_vulkan -ne 'True') { throw "${name}: libmpv loaded, but not through the shipped Vulkan loader" }
}

& "$dist\nbv.exe" --sample $clip | Out-Host
if ($LASTEXITCODE) { throw 'Could not make a sample clip' }

$system = Test-Path "$env:SystemRoot\System32\vulkan-1.dll"
Write-Host "Runner has its own vulkan-1.dll: $system"
# As installed. With no system loader, this alone proves the shipped one works.
Invoke-Play $dist 'window' (-not $system)

if ($system) {
    $iso = Join-Path $tmp 'nbv-isolated'
    Remove-Item -Recurse -Force $iso -ErrorAction SilentlyContinue
    Copy-Item -Recurse $dist $iso
    # Same-length rename keeps the PE import table valid; Latin-1 round-trips bytes.
    $lat = [Text.Encoding]::Latin1
    $mpv = "$iso\libmpv-2.dll"
    $text = $lat.GetString([IO.File]::ReadAllBytes($mpv))
    $n = ([regex]::Matches($text, '(?i)vulkan-1\.dll')).Count
    if ($n -eq 0) { throw 'libmpv-2.dll does not name vulkan-1.dll; this test needs updating' }
    [IO.File]::WriteAllBytes($mpv, $lat.GetBytes(($text -replace '(?i)vulkan-1\.dll', 'vulkax-1.dll')))
    Move-Item "$iso\vulkan\vulkan-1.dll" "$iso\vulkan\vulkax-1.dll"
    Write-Host "Renamed $n reference(s) in libmpv-2.dll to vulkax-1.dll"
    Invoke-Play $iso 'window-shipped-loader' $true
}
