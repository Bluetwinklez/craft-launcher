# Development notes

Facts about the code that `AGENTS.md` summarises.

## Workspace map

```text
crates/
  core      lantern-core      pure: the app catalog, versions, GitHub release parsing,
                              picking the right asset
  native    lantern-native    desktop only: HTTP, detecting installed apps, download,
                              verify and install
  ui-egui   lantern-ui-egui   the egui UI
apps/
  lantern                     desktop shell (eframe): window, tray icon, notifications
xtask/                        cargo xtask ci | version | ico
packaging/windows/            the MSI and portable zip
assets/app-icon/              the launcher's own icon renders
assets/brand/                 the Lantern mark
assets/fonts/                 bundled fonts (OFL-1.1)
```

`core` depends on no other workspace crate. `native` uses `core`. `ui-egui` uses `core`, and `native` only behind `cfg(not(target_arch = "wasm32"))` or through a trait the desktop shell implements. Windows, tray icons and notifications are opened only in the app.

Lantern ships for Windows x64 only.

## Errors and tests

- Errors use each crate's error type and `?`. Production crate roots (`lib.rs`, each binary's `main.rs`, `xtask`) carry `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]`.
- Release parsing and asset picking in `core` are tested with real GitHub release JSON fixtures under `crates/core/tests/fixtures/`.
- `lantern-core`'s `test-support` feature (off by default) gives tests that activate no catalog the fixture apps in `test_catalog`.

## Look and feel

Square corners, 1 px hairlines and Figtree typography. Colours come from `theme::Tokens`. Widgets live in `widgets.rs`. Animations follow Windows' "Animation effects" setting.

## Languages

Every user-facing string goes through `crates/ui-egui/src/i18n`: `tl!("...")` for literals, `fmt` for `{placeholders}`, `tn` for counts. English in the code is the lookup key. Catalogs are the `*.tsv` files there. Product and app names stay in English.

## Offline builds

`crates/core/build.rs` fetches and verifies the signed catalog and its icons, with `crates/core/seed/` as the offline fallback, from `Bluetwinklez/lantern-catalog` and caches them under the Cargo target directory. For an offline or reproducible build, set `LANTERN_CATALOG_DIR`; see [releasing.md](releasing.md).
