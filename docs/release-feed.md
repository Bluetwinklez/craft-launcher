# Release feed

Lantern learns about new releases from one signed file instead of asking GitHub's API once per app
(60 unauthenticated requests an hour, shared by every machine on the network).

- **Where:** `https://raw.githubusercontent.com/Bluetwinklez/lantern-catalog/feed/releases.toml` and its
  detached `releases.toml.sig` (`lantern_core::feed::FEED_URL`).
- **Who writes it:** the `Release feed` workflow in `Bluetwinklez/lantern-catalog`
  (`catalog/release_feed.py`), every 15 minutes, when the catalog changes, and on demand
  (`gh workflow run release-feed.yml -R Bluetwinklez/lantern-catalog`). It lists the launcher and every app
  of both catalog channels with their newest stable, prerelease and nightly release, including each
  asset's SHA-256 from GitHub.
- **Signing:** its own Ed25519 key. The private key is the catalog repository's
  `RELEASE_FEED_SIGNING_KEY` secret (backup in `%USERPROFILE%\.lantern\release-feed-signing.key`); the
  public key is pinned in `crates/core/assets/release-feed-public-key.pem`. The catalog key, which
  decides which apps exist and how they install, never enters CI.
- **Trust:** the feed only vouches for release metadata. Downloads must still be the exact
  `https://github.com/<pinned repo>/releases/download/<tag>/<name>` links and pass the release's
  checksums and the MSI identity check, so a leaked feed key can at worst hold back or misreport
  versions. Entries older than a day (`MAX_AGE`) are not trusted.
- **Fallback:** apps or channels the feed doesn't list, a stale feed, or one that fails to download or
  verify send Lantern to GitHub as before ([github-budget.md](github-budget.md) keeps that within budget).
- **Rotating the key:** generate a new pair, replace the secret and both public key files, re-sign
  `crates/core/assets/release-feed-fixture.toml` (an empty, expired test feed), and ship a Lantern release.
