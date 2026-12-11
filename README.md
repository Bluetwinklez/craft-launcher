# Lantern

Lantern installs, updates and opens the apps in its signed catalog on Windows x64, and keeps them up to date on its own.

- **Platform:** Windows x64
- **Download:** <https://github.com/Bluetwinklez/lantern/releases/latest>
- **Catalog:** <https://github.com/Bluetwinklez/lantern-catalog>
- **License:** MIT OR Apache-2.0

## Apps in the catalog

| App | What it does |
| :--- | :--- |
| [Noesis](https://github.com/Bluetwinklez/noesis) | Local-first notes, databases and AI research |
| [Feyzullah Ofis](https://github.com/Bluetwinklez/feyzullah-office) | A pixel-art office for Claude Code, Codex and Antigravity CLI agents |
| [GoodbyeDPI-TR](https://github.com/Bluetwinklez/goodbyedpi-tr) | GoodbyeDPI installer and service manager for Turkish networks |
| [Lantern Music](https://github.com/Bluetwinklez/lantern-music) | Native player for your Spotify library |
| [Lantern Word](https://github.com/Bluetwinklez/lantern-word) | Word processor |
| [Lantern Grid](https://github.com/Bluetwinklez/lantern-grid) | Spreadsheet |
| [Lantern Deck](https://github.com/Bluetwinklez/lantern-deck) | Presentation editor |
| [Lantern PDF](https://github.com/Bluetwinklez/lantern-pdf) | Read, organise, annotate, sign and protect PDFs |
| [Lantern Photo](https://github.com/Bluetwinklez/lantern-photo) | Image editor with layers and masks |
| [Lantern Fig](https://github.com/Bluetwinklez/lantern-fig) | Interface design and prototyping |
| [Lantern Design](https://github.com/Bluetwinklez/lantern-design) | Page layout and desktop publishing |
| [Lantern Film](https://github.com/Bluetwinklez/lantern-film) | Video editor |

The stable catalog decides which apps and versions Lantern offers.

## How installs are checked

- Each app installs from its own `Bluetwinklez/` repository, pinned in the signed catalog.
- Each download is checked against the release's `SHA256SUMS.txt` before it runs, and the MSI's identity is checked against the catalog entry.

More detail: [install sources](docs/install-sources.md), [hosted catalog](docs/hosted-catalog.md) and [release feed](docs/release-feed.md).

## Building from source

Lantern is a native egui/eframe app in Rust. From the repository root:

```powershell
cargo xtask ci          # format, clippy and tests
cargo run -p lantern    # start the desktop app
```

The workspace layout and coding rules are in [docs/development.md](docs/development.md) and [AGENTS.md](AGENTS.md).

## Licence and notices

Lantern is built on open-source code. Copyright and third-party notices are in [NOTICE](NOTICE) and [ATTRIBUTION.md](ATTRIBUTION.md).
