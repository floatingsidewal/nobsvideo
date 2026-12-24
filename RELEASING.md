# Releasing NoBSVideo

Releases are built in GitHub Actions ([release.yml](.github/workflows/release.yml)):
`NoBSVideo-<version>-windows-x64.zip` and `NoBSVideo-<version>-windows-arm64.zip`
(each with nbv.exe and its own libmpv-2.dll) plus `SHA256SUMS.txt`. Each
architecture is built and tested natively, on `windows-latest` and
`windows-11-arm`. [ci.yml](.github/workflows/ci.yml) does the same for every
push to `main`, including real encodes through libmpv. The release also runs
the preview handler on a sample clip and keeps a `preview-<arch>` artifact
showing what it drew. Runners have no GPU, so that step records but never
blocks.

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
wingetcreate new https://github.com/floatingsidewal/nobsvideo/releases/download/v0.1.0/NoBSVideo-0.1.0-windows-x64.zip https://github.com/floatingsidewal/nobsvideo/releases/download/v0.1.0/NoBSVideo-0.1.0-windows-arm64.zip
```

Answer with the values in `packaging/winget/` (zip installer, nested portable
`nbv.exe`, command alias `nbv`, one installer per architecture), or fill in
`@VERSION@`, `@SHA256_X64@`, `@SHA256_ARM64@` and `@DATE@` in those templates
(the hashes are in the release's `SHA256SUMS.txt`) and run
`wingetcreate submit packaging/winget`. Microsoft's checks and review usually
take a day or two.

After that, with the `WINGET_TOKEN` secret set (a classic GitHub token with the
`public_repo` scope; the account needs a fork of microsoft/winget-pkgs), each
release opens the winget pull request by itself, with both installers.

## libmpv

`fetch-mpv.ps1` pins one libmpv build per architecture by SHA-256, and checks
that each DLL is built for the right machine. The builds are ours, made from
pinned sources by [libmpv.yml](.github/workflows/libmpv.yml); see
[engine/README.md](engine/README.md). They are published as a `libmpv-<date>`
pre-release, always together with the source archive they were built from: the
GPL requires that source for as long as a NoBSVideo release ships the DLL, so
don't delete one that a release uses.

To move to a newer one:

1. Change `engine/engine.json` on a branch whose name starts with `libmpv-`, and
   push it. The workflow builds both DLLs and compares them with the old ones.
2. From that run, download `libmpv-x64`, `libmpv-arm64` and `libmpv-source`.
   Check that `SOURCE.sha256` in both matches the source archive. Add
   `packaging/LICENSE-GPL-3.0.txt` to each folder and zip its contents as
   `libmpv-<date>-<arch>.zip`; name the source `libmpv-<date>-source.tar.xz`.
3. Publish all three, plus `SHA256SUMS.txt`, on the commit that was built:
   `gh release create libmpv-<date> <files> --target <commit> --prerelease`.
4. Put the new tag and hashes in `fetch-mpv.ps1`, and the new tag, table and
   commit in `THIRD-PARTY.md`.
5. Play a video on a real PC: GitHub's machines have no GPU, so hardware
   decoding isn't covered.

## Local builds

`pwsh ./build.ps1 [-Arch x64|arm64] [-Test]` builds the zip in `dist\` and
leaves a runnable copy in `dist\<arch>\nbv\`. Building ARM64 on an x64 PC needs
the "MSVC ARM64 build tools" component of the VS 2022 Build Tools. Tests only
run on a machine of the matching architecture.
