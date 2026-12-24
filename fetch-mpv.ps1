# Fetches the pinned libmpv build (see engine/README.md) for x64 or arm64 into
# vendor\mpv (x64) or vendor\mpv-arm64, and checks its hash.
# Run from the repo root: pwsh ./fetch-mpv.ps1 [-Arch x64|arm64]
# To move to a newer libmpv, change $Tag and both hashes below (RELEASING.md).
param([ValidateSet('x64', 'arm64')][string]$Arch = 'x64')
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$Tag = 'libmpv-20261224'
$Pins = @{
    x64   = @{ Sha256 = '7F80C524B759E0158A63816BF4861E6F015DA1F8690D91C9BA82106E11DFDD84'; Dir = 'vendor\mpv' }
    arm64 = @{ Sha256 = '2B6DDB08875BAE9968E32BC744D4FCCB8A58C681709F0DFF62CE9456B8C2AE3A'; Dir = 'vendor\mpv-arm64' }
}
$Build = "$Tag-$Arch"
$Sha256 = $Pins[$Arch].Sha256
$Url = "https://github.com/floatingsidewal/nobsvideo/releases/download/$Tag/$Build.zip"

$dir = Join-Path $PSScriptRoot $Pins[$Arch].Dir
$dll = Join-Path $dir 'libmpv-2.dll'
$notices = Join-Path $dir 'NOTICES-libmpv.txt'
$stamp = Join-Path $dir 'BUILD'
if ((Test-Path $dll) -and (Test-Path $notices) -and (Test-Path $stamp) -and ((Get-Content $stamp) -eq $Build)) {
    Write-Host "$Build is already in $($Pins[$Arch].Dir)"
    exit 0
}
New-Item -ItemType Directory -Force $dir | Out-Null
$archive = Join-Path $dir "$Build.zip"
if (-not ((Test-Path $archive) -and (Get-FileHash $archive).Hash -eq $Sha256)) {
    Write-Host "Downloading $Url"
    Invoke-WebRequest $Url -OutFile $archive
}
$hash = (Get-FileHash $archive).Hash
if ($hash -ne $Sha256) { throw "Hash mismatch for $Build.zip: got $hash" }
Expand-Archive $archive $dir -Force
foreach ($f in $dll, $notices) { if (-not (Test-Path $f)) { throw "$f missing after extracting $Build.zip" } }

# Make sure the DLL is for the machine we asked for (PE header machine field).
$bytes = [IO.File]::ReadAllBytes($dll)
$machine = [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3c) + 4)
$want = @{ x64 = 0x8664; arm64 = 0xAA64 }[$Arch]
if ($machine -ne $want) { throw ("{0} libmpv-2.dll is for machine 0x{1:X4}, expected 0x{2:X4}" -f $Arch, $machine, $want) }

Set-Content $stamp $Build
Write-Host ("{0}\libmpv-2.dll ({1:N0} MB, {2})" -f $Pins[$Arch].Dir, ($bytes.Length / 1MB), $Arch)
