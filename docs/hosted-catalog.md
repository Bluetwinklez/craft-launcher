# Signed hosted catalog

The catalog lives in `Bluetwinklez/lantern-catalog` as `catalog/<channel>/apps-catalog.toml` with a detached `.sig`: a base64 Ed25519 signature over the exact TOML bytes. The public keys are compiled in from `crates/core/assets/`. The private keys stay on the maintainer's machine.

- `launcher-catalog.toml` beside it is the file maintainers edit; `catalog_tool.py sign` derives `apps-catalog.toml` from it without the bundled rows that earlier releases still require.
- The build bundles a signed seed (`crates/core/seed/`), so the launcher starts offline.
- Once per process the launcher fetches the published catalog, verifies it before parsing, and caches the TOML and signature together. Every cache read verifies the signature again. A network failure, bad signature or invalid document keeps the verified cache, then the bundled seed.
- A catalog is accepted or refused as a whole. A lower `catalog_sequence`, or different bytes at the same sequence, is refused. An accepted app's repository, publisher, name and installer identity can't change.
- A community app must come from a `Bluetwinklez/` repository and pins its MSI upgrade code. An app that disappears from the catalog while installed stays manageable.
- Icons must use the catalog's `<id>-<sha256>.png` filenames and pass digest and size checks before decoding.

Limits: 1 MiB catalog, 128-byte signature, 64 apps, 16 features per app, 256 KiB and 512 x 512 per icon.

Announcements and alerts use the same key from their own file: see [announcements.md](announcements.md).
