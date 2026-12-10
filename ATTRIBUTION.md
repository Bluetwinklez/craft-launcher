# Attribution

Every non-code asset in this repository, with its author, source and license. Lantern's
own code and original assets are MIT OR Apache-2.0 (see [`LICENSE-MIT`](LICENSE-MIT),
[`LICENSE-APACHE`](LICENSE-APACHE) and [`NOTICE`](NOTICE)). When you add an asset, add a row here
in the same change; third-party assets must be permissively licensed and keep their license file
next to them.

## Bundled in the app

| Path | Title | Author | Source | License |
|---|---|---|---|---|
| `assets/social/linkedin.svg` | LinkedIn logo, linking to ArtCraft's company page | Fonticons, Inc. ([Font Awesome Free](https://fontawesome.com) 6.7.2) | Font Awesome Free `svgs/brands/linkedin.svg`; white fill and a square view box, see [`assets/social/README.md`](assets/social/README.md) | CC BY 4.0. The logo is a trademark of LinkedIn Corporation. |
| `assets/social/x.svg`, `youtube.svg`, `tiktok.svg`, `instagram.svg`, `discord.svg` | X, YouTube, TikTok, Instagram and Discord logos, linking to ArtCraft's accounts | [Simple Icons](https://simpleicons.org/) contributors | Simple Icons, `fill` set to white for tinting; see [`assets/social/README.md`](assets/social/README.md) | CC0 1.0. The logos are trademarks of X Corp., Google LLC, TikTok / ByteDance, Meta Platforms, Inc. and Discord Inc. |
| `assets/social/github.svg`, `assets/social/globe.svg` | GitHub logo (linking to ArtCraft's GitHub) and a globe (linking to ArtCraft's website) | [Simple Icons](https://simpleicons.org/) contributors; [Lucide](https://lucide.dev) contributors | Simple Icons `github.svg` and Lucide `globe.svg` (lucide-static 0.468.0), white for tinting; see [`assets/social/README.md`](assets/social/README.md) | CC0 1.0 (GitHub logo; a trademark of GitHub, Inc.); ISC (globe) |
| `assets/ui-icons/settings.svg`, `assets/ui-icons/bell.svg` | Settings gear and announcements bell in the window header | [Lucide](https://lucide.dev) contributors (portions from Feather, Cole Bemis) | Lucide `settings.svg` and `bell.svg` (lucide-static 0.468.0), white for tinting; see [`assets/ui-icons/README.md`](assets/ui-icons/README.md) | ISC (portions MIT) |
| `assets/ui-icons/arrow-right.svg`, `assets/ui-icons/arrow-up-right.svg`, `assets/ui-icons/boxes.svg`, `assets/ui-icons/check.svg`, `assets/ui-icons/chevron-down.svg`, `assets/ui-icons/download.svg`, `assets/ui-icons/ellipsis.svg`, `assets/ui-icons/grid-3x3.svg`, `assets/ui-icons/layout-grid.svg`, `assets/ui-icons/list.svg`, `assets/ui-icons/minus.svg`, `assets/ui-icons/paintbrush.svg`, `assets/ui-icons/palette.svg`, `assets/ui-icons/plus.svg`, `assets/ui-icons/puzzle.svg`, `assets/ui-icons/refresh-cw.svg`, `assets/ui-icons/search.svg`, `assets/ui-icons/sliders.svg`, `assets/ui-icons/sliders-horizontal.svg`, `assets/ui-icons/square.svg`, `assets/ui-icons/star.svg`, `assets/ui-icons/x.svg` | Launcher interface glyphs, normalized to 1.75 px compound strokes | Lucide contributors | [Lucide 0.468.0](https://github.com/lucide-icons/lucide/tree/f12b0de177fbc2a6795e99be065887e72b237123/icons) | ISC |
| `assets/ui-icons/apple.svg`, `windows.svg`, `linux.svg`, `freebsd.svg` | Supported platforms in app details | [Simple Icons](https://simpleicons.org/) contributors | Simple Icons 11.10.0, white for tinting; see [`assets/ui-icons/README.md`](assets/ui-icons/README.md) | CC0 1.0. Platform marks belong to their respective owners. |
| `assets/fonts/Figtree-Variable.ttf` | Figtree variable (launcher interface) | The Figtree Project Authors | [Google Fonts at 979fa3c](https://github.com/google/fonts/tree/979fa3c1cbe8271f2e435dc57a78d35e46944159/ofl/figtree) | SIL OFL 1.1, [licence](assets/fonts/OFL-Figtree.txt) |
| `assets/fonts/Inter-Variable.ttf` | Inter 4.001, variable (body text) | The Inter Project Authors (Rasmus Andersson) | Google Fonts, <https://github.com/google/fonts/tree/main/ofl/inter> (`Inter[opsz,wght].ttf`, renamed) | SIL OFL 1.1, [`assets/fonts/OFL-Inter.txt`](assets/fonts/OFL-Inter.txt) |
| `assets/fonts/Archivo-Variable.ttf` | Archivo 2.001, variable (headings and app names) | The Archivo Project Authors (Omnibus-Type) | Google Fonts, <https://github.com/google/fonts/tree/main/ofl/archivo> (`Archivo[wdth,wght].ttf`, renamed) | SIL OFL 1.1, [`assets/fonts/OFL-Archivo.txt`](assets/fonts/OFL-Archivo.txt) |
| `assets/fonts/GeistMono-Variable.ttf` | Geist Mono 1.701, variable (labels and buttons) | The Geist Project Authors (Vercel) | Google Fonts, <https://github.com/google/fonts/tree/main/ofl/geistmono> (`GeistMono[wght].ttf`, renamed) | SIL OFL 1.1, [`assets/fonts/OFL-GeistMono.txt`](assets/fonts/OFL-GeistMono.txt) |
| (dependency) `epaint_default_fonts/fonts/NotoEmoji-Regular.ttf` | Noto Emoji Regular, monochrome emoji fallback for arbitrary release-note, feed and alert text | The Noto Project Authors (Google) | Bundled transitively by `egui 0.37`'s `monochrome_emoji_fonts` feature from `epaint_default_fonts`; <https://github.com/storytold/egui/tree/6d518fc799681571963842f95b55a6b68431b15a/crates/epaint_default_fonts/fonts> | SIL OFL 1.1, `epaint_default_fonts/fonts/OFL.txt`; see also the dependency `README` and egui `README.md` |
| (dependency) `epaint_default_fonts/fonts/emoji-icon-font.ttf` | emoji-icon-font, monochrome symbol/emoji fallback | John Slegers | Bundled transitively by `egui 0.37`'s `monochrome_emoji_fonts` feature from `epaint_default_fonts`; <https://github.com/jslegers/emoji-icon-font> | MIT, Copyright (c) 2014 John Slegers, `epaint_default_fonts/fonts/emoji-icon-font-mit-license.txt` |
| (dependency) `epaint_default_fonts/fonts/egui-icons.ttf` | egui-icons, five-glyph subset of emoji-icon-font | John Slegers | [egui 6d518fc7](https://github.com/storytold/egui/tree/6d518fc799681571963842f95b55a6b68431b15a/crates/epaint_default_fonts/fonts); included by default_fonts independently of monochrome_emoji_fonts | MIT, Copyright (c) 2014 John Slegers; full upstream text in `NOTICE` |
| (dependency) `epaint_default_fonts/fonts/Ubuntu-Light.ttf` | Ubuntu Light, default font fallback | Canonical Ltd. | [Pinned egui source](https://github.com/storytold/egui/tree/6d518fc799681571963842f95b55a6b68431b15a/crates/epaint_default_fonts/fonts) | Ubuntu Font Licence 1.0; full upstream text and copyright in `NOTICE` |
| (dependency) `epaint_default_fonts/fonts/Hack-Regular.ttf` | Hack Regular, default monospace fallback | Source Foundry Authors; Bitstream Inc.; DejaVu contributors | [Pinned egui source](https://github.com/storytold/egui/tree/6d518fc799681571963842f95b55a6b68431b15a/crates/epaint_default_fonts/fonts) | MIT and Bitstream Vera License; DejaVu work public domain; full upstream notices in `NOTICE` |

## Documentation and README

## Catalog

`crates/core/seed/` holds the signed catalog of each channel and its app icons, copied from
`Bluetwinklez/lantern-catalog`; each app's icon belongs to that app.

## Hosted catalog verification

| Path                                                 | Title                                     | Author        | Source                                               | License           |
| ---------------------------------------------------- | ----------------------------------------- | ------------- | ---------------------------------------------------- | ----------------- |
| `crates/core/assets/launcher-catalog-public-key.pem` | Launcher catalog Ed25519 verification key | ArtCraft Team | Maintainer-supplied website catalog signing keypair  | MIT OR Apache-2.0 |

## Linux release signing key

| Path | Title | Author | Source | License |
|---|---|---|---|---|

## External native signing test fixture (not bundled)

| Manifest | Title | Author | Source and version | License and acquisition |
|---|---|---|---|---|
| `crates/native/tests/fixtures/windows-signed-reference.json` | Signed `pwsh.exe` read-only native-verification reference | Microsoft Corporation | Official PowerShell v7.7.0 `PowerShell-7.7.0-win-x64.zip`, exact URL/archive and root-entry hashes in the manifest | MIT, upstream versioned `LICENSE.txt`; provision externally from the original release, hash before extraction, keep upstream notices alongside it. No binary is vendored, executed, bundled or installed by the test. |

## Reviewed Nightly supply table (not bundled)

| Path | Title | Author | Source | License |
|---|---|---|---|---|

## Native filesystem dependency

| Dependency | Author | Source and version | License |
|---|---|---|---|
| `rustix` | The rustix project developers | <https://github.com/bytecodealliance/rustix>, 1.1.5 (already locked; now directly used for Nightly held-directory operations) | MIT, selected from upstream's offered license alternatives; permission notice in `NOTICE` |
