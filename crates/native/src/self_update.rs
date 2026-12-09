//! Lantern's signed Windows MSI updates.

use std::ffi::OsString;
use std::fs;
#[cfg(any(windows, test))]
use std::path::{Path, PathBuf};
use std::time::Duration;

use artcraft_launcher_core::PackageKind;
use artcraft_launcher_core::platform::{Arch, Os, Platform};
use artcraft_launcher_core::protocol::JobPhase;
use artcraft_launcher_core::release::Release;
use artcraft_launcher_core::version::Version;
#[cfg(any(windows, test))]
use ed25519_dalek::Signature;
use ed25519_dalek::{VerifyingKey, pkcs8::DecodePublicKey};

use crate::http::{Http, Stop};
use crate::paths::Paths;

pub use craft_update::self_update::{FINISH_FLAG, Install, PRETEND_VAR};

const APPLY_FLAG: &str = "--craft-hub-apply-update";
const UPDATE_PUBLIC_KEY_PEM: &str = include_str!("../update-public-key.pem");
#[cfg(windows)]
const SUMS_FILE: &str = "SHA256SUMS.txt";
#[cfg(windows)]
const SIGNATURE_FILE: &str = "SHA256SUMS.txt.sig";

/// Where to download a new Lantern by hand.
pub const RELEASES_URL: &str = "https://github.com/Bluetwinklez/lantern/releases";

/// Returns the launcher version, including the development override.
pub fn current_version() -> Option<Version> {
    craft_update::self_update::current_version(&craft_update::suite::LAUNCHER, env!("CARGO_PKG_VERSION"))
}

fn update_key() -> Option<VerifyingKey> {
    VerifyingKey::from_public_key_pem(UPDATE_PUBLIC_KEY_PEM).ok()
}

/// Finds the MSI-installed copy for this user.
#[cfg(windows)]
pub fn current() -> Option<Install> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    let exe = std::env::current_exe().ok()?;
    // Lantern's key, or the one its MSI used before the rename.
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let install_dir: OsString = [r"Software\Bluetwinklez\Lantern", r"Software\Bluetwinklez\Craft Hub"]
        .iter()
        .find_map(|key| user.open_subkey(key).ok()?.get_value("InstallDir").ok())?;
    msi_install_at(&exe, Some(Path::new(&install_dir)))
}

#[cfg(not(windows))]
pub fn current() -> Option<Install> {
    None
}

#[cfg(any(windows, test))]
fn msi_install_at(exe: &Path, install_dir: Option<&Path>) -> Option<Install> {
    #[cfg(windows)]
    use dunce::canonicalize;
    #[cfg(not(windows))]
    use std::fs::canonicalize;

    let exe_dir = canonicalize(exe.parent()?).ok()?;
    let install_dir = canonicalize(install_dir?).ok()?;
    (exe_dir == install_dir).then(|| Install::Msi(exe.to_path_buf()))
}

pub fn is_self_updating() -> bool {
    matches!(current(), Some(Install::Msi(_))) && update_key().is_some()
}

/// craft-update's copy of `release`, read from `repo` (`""` for the launcher's own). craft-update
/// downloads only assets whose links belong to that repository.
fn to_update_release(release: &Release, repo: &str) -> craft_update::Release {
    craft_update::Release {
        repo: repo.to_string(),
        tag: release.tag.clone(),
        version: release.version.clone(),
        name: release.name.clone(),
        published_at: release.published_at,
        html_url: release.html_url.clone(),
        notes: release.notes.clone(),
        prerelease: release.prerelease,
        assets: release
            .assets
            .iter()
            .map(|a| craft_update::Asset { name: a.name.clone(), size: a.size, url: a.url.clone(), sha256: a.sha256.clone() })
            .collect(),
    }
}

fn to_update_platform(platform: Platform) -> craft_update::Platform {
    craft_update::Platform {
        os: match platform.os {
            artcraft_launcher_core::Os::Windows => craft_update::Os::Windows,
            artcraft_launcher_core::Os::MacOs => craft_update::Os::MacOs,
            artcraft_launcher_core::Os::Linux => craft_update::Os::Linux,
            artcraft_launcher_core::Os::FreeBsd => craft_update::Os::FreeBsd,
        },
        arch: match platform.arch {
            artcraft_launcher_core::Arch::X64 => craft_update::Arch::X64,
            artcraft_launcher_core::Arch::Arm64 => craft_update::Arch::Arm64,
            artcraft_launcher_core::Arch::X86 => craft_update::Arch::X86,
            artcraft_launcher_core::Arch::Riscv64 => craft_update::Arch::Riscv64,
        },
    }
}

/// Whether this release was scheduled in the past ten minutes.
pub fn just_updated_to(paths: &Paths, release: &Release) -> bool {
    let marker = paths.data.join("launcher-update").join("scheduled.txt");
    fs::metadata(&marker)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(10 * 60))
        && fs::read_to_string(marker).is_ok_and(|tag| tag == release.tag)
}

/// Returns the most recent update failure once.
pub fn take_failure(paths: &Paths) -> Option<String> {
    let marker = paths.data.join("launcher-update").join("failed.txt");
    let message = fs::read_to_string(&marker).ok()?;
    fs::remove_file(marker).ok()?;
    Some(message)
}

fn manual_update_error() -> String {
    format!("Lantern updates itself only when installed from its MSI and update signing is enabled. Download the new version from {RELEASES_URL}")
}

/// The release's MSI for `platform`: `lantern-<version>-windows-<arch>.msi` when the release has
/// it, else the `craft-hub-…` name every release had before the rename to Lantern.
fn msi_name(release: &Release, platform: Platform) -> Option<String> {
    let arch = match (platform.os, platform.arch) {
        (Os::Windows, Arch::X64) => "x64",
        (Os::Windows, Arch::Arm64) => "arm64",
        _ => return None,
    };
    let version = release.tag.strip_prefix('v').unwrap_or(&release.tag);
    let lantern = format!("lantern-{version}-windows-{arch}.msi");
    if release.assets.iter().any(|asset| asset.name == lantern) {
        return Some(lantern);
    }
    Some(format!("craft-hub-{version}-windows-{arch}.msi"))
}

/// The program to start once an update is in: the one that was running, or, when the update moved
/// it (a new install folder or program name), the one the install's registry key now names.
#[cfg(windows)]
fn restart_target(exe: &Path) -> PathBuf {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    if exe.is_file() {
        return exe.to_path_buf();
    }
    let user = RegKey::predef(HKEY_CURRENT_USER);
    [r"Software\Bluetwinklez\Lantern", r"Software\Bluetwinklez\Craft Hub"]
        .iter()
        .filter_map(|key| user.open_subkey(key).ok()?.get_value::<OsString, _>("InstallDir").ok())
        .flat_map(|dir| ["lantern.exe", "craft-hub.exe"].map(|name| Path::new(&dir).join(name)))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| exe.to_path_buf())
}

#[cfg(any(windows, test))]
fn verified_sha256(sums: &[u8], sig: &[u8], key: &VerifyingKey, name: &str) -> Result<String, String> {
    let raw = sig.try_into().map_err(|_| "The update signature must be 64 bytes.")?;
    key.verify_strict(sums, &Signature::from_bytes(raw)).map_err(|_| "The update checksum list has an invalid signature.")?;
    let text = std::str::from_utf8(sums).map_err(|_| "The update checksum list is not valid UTF-8.")?;
    for line in text.lines() {
        let Some((hash, entry)) = line.split_once(' ') else { continue };
        let entry = match entry.strip_prefix(' ') {
            Some(entry) => entry.strip_prefix('*').unwrap_or(entry),
            None => match entry.strip_prefix('*') {
                Some(entry) => entry,
                None => continue,
            },
        };
        if entry != name {
            continue;
        }
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
            return Err(format!("The update checksum for {name} is invalid."));
        }
        return Ok(hash.to_owned());
    }
    Err(format!("The signed update checksum list does not contain {name}."))
}

/// Downloads the signed MSI and schedules installation after this process exits.
#[allow(clippy::too_many_arguments)]
pub fn update(
    install: &Install,
    release: &Release,
    repo: &str,
    platform: Platform,
    http: &Http,
    paths: &Paths,
    stop: &Stop,
    phase: &mut dyn FnMut(JobPhase),
    last: &dyn Fn() -> Result<(), String>,
) -> Result<(), String> {
    let (Install::Msi(exe), Some(key)) = (install, update_key()) else {
        return Err(manual_update_error());
    };

    #[cfg(not(windows))]
    {
        let _ = (exe, key, release, repo, platform, http, paths, stop, phase, last);
        Err(format!("Lantern self-update is available only on Windows. Download the new version from {RELEASES_URL}"))
    }

    #[cfg(windows)]
    {
        use crate::http::Transfer;
        use artcraft_launcher_core::{catalog::LAUNCHER_REPO, release::valid_tag};

        if !valid_tag(&release.tag) {
            return Err("The Lantern release tag is invalid.".into());
        }
        let name = msi_name(release, platform).ok_or("No Lantern MSI is available for this platform.")?;
        let repo = if repo.is_empty() { LAUNCHER_REPO } else { repo };
        let prefix = format!("https://github.com/{repo}/releases/download/{}/", release.tag);

        let sums = http.get_bytes(&format!("{prefix}{SUMS_FILE}"), 64 * 1024)?.ok_or("The update checksum list was not found.")?;
        let sig = http.get_bytes(&format!("{prefix}{SIGNATURE_FILE}"), 1024)?.ok_or("The update signature was not found.")?;
        let sha = verified_sha256(&sums, &sig, &key, &name)?;
        let msi = paths.cache.join("launcher-update").join(&name);
        http.download(&format!("{prefix}{name}"), &msi, 0, &sha, stop, &mut |transfer| {
            phase(match transfer {
                Transfer::Bytes { done, total } => JobPhase::Downloading { done, total },
                Transfer::Reconnecting { done, total } => JobPhase::Reconnecting { done, total },
            });
        })?;
        phase(JobPhase::Verifying);
        last()?;

        schedule_update(paths, &release.tag, &msi, exe, &sums, &sig)
    }
}

#[cfg(windows)]
fn schedule_update(paths: &Paths, tag: &str, msi: &Path, exe: &Path, sums: &[u8], sig: &[u8]) -> Result<(), String> {
    use craft_update::process::{command, spawn_detached};

    let helper_dir = paths.cache.join("launcher-update-helper");
    match fs::remove_dir_all(&helper_dir) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not remove the previous Lantern update helper: {error}")),
    }
    fs::create_dir_all(&helper_dir).map_err(|error| format!("Could not create the Lantern update helper folder: {error}"))?;
    let helper = helper_dir.join("craft-hub-updater.exe");
    let current_exe = std::env::current_exe().map_err(|error| format!("Could not locate Lantern: {error}"))?;
    fs::copy(current_exe, &helper).map_err(|error| format!("Could not copy the Lantern update helper: {error}"))?;
    fs::write(helper_dir.join(SUMS_FILE), sums).map_err(|error| format!("Could not stage the update checksum list: {error}"))?;
    fs::write(helper_dir.join(SIGNATURE_FILE), sig).map_err(|error| format!("Could not stage the update signature: {error}"))?;

    let update_dir = paths.data.join("launcher-update");
    fs::create_dir_all(&update_dir).map_err(|error| format!("Could not create the Lantern update state folder: {error}"))?;
    let marker = update_dir.join("scheduled.txt");
    fs::write(&marker, tag).map_err(|error| format!("Could not record the scheduled Lantern update: {error}"))?;

    let mut cmd = command(&helper);
    cmd.args(helper_args(std::process::id(), msi, exe));
    if let Err(error) = spawn_detached(cmd) {
        let _ = fs::remove_file(marker);
        return Err(format!("Could not start the Lantern update helper: {error}"));
    }
    Ok(())
}

/// The package format used by this installation.
pub fn kind(install: &Install) -> PackageKind {
    match update_kind(install) {
        craft_update::PackageKind::Msi => PackageKind::Msi,
        craft_update::PackageKind::PortableZip => PackageKind::PortableZip,
        craft_update::PackageKind::Dmg => PackageKind::Dmg,
        craft_update::PackageKind::AppImage => PackageKind::AppImage,
        craft_update::PackageKind::Deb => PackageKind::Deb,
        craft_update::PackageKind::Rpm => PackageKind::Rpm,
        craft_update::PackageKind::ArchPkg => PackageKind::ArchPkg,
        craft_update::PackageKind::Flatpak => PackageKind::Flatpak,
        craft_update::PackageKind::TarGz => PackageKind::TarGz,
    }
}

/// [`kind`] as `craft_update` names it.
fn update_kind(install: &Install) -> craft_update::PackageKind {
    match install {
        Install::MacApp(_) => craft_update::PackageKind::Dmg,
        Install::Msi(_) => craft_update::PackageKind::Msi,
        Install::Portable(_) => craft_update::PackageKind::PortableZip,
        Install::AppImage(_) => craft_update::PackageKind::AppImage,
        Install::Package(kind, _) => *kind,
        Install::Flatpak => craft_update::PackageKind::Flatpak,
        Install::Standalone(_) if cfg!(windows) => craft_update::PackageKind::PortableZip,
        Install::Standalone(_) => craft_update::PackageKind::TarGz,
    }
}

/// Whether the release includes a package for this installation.
pub fn installs_from(install: &Install, release: &Release, platform: Platform) -> bool {
    if matches!(install, Install::Msi(_)) {
        return msi_name(release, platform).is_some_and(|name| release.assets.iter().any(|asset| asset.name == name));
    }
    let app = &craft_update::suite::LAUNCHER;
    craft_update::pick_asset(&to_update_release(release, ""), &[app.id], to_update_platform(platform), &[update_kind(install)]).is_some()
}

#[cfg(any(windows, test))]
fn helper_args(pid: u32, msi: &Path, exe: &Path) -> Vec<OsString> {
    vec![APPLY_FLAG.into(), pid.to_string().into(), msi.into(), exe.into()]
}

#[cfg(any(windows, test))]
fn parse_helper_args(args: &[OsString]) -> Option<(u32, PathBuf, PathBuf)> {
    let [flag, pid, msi, exe] = args else { return None };
    let pid = pid.to_str()?.parse().ok()?;
    if flag != APPLY_FLAG || pid == 0 || msi.is_empty() || exe.is_empty() {
        return None;
    }
    Some((pid, PathBuf::from(msi), PathBuf::from(exe)))
}

/// Finishes an update when invoked as the update helper.
pub fn finish(args: &[OsString]) -> Option<Result<(), String>> {
    if args.first().is_none_or(|arg| arg != APPLY_FLAG) {
        return None;
    }

    #[cfg(not(windows))]
    {
        Some(Err("The Lantern MSI update helper requires Windows.".into()))
    }

    #[cfg(windows)]
    {
        use craft_update::process::{command, spawn_detached};

        let Some((pid, msi, exe)) = parse_helper_args(args) else {
            return Some(Err("The Lantern update helper received invalid arguments.".into()));
        };
        let result = apply_msi(pid, &msi);
        if let Err(error) = &result {
            record_failure(error);
        }
        let restart = spawn_detached(command(restart_target(&exe))).map_err(|error| format!("Could not restart Lantern: {error}"));
        if result.is_ok()
            && let Err(error) = &restart
        {
            record_failure(error);
        }
        Some(result.and(restart))
    }
}

#[cfg(windows)]
fn apply_msi(pid: u32, msi: &Path) -> Result<(), String> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::process::Command;

    if !craft_update::process::wait_for_exit(pid, Duration::from_secs(60)) {
        return Err("Lantern did not exit within 60 seconds. The update was not installed.".into());
    }
    let key = update_key().ok_or_else(manual_update_error)?;
    let helper = std::env::current_exe().map_err(|error| format!("Could not locate the Lantern update helper: {error}"))?;
    let staging = helper.parent().ok_or("The Lantern update helper has no parent directory.")?;
    let sums = fs::read(staging.join(SUMS_FILE)).map_err(|error| format!("Could not read the staged update checksum list: {error}"))?;
    let sig = fs::read(staging.join(SIGNATURE_FILE)).map_err(|error| format!("Could not read the staged update signature: {error}"))?;
    let name = msi.file_name().and_then(|name| name.to_str()).ok_or("The Lantern MSI filename is invalid.")?;
    let sha = verified_sha256(&sums, &sig, &key, name)?;

    // Hold the verified MSI open with read sharing only while Windows Installer uses it.
    const FILE_SHARE_READ: u32 = 1;
    let _msi = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(msi)
        .map_err(|error| format!("Could not open the Lantern MSI: {error}"))?;
    if crate::http::sha256_file(msi)? != sha {
        return Err("The Lantern MSI does not match the signed update checksum.".into());
    }

    let system = winsafe::GetSystemDirectory().map_err(|error| format!("Could not locate Windows Installer: {error}"))?;
    let status = Command::new(PathBuf::from(system).join("msiexec.exe"))
        .arg("/i")
        .arg(msi)
        .args(["/qn", "/norestart"])
        .status()
        .map_err(|error| format!("Could not run Windows Installer for the Lantern update: {error}"))?;
    match status.code() {
        Some(0 | 3010 | 1641) => Ok(()),
        _ => Err(format!("Windows Installer could not apply the Lantern update ({status}).")),
    }
}

#[cfg(windows)]
fn record_failure(error: &str) {
    let write_failure = || {
        let dir = Paths::new()?.data.join("launcher-update");
        fs::create_dir_all(&dir).and_then(|()| fs::write(dir.join("failed.txt"), error)).map_err(|err| err.to_string())
    };
    if let Err(err) = write_failure() {
        log::warn!("Could not record the Lantern update failure: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    const MSI: &str = "craft-hub-1.0.42-windows-x64.msi";
    const LANTERN_MSI: &str = "lantern-1.0.42-windows-x64.msi";
    const HASH: &str = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

    #[test]
    fn signed_checksum_requires_an_exact_msi_name() {
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let other = SigningKey::from_bytes(&[8u8; 32]);
        let sums = format!("{HASH}  {MSI}.bak\n{HASH}  *{MSI}\r\n");
        let sig = key.sign(sums.as_bytes()).to_bytes();
        let public = key.verifying_key();
        assert_eq!(verified_sha256(sums.as_bytes(), &sig, &public, MSI), Ok(HASH.to_owned()));
        assert!(verified_sha256(sums.as_bytes(), &sig, &other.verifying_key(), MSI).is_err());
        assert!(verified_sha256(sums.as_bytes(), &sig[..63], &public, MSI).is_err());
        assert!(verified_sha256(sums.as_bytes(), &sig, &public, "unlisted.msi").is_err());
        let mut changed = sums.into_bytes();
        changed[0] = b'b';
        assert!(verified_sha256(&changed, &sig, &public, MSI).is_err());
    }

    #[test]
    fn signed_checksum_rejects_invalid_hex() {
        let key = SigningKey::from_bytes(&[7u8; 32]);
        for hash in ["abcd".to_owned(), "g".repeat(64), HASH.to_ascii_uppercase()] {
            let sums = format!("{hash} *{MSI}\n");
            let sig = key.sign(sums.as_bytes()).to_bytes();
            assert!(verified_sha256(sums.as_bytes(), &sig, &key.verifying_key(), MSI).is_err());
        }
    }

    #[test]
    fn helper_arguments_round_trip_and_reject_malformed_input() {
        let msi = Path::new("update folder").join(MSI);
        let exe = Path::new("Craft Hub").join("craft-hub.exe");
        let args = helper_args(42, &msi, &exe);
        assert_eq!(parse_helper_args(&args), Some((42, msi, exe)));
        assert!(parse_helper_args(&args[..3]).is_none());
        for (index, invalid) in [(0, "--other-flag"), (1, "invalid"), (1, "0"), (2, ""), (3, "")] {
            let mut malformed = args.clone();
            malformed[index] = invalid.into();
            assert!(parse_helper_args(&malformed).is_none());
        }
        assert!(finish(&["--other-flag".into()]).is_none());
    }

    fn windows(arch: Arch) -> Platform {
        Platform { os: Os::Windows, arch }
    }

    #[test]
    fn a_release_with_the_lantern_msi_updates_from_it() {
        use artcraft_launcher_core::{catalog::LAUNCHER_REPO, release::release_from_sums};

        let both = release_from_sums(LAUNCHER_REPO, "v1.0.42", &[(HASH.to_owned(), MSI.to_owned()), (HASH.to_owned(), LANTERN_MSI.to_owned())]);
        assert_eq!(msi_name(&both, windows(Arch::X64)).as_deref(), Some(LANTERN_MSI), "the new name wins when both are there");
        assert!(installs_from(&Install::Msi(PathBuf::new()), &both, windows(Arch::X64)));
        let only_lantern = release_from_sums(LAUNCHER_REPO, "v1.0.42", &[(HASH.to_owned(), LANTERN_MSI.to_owned())]);
        assert!(installs_from(&Install::Msi(PathBuf::new()), &only_lantern, windows(Arch::X64)));
    }

    #[test]
    fn msi_names_use_the_version_and_supported_windows_architecture() {
        let release = Release { tag: "v1.0.42".into(), ..Release::default() };
        assert_eq!(msi_name(&release, windows(Arch::X64)).as_deref(), Some(MSI));
        assert_eq!(msi_name(&release, windows(Arch::Arm64)).as_deref(), Some("craft-hub-1.0.42-windows-arm64.msi"));
        assert!(msi_name(&release, windows(Arch::X86)).is_none());
        assert!(msi_name(&release, Platform { os: Os::Linux, arch: Arch::X64 }).is_none());
    }

    #[test]
    fn msi_updates_require_the_craft_hub_msi_for_this_architecture() {
        use artcraft_launcher_core::{catalog::LAUNCHER_REPO, release::release_from_sums};

        let release = |name: &str| release_from_sums(LAUNCHER_REPO, "v1.0.42", &[(HASH.to_owned(), name.to_owned())]);
        let install = Install::Msi(PathBuf::new());
        assert!(installs_from(&install, &release(MSI), windows(Arch::X64)));
        assert!(!installs_from(&install, &release(MSI), windows(Arch::Arm64)));
        assert!(!installs_from(&install, &release("craft-hub-1.0.42-windows-x64-portable.zip"), windows(Arch::X64)));
        assert!(!installs_from(&install, &release("artcraft-launcher-1.0.42-windows-x64.msi"), windows(Arch::X64)));
    }

    #[test]
    fn msi_install_requires_the_registered_directory() -> std::io::Result<()> {
        let installed = tempfile::tempdir()?;
        let other = tempfile::tempdir()?;
        let exe = installed.path().join("craft-hub.exe");
        let mut trailing_separator = installed.path().as_os_str().to_os_string();
        trailing_separator.push(std::path::MAIN_SEPARATOR_STR);
        assert_eq!(msi_install_at(&exe, Some(installed.path())), Some(Install::Msi(exe.clone())));
        assert_eq!(msi_install_at(&exe, Some(Path::new(&trailing_separator))), Some(Install::Msi(exe.clone())));
        assert_eq!(msi_install_at(&exe, Some(other.path())), None);
        assert_eq!(msi_install_at(&exe, None), None);
        Ok(())
    }

    #[test]
    fn the_placeholder_key_keeps_self_update_disabled() {
        const PLACEHOLDER: &str = "# Lantern update key: not generated yet";
        assert!(VerifyingKey::from_public_key_pem(PLACEHOLDER).is_err());
        if UPDATE_PUBLIC_KEY_PEM.trim() == PLACEHOLDER {
            assert!(update_key().is_none());
            assert!(!is_self_updating());
        } else {
            assert!(update_key().is_some(), "The bundled update key must be a valid Ed25519 PEM.");
        }
    }

    #[test]
    fn a_development_build_does_not_update_itself() {
        assert_eq!(current(), None);
    }

    #[test]
    fn an_update_downloads_the_format_the_copy_was_installed_from() {
        use std::path::PathBuf;
        assert_eq!(kind(&Install::Msi(PathBuf::new())), PackageKind::Msi);
        assert_eq!(kind(&Install::Portable(PathBuf::new())), PackageKind::PortableZip);
        assert_eq!(kind(&Install::MacApp(PathBuf::new())), PackageKind::Dmg);
        assert_eq!(kind(&Install::AppImage(PathBuf::new())), PackageKind::AppImage);
        assert_eq!(kind(&Install::Package(craft_update::PackageKind::Rpm, PathBuf::new())), PackageKind::Rpm);
        assert_eq!(kind(&Install::Flatpak), PackageKind::Flatpak);
        let standalone = if cfg!(windows) { PackageKind::PortableZip } else { PackageKind::TarGz };
        assert_eq!(kind(&Install::Standalone(PathBuf::new())), standalone);
    }
}
