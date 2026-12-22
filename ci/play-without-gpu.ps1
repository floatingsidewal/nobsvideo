# Runs nbv on a GitHub runner, which has no GPU and no graphics driver, and
# fails unless:
#  - with a clip, video really plays, drawn with the CPU;
#  - started with no file, as winget's validation does, it keeps running with
#    no error dialog;
#  - both times libmpv-2.dll and vulkan-1.dll are the copies shipped next to
#    nbv.exe (a runner's own System32 vulkan-1.dll must not be what works).
# Run from the repo root after build.ps1: pwsh ci/play-without-gpu.ps1 -Arch x64
# Also runs in Windows PowerShell 5.1 (Windows Sandbox has nothing newer).
# -NoVulkan is for a libmpv that does not use Vulkan: then vulkan-1.dll must be
# neither shipped nor loaded.
param([Parameter(Mandatory = $true)][ValidateSet('x64', 'arm64')][string]$Arch, [switch]$NoVulkan)
$ErrorActionPreference = 'Stop'
$dist = (Resolve-Path "dist\$Arch\nbv").Path
$nbv = Join-Path $dist 'nbv.exe'
$tmp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
$clip = Join-Path $tmp 'clip.mp4'
if ($NoVulkan -and (Test-Path (Join-Path $dist 'vulkan-1.dll'))) { throw "$dist has a vulkan-1.dll" }
foreach ($f in @('libmpv-2.dll') + @(if (-not $NoVulkan) { 'vulkan-1.dll' })) {
    if (-not (Test-Path (Join-Path $dist $f))) { throw "$dist has no $f; build with -Vulkan" }
}
Write-Host "Runner has its own vulkan-1.dll: $(Test-Path "$env:SystemRoot\System32\vulkan-1.dll")"

function Assert-Shipped([string]$what, [string]$path) {
    if ($NoVulkan) {
        if ($path) { throw "${what}: vulkan-1.dll was loaded from $path" }
        return
    }
    if (-not $path) { throw "${what}: vulkan-1.dll was not loaded" }
    if ((Split-Path $path -Parent).TrimEnd('\') -ne $dist.TrimEnd('\')) { throw "${what}: vulkan-1.dll came from $path, not from $dist" }
}

& $nbv --sample $clip | Out-Host
if ($LASTEXITCODE) { throw 'Could not make a sample clip' }

# 1. Play a clip; nbv writes window.png and a report, then quits.
$png = Join-Path $tmp 'window.png'
Remove-Item $png, "$png.txt" -ErrorAction SilentlyContinue
$env:NBV_SNAPSHOT = $png
$env:NBV_SNAPSHOT_SETUP = 'info'
$p = Start-Process $nbv -ArgumentList "`"$clip`"" -PassThru
if (-not $p.WaitForExit(120000)) { $p.Kill(); throw 'nbv did not finish within 2 minutes' }
Remove-Item Env:NBV_SNAPSHOT, Env:NBV_SNAPSHOT_SETUP
if (-not (Test-Path "$png.txt")) { throw 'nbv exited without drawing its window' }
$r = @{}
Get-Content "$png.txt" | ForEach-Object { $k, $v = $_ -split '=', 2; $r[$k] = $v }
Write-Host "play: $(($r.GetEnumerator() | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ', ')"
if ($r.player -ne 'ok') { throw "play: libmpv did not start: $($r.player)" }
if ($r.has_video -ne 'true') { throw 'play: no video track was decoded' }
if ($r.drawing -ne 'cpu') { throw "play: expected CPU drawing on a machine with no GPU, got $($r.drawing)" }
if ([int]$r.cpu_frames -lt 2) { throw "play: only $($r.cpu_frames) video frames were drawn" }
if ([double]$r.position -le 0) { throw 'play: playback did not advance' }
Assert-Shipped 'play' $r.vulkan

# 2. Start with no file, as winget's validation does, and leave it running.
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class NbvWindows {
    delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    public static List<string> Of(uint pid) {
        var r = new List<string>();
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p);
            if (p == pid && IsWindowVisible(h)) {
                var c = new StringBuilder(256); var t = new StringBuilder(512);
                GetClassName(h, c, 256); GetWindowText(h, t, 512);
                r.Add(c + "|" + t);
            }
            return true;
        }, IntPtr.Zero);
        return r;
    }
}
'@
$p = Start-Process $nbv -PassThru
Start-Sleep 20
if ($p.HasExited) { throw "start: nbv exited by itself (code $($p.ExitCode))" }
try {
    $wins = [NbvWindows]::Of([uint32]$p.Id)
    Write-Host "start: windows: $($wins -join '; ')"
    $dialog = $wins | Where-Object { $_ -like '#32770|*' }
    if ($dialog) { throw "start: nbv shows a dialog: $dialog" }
    if (-not ($wins | Where-Object { $_ -like '*NoBSVideo*' })) { throw 'start: the NoBSVideo window is not showing' }
    $p.Refresh()
    $mods = $p.Modules | Where-Object { $_.ModuleName -in 'libmpv-2.dll', 'vulkan-1.dll' }
    $mods | ForEach-Object { Write-Host "start: loaded $($_.FileName)" }
    $mpv = $mods | Where-Object ModuleName -eq 'libmpv-2.dll'
    if (-not $mpv) { throw 'start: libmpv-2.dll is not loaded' }
    Assert-Shipped 'start' ($mods | Where-Object ModuleName -eq 'vulkan-1.dll').FileName
} finally {
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    [void]$p.WaitForExit(15000)
}
Write-Host "nbv plays without a GPU, using the libmpv$(if (-not $NoVulkan) { ' and Vulkan loader' }) it ships."
