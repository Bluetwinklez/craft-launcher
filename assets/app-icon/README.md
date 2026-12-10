# Lantern app icon

The app icon is the Lantern mark, our own work. Source: [`assets/brand/lantern-mark.svg`](../brand/lantern-mark.svg).

- `lantern.svg`: a copy of the source.
- `lantern-1024.png`, `lantern-256.png`: renders; the 256 px one is the window icon and the installer art's mark.
- `lantern.ico`: Windows icon, 16-256 px, packed by `cargo xtask ico`, embedded in `lantern.exe` by `apps/lantern/build.rs` and used by the MSI.
- The tray icon is the same mark: `assets/brand/lantern-mark-64.png` and `lantern-mark-black-44.png`.
