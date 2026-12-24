# Puts the ready-made libmpv that NoBSVideo 0.1.x shipped into old\, for
# engine/verify.py to compare a new engine with: it has encoders that ours
# leaves out, which make the test clips. GitHub Actions only; never shipped.
param([Parameter(Mandatory = $true)][ValidateSet('x64', 'arm64')][string]$Arch)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
$name, $sha = @{
    x64   = 'mpv-dev-x86_64-20261204-git-97f1d50712', 'EAB23D8F7CCDC68E09C12372338A23FEE8E279E6F74DDCCC5B449CF2919AD201'
    arm64 = 'mpv-dev-aarch64-20261204-git-97f1d50712', 'FEA8871269B75BB800F195173C20C1058D123719ED09E9E3634596C2835A9715'
}[$Arch]
New-Item -ItemType Directory -Force old | Out-Null
Invoke-WebRequest "https://github.com/floatingsidewal/nobsvideo/releases/download/libmpv-20261204/$name.7z" -OutFile "old\$name.7z"
if ((Get-FileHash "old\$name.7z").Hash -ne $sha) { throw "Hash mismatch for $name.7z" }
7z x -y -oold "old\$name.7z" libmpv-2.dll | Out-Null
if (-not (Test-Path old\libmpv-2.dll)) { throw 'libmpv-2.dll missing after extracting' }
# That build needs vulkan-1.dll, which not every runner has.
if (-not (Test-Path "$env:SystemRoot\System32\vulkan-1.dll")) {
    & "$PSScriptRoot\fetch-vulkan.ps1" -Arch $Arch
    Copy-Item "vendor\vulkan-$Arch\vulkan-1.dll" old
}
