# Fetches the pinned libmpv build (shinchiro/mpv-winbuild-cmake, x86-64) into
# vendor\mpv and checks its hash. Run from the repo root: pwsh ./fetch-mpv.ps1
# To move to a newer libmpv, change $Build and $Sha256 below.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$Build  = 'mpv-dev-x86_64-20261204-git-97f1d50712'
$Tag    = '20261204'
$Sha256 = 'EAB23D8F7CCDC68E09C12372338A23FEE8E279E6F74DDCCC5B449CF2919AD201'
$Urls = @(
    "https://github.com/floatingsidewal/nobsvideo/releases/download/libmpv-$Tag/$Build.7z",
    "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/$Tag/$Build.7z"
)

$dir = Join-Path $PSScriptRoot 'vendor\mpv'
$dll = Join-Path $dir 'libmpv-2.dll'
$stamp = Join-Path $dir 'BUILD'
if ((Test-Path $dll) -and (Test-Path $stamp) -and ((Get-Content $stamp) -eq $Build)) {
    Write-Host "libmpv $Build is already in vendor\mpv"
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
Set-Content $stamp $Build
Write-Host ("vendor\mpv\libmpv-2.dll ({0:N0} MB)" -f ((Get-Item $dll).Length / 1MB))
