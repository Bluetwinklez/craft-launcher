# Lantern installation paths

New copies use `%LOCALAPPDATA%\Programs\Bluetwinklez\Lantern`. Updates restore the existing
registered folder, and an explicit `INSTALLFOLDER` wins. Lantern installs per user only, so its
self-update never needs elevation.

App updates ask Windows Installer which context (current account or machine) a product is
registered in. An unknown, invalid or conflicting context stops the update before download.

Run `./packaging/windows/test-install-policy.ps1 -OutputDirectory ./target/install-policy-tests`
on Windows with WiX 5.0.2 and its UI/Util extensions. The fixtures are deliberately
non-executable; never install them. They check compiled paths, identity and registration, not
real self-update, elevation, rollback or uninstall.
