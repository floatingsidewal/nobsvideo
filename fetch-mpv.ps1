# Fetches the pinned libmpv build (shinchiro/mpv-winbuild-cmake) for x64 or
# arm64 into vendor\mpv (x64) or vendor\mpv-arm64, and checks its hash.
# Run from the repo root: pwsh ./fetch-mpv.ps1 [-Arch x64|arm64]
# To move to a newer libmpv, change $Tag, $Git and both hashes below.
param([ValidateSet('x64', 'arm64')][string]$Arch = 'x64')
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$Tag = '20261204'
$Git = 'git-97f1d50712'
$Pins = @{
    x64   = @{ Name = "mpv-dev-x86_64-$Tag-$Git";  Sha256 = 'EAB23D8F7CCDC68E09C12372338A23FEE8E279E6F74DDCCC5B449CF2919AD201'; Dir = 'vendor\mpv' }
    arm64 = @{ Name = "mpv-dev-aarch64-$Tag-$Git"; Sha256 = 'FEA8871269B75BB800F195173C20C1058D123719ED09E9E3634596C2835A9715'; Dir = 'vendor\mpv-arm64' }
}
$Build = $Pins[$Arch].Name
$Sha256 = $Pins[$Arch].Sha256
$Urls = @(
    "https://github.com/floatingsidewal/nobsvideo/releases/download/libmpv-$Tag/$Build.7z",
    "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/$Tag/$Build.7z"
)

$dir = Join-Path $PSScriptRoot $Pins[$Arch].Dir
$dll = Join-Path $dir 'libmpv-2.dll'
$stamp = Join-Path $dir 'BUILD'
if ((Test-Path $dll) -and (Test-Path $stamp) -and ((Get-Content $stamp) -eq $Build)) {
    Write-Host "libmpv $Build is already in $($Pins[$Arch].Dir)"
    exit 0
}
New-Item -ItemType Directory -Force $dir | Out-Null
$archive = Join-Path $dir "$Build.7z"
if (-not ((Test-Path $archive) -and (Get-FileHash $archive).Hash -eq $Sha256)) {
    $ok = $false
    foreach ($u in $Urls) {
        try {
            Write-Host "Downloading $u"
            Invoke-WebRequest $u -OutFile $archive
            $ok = $true
            break
        } catch {
            Write-Host "  not available ($($_.Exception.Message))"
        }
    }
    if (-not $ok) { throw "Could not download $Build. Pick a current build from shinchiro/mpv-winbuild-cmake and update this script." }
}
$hash = (Get-FileHash $archive).Hash
if ($hash -ne $Sha256) { throw "Hash mismatch for $Build.7z: got $hash" }

if (Get-Command 7z -ErrorAction SilentlyContinue) {
    7z x -y "-o$dir" $archive libmpv-2.dll include | Out-Null
} else {
    tar -xf $archive -C $dir
}
if (-not (Test-Path $dll)) { throw "libmpv-2.dll missing after extracting $Build.7z" }

# Make sure the DLL is for the machine we asked for (PE header machine field).
$bytes = [IO.File]::ReadAllBytes($dll)
$machine = [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3c) + 4)
$want = @{ x64 = 0x8664; arm64 = 0xAA64 }[$Arch]
if ($machine -ne $want) { throw ("{0} libmpv-2.dll is for machine 0x{1:X4}, expected 0x{2:X4}" -f $Arch, $machine, $want) }

Set-Content $stamp $Build
Write-Host ("{0}\libmpv-2.dll ({1:N0} MB, {2})" -f $Pins[$Arch].Dir, ($bytes.Length / 1MB), $Arch)
