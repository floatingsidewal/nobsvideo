# Builds dist\NoBSVideo-<version>-windows-x64.zip (nbv.exe + libmpv-2.dll) and
# leaves a runnable copy in dist\nbv. Run from the repo root: pwsh ./build.ps1
# -Test also runs the tests, including the ones that encode real video.
param([switch]$Test)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }

& "$PSScriptRoot\fetch-mpv.ps1"
if ($Test) {
    $env:PATH = "$PSScriptRoot\vendor\mpv;$env:PATH"
    cargo test --locked -- --include-ignored
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$out = 'dist\nbv'
Remove-Item -Recurse -Force dist -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item target\release\nbv.exe, vendor\mpv\libmpv-2.dll, LICENSE, THIRD-PARTY.md $out
$zip = "dist\NoBSVideo-$version-windows-x64.zip"
Compress-Archive -Path "$out\*" -DestinationPath $zip -CompressionLevel Optimal
Write-Host ("{0} ({1:N1} MB)" -f $zip, ((Get-Item $zip).Length / 1MB))
