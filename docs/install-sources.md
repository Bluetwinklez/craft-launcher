# Where the launcher downloads from

- Each app installs from its own `Bluetwinklez/` repository, pinned in the signed catalog.
- Each download is verified against the release's `SHA256SUMS.txt` before it is run, and the MSI's identity is checked against the catalog entry.
- Requests send the User-Agent `Lantern/<version>` and no personal details.
