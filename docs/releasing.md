# Releasing

Lantern ships for Windows x64 only.

## Continuous updates

Every push to `main` (ignoring `*.md` and `docs/**`) runs `.github/workflows/continuous.yml`, which publishes a `v1.0.<run>` GitHub Release with the MSI, the portable zip and `SHA256SUMS.txt`, signs the sums into `SHA256SUMS.txt.sig` with the `CRAFT_HUB_UPDATE_KEY` repository secret (an Ed25519 private key in PEM format) and keeps the 5 newest `v1.0.*` releases. Installed copies verify the signature against `crates/native/update-public-key.pem`, install the new MSI and relaunch.

Without the secret the workflow warns and uploads the build as a workflow artifact only.

## Tagged releases

A `vX.Y.Z` tag runs `.github/workflows/release.yml`, which checks the tag against `[workspace.package] version` and creates a draft release.

## The installer

The MSI is per-user (no UAC prompt), by default into `%LOCALAPPDATA%\Programs\Bluetwinklez\Lantern`. The folder and the desktop-shortcut choice are recorded under `HKCU\Software\Bluetwinklez\Lantern` and reused by the next version. Self-update runs it with `/passive`. `portable.txt` beside `lantern.exe` switches on portable mode (`LanternData\` next to the exe).

`apps/lantern/build.rs` reads `LANTERN_BUILD_SHA` / `LANTERN_BUILD_DATE` and embeds `assets/app-icon/lantern.ico`, failing the build when `LANTERN_REQUIRE_WINRES=1` and it can't.

## Signed catalog at build time

For an offline or reproducible build, set `LANTERN_CATALOG_DIR` to a snapshot containing `launcher-catalog.toml`, its `.sig` and the icon files. The build verifies the signature and icon digests. The default build uses the network and a verified cache under the Cargo target directory.
