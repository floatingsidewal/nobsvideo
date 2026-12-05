# Releasing NoBSVideo

Releases are built in GitHub Actions ([release.yml](.github/workflows/release.yml)):
`NoBSVideo-<version>-windows-x64.zip` (nbv.exe and libmpv-2.dll) plus
`SHA256SUMS.txt`. [ci.yml](.github/workflows/ci.yml) builds and tests every push
to `main`, including real encodes through libmpv.

## Cut a release

1. Bump `version` in `Cargo.toml`, run `cargo build` so `Cargo.lock` follows, and
   commit to `main`.
2. Do either of these:
   - In GitHub: **Actions > Release > Run workflow**, on `main`, tick **publish**
     (`gh workflow run release.yml -f publish=true`).
   - Or push a tag: `git tag v0.2.0 && git push origin v0.2.0`.

A manual run without **publish** only builds, which is a safe way to test the pipeline.

## winget

**The first version is submitted by hand**, because the automation can only
update a package that already exists in
[microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs):

```
winget install Microsoft.WingetCreate
wingetcreate new https://github.com/floatingsidewal/nobsvideo/releases/download/v0.1.0/NoBSVideo-0.1.0-windows-x64.zip
```

Answer with the values in `packaging/winget/` (zip installer, nested portable
`nbv.exe`, command alias `nbv`), or fill in `@VERSION@`, `@SHA256@` and `@DATE@`
in those templates and run `wingetcreate submit packaging/winget`. Microsoft's
checks and review usually take a day or two.

After that, with the `WINGET_TOKEN` secret set (a classic GitHub token with the
`public_repo` scope; the account needs a fork of microsoft/winget-pkgs), each
release opens the winget pull request by itself.

## libmpv

`fetch-mpv.ps1` pins one libmpv build by name and SHA-256. It downloads from a
`libmpv-<tag>` release in this repository first and from
shinchiro/mpv-winbuild-cmake second, because shinchiro removes old builds. When
moving to a new build, upload its `.7z` to a `libmpv-<tag>` release here:

```
gh release create libmpv-20261204 vendor/mpv/mpv-dev-x86_64-20261204-git-97f1d50712.7z \
  --title "libmpv 20261204 (build input)" --notes "Pinned libmpv used to build NoBSVideo. Not an app release." --prerelease
```

## Local builds

`pwsh ./build.ps1` builds the zip in `dist\` and leaves a runnable copy in
`dist\nbv\`.
