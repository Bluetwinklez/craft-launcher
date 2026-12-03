# Craft Hub app icon

The app icon is the **Craft Hub mark**: a teal rounded square with a white hub and four spokes.
It is our own work, drawn for this fork. Source: [`assets/brand/craft-hub-mark.svg`](../brand/craft-hub-mark.svg).
It replaces the ArtCraft "A" mark, which forks must remove (`docs/brand/LICENSE-brand.txt`).

## Files

- `artcraft-launcher.svg`: a copy of `assets/brand/craft-hub-mark.svg`; also the hicolor scalable icon.
- `artcraft-launcher-1024.png`: 1024 px render with a transparent margin.
- `artcraft-launcher.icns`: macOS bundle icon, packed by `cargo xtask icns`.
- `artcraft-launcher.ico`: Windows icon, 16–256 px, packed by `cargo xtask ico`, embedded in
  `craft-hub.exe` by `apps/artcraft-launcher/build.rs` and used by the MSI.
- `hicolor/<size>/apps/ai.storyteller.artcraft-launcher.png` (16–512) and the scalable SVG.
- The tray icon is the same mark: `assets/brand/craft-hub-mark-64.png` (colour) and
  `assets/brand/craft-hub-mark-black-44.png` (black silhouette).

The PNGs are drawn with System.Drawing to the same geometry as the SVG (128-unit grid). The file
names keep the upstream stems so the build and packaging scripts stay unchanged.
