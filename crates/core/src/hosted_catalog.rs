//! Signed hosted catalog. The bundled seed remains available without any network.
//!
//! One bounded, immutable snapshot is activated per process. Its strings are interned only
//! inside `OnceLock::get_or_init`, preserving the existing static app handles used by jobs.
//! No repeated refresh can leak another snapshot or change a running install's identity.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey, pkcs8::DecodePublicKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::catalog::{AppKind, LAUNCHER_ID, LanternApp};
use crate::details::{AppDetails, Feature};

pub const CHANNEL: &str = env!("LANTERN_CATALOG_CHANNEL");
pub const CATALOG_URL: &str = env!("LANTERN_CATALOG_URL");
pub const SIGNATURE_URL: &str = env!("LANTERN_SIGNATURE_URL");
pub const ICON_BASE: &str = "https://raw.githubusercontent.com/Bluetwinklez/lantern-catalog/main/catalog/icons";
pub const PUBLIC_KEY_PEM: &str = include_str!(concat!(env!("OUT_DIR"), "/catalog-public-key.pem"));
/// Signed catalog bytes fetched and verified at build time from [`CATALOG_URL`].
pub const BUILD_CATALOG_TOML: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/catalog.toml"));
/// Detached Ed25519 signature fetched and verified at build time from [`SIGNATURE_URL`].
pub const BUILD_CATALOG_SIG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/catalog.toml.sig"));
pub const MAX_CATALOG_BYTES: usize = 1 << 20;
pub const MAX_SIGNATURE_BYTES: usize = 128;
pub const MAX_ICON_BYTES: usize = 256 << 10;
const MAX_APPS: usize = 64;

// Lantern's own installer and installers a catalog app must never take over.
const RESERVED_UPGRADES: &[&str] = &[
    "799B7328-2EAB-4C1A-8D51-674CF7FB0753",
    "EA00C367-7270-4C50-9D8B-A7A5C88AD27F",
    "075497F9-E861-45D0-9C7F-A74F8C34E6BA",
    "5511327B-F305-41BE-92D0-EB84944E7C4D",
    "6F9C69E7-7825-40D2-BF26-C274DA676425",
    "49E87D30-BB68-4896-AA1D-F45C833CFC3C",
    "31E6FB14-9DBC-41DD-B24B-26B71FB31B62",
    "D9660F32-2D0A-4ABE-B73D-17BE25F1542C",
    "601C6437-08AE-4645-ADCC-27F036C2EA2F",
    "7F8B9827-D065-41B7-A514-2A454B21F484",
    "00000000-0000-0000-0000-000000000000",
];

static ACTIVE: OnceLock<Snapshot> = OnceLock::new();

struct Snapshot {
    apps: Vec<LanternApp>,
    details: Vec<AppDetails>,
    metadata: HashMap<String, Metadata>,
    icons: HashMap<String, Vec<u8>>,
    retired: HashSet<String>,
}

/// Only desktop metadata consumed by existing integration. Package identities stay pinned.
pub struct Metadata {
    pub desktop_categories: String,
    pub startup_wm_class: String,
    pub icon_sha256: String,
    pub installation: Option<CommunityInstall>,
}

/// A signed Windows package identity and its release-asset names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommunityInstall {
    /// The certificate subject the MSI's Authenticode signature must carry; `None` for the catalog
    /// owner's own unsigned apps, which are held to their repository, checksum and MSI identity.
    pub authenticode_subject: Option<String>,
    pub upgrade_code: String,
    pub msi_asset: String,
    pub checksums: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    catalog_sequence: u64,
    launcher: Launcher,
    #[serde(default)]
    apps: Vec<Record>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Launcher {
    id: String,
    name: String,
    repo: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    name: String,
    tagline: String,
    color: [u8; 3],
    ink_light: [u8; 3],
    ink_dark: [u8; 3],
    repo: String,
    kind: String,
    publisher: String,
    msi_publisher: Option<String>,
    icon_url: String,
    icon_sha256: String,
    #[serde(default)]
    desktop_categories: Vec<String>,
    #[serde(default)]
    startup_wm_class: String,
    authenticode_subject: Option<String>,
    upgrade_code: Option<String>,
    msi_asset: Option<String>,
    checksums: Option<String>,
    details: Option<Page>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    headline: String,
    about: String,
    platforms: String,
    #[serde(default)]
    features: Vec<PageFeature>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageFeature {
    title: String,
    text: String,
}

/// A verified, policy-checked catalog, not yet made visible to running jobs.
pub struct VerifiedCatalog {
    records: Vec<Record>,
    sequence: u64,
    digest: String,
    retired: HashSet<String>,
    // Retained for the browser caller; malformed snapshots are now rejected as a whole.
    pub rejected_entries: usize,
}

impl VerifiedCatalog {
    /// Signature verification always precedes parsing; even cached bytes are reverified.
    pub fn verify(bytes: &[u8], signature: &[u8]) -> Result<Self, String> {
        Self::verify_with_key(bytes, signature, &pinned_key()?)
    }

    fn verify_with_key(bytes: &[u8], signature: &[u8], key: &VerifyingKey) -> Result<Self, String> {
        check_signature(bytes, signature, MAX_CATALOG_BYTES, key)?;
        Self::parse(bytes)
    }

    fn parse(bytes: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "catalog is not UTF-8")?;
        let mut table: toml::Table = toml::from_str(text).map_err(|e| format!("invalid catalog TOML: {e}"))?;
        // Catalogs cached by earlier releases also list the bundled apps they shipped with; those rows
        // are dropped, so that the community apps they accepted stay manageable.
        if let Some(toml::Value::Array(rows)) = table.get_mut("apps") {
            rows.retain(|row| row.get("kind").and_then(toml::Value::as_str) != Some("official"));
        }
        let document: Document = table.try_into().map_err(|e| format!("invalid catalog TOML: {e}"))?;
        if document.apps.len() > MAX_APPS
            || document.catalog_sequence == 0
            || document.catalog_sequence > i64::MAX as u64
            || document.launcher.id != "lantern"
            || document.launcher.name != "Lantern"
            || document.launcher.repo != "Bluetwinklez/lantern"
        {
            return Err("invalid catalog count, sequence, or launcher identity".into());
        }
        let mut seen = HashSet::new();
        let mut repos = HashSet::new();
        let mut icons = HashSet::new();
        let mut upgrades = HashSet::new();
        for r in &document.apps {
            if !valid_record(r)
                || !seen.insert(r.id.as_str())
                || !repos.insert(r.repo.to_ascii_lowercase())
                || !icons.insert(r.icon_sha256.as_str())
                || r.upgrade_code.as_deref().is_some_and(|code| !upgrades.insert(code))
            {
                return Err(format!("invalid or duplicate catalog identity: {}", r.id));
            }
        }
        Ok(Self {
            records: document.apps,
            sequence: document.catalog_sequence,
            digest: format!("{:x}", Sha256::digest(bytes)),
            retired: HashSet::new(),
            rejected_entries: 0,
        })
    }

    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// Compare only authenticated snapshots. Retired entries keep their complete install identity.
    pub fn admit_after(&self, previous: &Self) -> Result<(), String> {
        if self.sequence < previous.sequence || (self.sequence == previous.sequence && self.digest != previous.digest) {
            return Err("catalog rollback or different bytes at the accepted sequence".into());
        }
        for r in &self.records {
            if let Some(pair) = previous.records.iter().find(|other| {
                other.id == r.id || other.repo.eq_ignore_ascii_case(&r.repo) || (r.upgrade_code.is_some() && r.upgrade_code == other.upgrade_code)
            }) && (r.id != pair.id
                || r.repo != pair.repo
                || r.publisher != pair.publisher
                || r.msi_publisher != pair.msi_publisher
                || r.name != pair.name
                || r.installation() != pair.installation())
            {
                return Err(format!("catalog changed an accepted install identity: {}", r.id));
            }
        }
        Ok(())
    }

    pub fn has_removed_entries(&self, previous: &Self) -> bool {
        previous.records.iter().any(|record| !self.records.iter().any(|r| r.id == record.id))
    }

    pub fn retain_retired(&mut self, previous: &Self, installed: impl Fn(&CommunityInstall) -> bool) {
        for record in &previous.records {
            if !self.records.iter().any(|r| r.id == record.id) && record.installation().as_ref().is_some_and(&installed) {
                self.retired.insert(record.id.clone());
                self.records.push(record.clone());
            }
        }
    }

    /// URLs/hashes are already validated. Fetchers may use a cached or bundled matching icon.
    pub fn icons(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.records.iter().map(|r| (r.id.as_str(), r.icon_url.as_str(), r.icon_sha256.as_str()))
    }

    /// Publishes once per process; installed apps removed from the catalog stay manageable.
    pub fn activate(self, icons: HashMap<String, Vec<u8>>) {
        ACTIVE.get_or_init(|| self.into_snapshot(icons));
    }

    fn into_snapshot(self, icons: HashMap<String, Vec<u8>>) -> Snapshot {
        let mut apps = Vec::new();
        let mut details = Vec::new();
        let mut metadata = HashMap::new();
        let mut kept_icons = HashMap::new();
        for record in self.records {
            if let Some(icon) = icons.get(&record.id).filter(|b| valid_icon(b, &record.icon_sha256)) {
                kept_icons.insert(record.id.clone(), icon.clone());
            }
            metadata.insert(
                record.id.clone(),
                Metadata {
                    desktop_categories: record.desktop_categories.join(";") + ";",
                    startup_wm_class: record.startup_wm_class.clone(),
                    icon_sha256: record.icon_sha256.clone(),
                    installation: record.installation(),
                },
            );
            if let Some(page) = record.details {
                details.push(AppDetails {
                    id: intern(record.id.clone()),
                    headline: intern(page.headline),
                    about: intern(page.about),
                    platforms: intern(page.platforms),
                    features: Box::leak(
                        page.features
                            .into_iter()
                            .map(|f| Feature { title: intern(f.title), text: intern(f.text) })
                            .collect::<Vec<_>>()
                            .into_boxed_slice(),
                    ),
                });
            }
            apps.push(LanternApp {
                repo: intern(record.repo),
                former_repo: None,
                id: intern(record.id),
                name: intern(record.name),
                tagline: intern(record.tagline),
                color: record.color,
                ink_light: record.ink_light,
                ink_dark: record.ink_dark,
                former_ids: &[],
                former_names: &[],
                former_bundles: &[],
                mac_bundle_name: None,
                kind: AppKind::Community,
                publisher: intern(record.publisher),
                msi_publisher: record.msi_publisher.map(intern),
                bundle: None,
                site: None,
                mac_team: None,
            });
        }
        Snapshot { apps, details, metadata, icons: kept_icons, retired: self.retired }
    }
}

/// The apps of the accepted catalog; empty until one has been activated.
pub fn apps() -> &'static [LanternApp] {
    ACTIVE.get().map_or_else(unloaded, |snapshot| snapshot.apps.as_slice())
}

#[cfg(not(any(test, feature = "test-support")))]
fn unloaded() -> &'static [LanternApp] {
    &[]
}

/// Tests that activate no catalog run against the fixture apps.
#[cfg(any(test, feature = "test-support"))]
fn unloaded() -> &'static [LanternApp] {
    &crate::test_catalog::SUITE
}

pub fn is_retired(id: &str) -> bool {
    ACTIVE.get().is_some_and(|snapshot| snapshot.retired.contains(id))
}

pub fn community_install(id: &str) -> Option<&'static CommunityInstall> {
    metadata(id)?.installation.as_ref()
}

pub fn details(id: &str) -> Option<&'static AppDetails> {
    ACTIVE.get()?.details.iter().find(|p| p.id == id)
}
pub fn metadata(id: &str) -> Option<&'static Metadata> {
    ACTIVE.get()?.metadata.get(id)
}
pub fn icon(id: &str) -> Option<&'static [u8]> {
    ACTIVE.get()?.icons.get(id).map(Vec::as_slice)
}
/// Bound decoded allocation before handing an authenticated PNG to an image loader.
pub fn valid_icon(bytes: &[u8], digest: &str) -> bool {
    if bytes.len() > MAX_ICON_BYTES || bytes.get(..8) != Some(b"\x89PNG\r\n\x1a\n") || bytes.get(12..16) != Some(b"IHDR") {
        return false;
    }
    let Some(size) = bytes.get(16..24) else { return false };
    let Ok(size) = <&[u8; 8]>::try_from(size) else { return false };
    let [a, b, c, d, e, f, g, h] = *size;
    let (w, h) = (u32::from_be_bytes([a, b, c, d]), u32::from_be_bytes([e, f, g, h]));
    w > 0 && h > 0 && w <= 512 && h <= 512 && format!("{:x}", Sha256::digest(bytes)) == digest
}

/// The website's public key, compiled in. The notices file is signed with it too.
pub(crate) fn pinned_key() -> Result<VerifyingKey, String> {
    VerifyingKey::from_public_key_pem(PUBLIC_KEY_PEM).map_err(|_| "invalid compiled catalog key".into())
}

/// Checks a base64 Ed25519 `signature` over the exact `bytes`, before anything parses them.
pub(crate) fn check_signature(bytes: &[u8], signature: &[u8], max_bytes: usize, key: &VerifyingKey) -> Result<(), String> {
    if bytes.len() > max_bytes || signature.len() > MAX_SIGNATURE_BYTES {
        return Err("signed file or signature exceeds its byte limit".into());
    }
    let encoded = std::str::from_utf8(signature).map_err(|_| "signature is not UTF-8")?.trim();
    let decoded = STANDARD.decode(encoded).map_err(|_| "invalid base64 signature")?;
    let signature = Signature::from_slice(&decoded).map_err(|_| "invalid Ed25519 signature length")?;
    key.verify_strict(bytes, &signature).map_err(|_| "signature does not match the pinned key".into())
}

impl Record {
    fn installation(&self) -> Option<CommunityInstall> {
        Some(CommunityInstall {
            authenticode_subject: self.authenticode_subject.clone(),
            upgrade_code: self.upgrade_code.clone()?,
            msi_asset: self.msi_asset.clone()?,
            checksums: self.checksums.clone()?,
        })
    }
}

fn safe_text(value: &str, limit: usize) -> bool {
    !value.is_empty() && value.len() <= limit && !value.chars().any(char::is_control)
}

fn upgrade_guid(value: &str) -> bool {
    value.len() == 36
        && value
            .bytes()
            .enumerate()
            .all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_digit() || (b'A'..=b'F').contains(&b) })
        && !RESERVED_UPGRADES.contains(&value)
}

fn valid_record(r: &Record) -> bool {
    if !identifier(&r.id)
        || r.id.as_bytes().first().is_none_or(|c| !c.is_ascii_lowercase())
        || r.id == LAUNCHER_ID
        || !r.id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || !safe_text(&r.name, 128)
        || r.name.ends_with([' ', '.'])
        || r.name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || !safe_text(&r.tagline, 512)
        || r.icon_sha256.len() != 64
        || !r.icon_sha256.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        || r.icon_url != format!("{ICON_BASE}/{}-{}.png", r.id, r.icon_sha256)
    {
        return false;
    }
    let repo = r.repo.strip_prefix("Bluetwinklez/").unwrap_or_default();
    let identity_valid = r.kind == "community"
        && repo.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && repo.len() <= 100
        && repo.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        && safe_text(&r.publisher, 128)
        && r.msi_publisher.as_deref().is_some_and(|s| safe_text(s, 128))
        && r.installation().is_some_and(|identity| {
            upgrade_guid(&identity.upgrade_code)
                && identity.authenticode_subject.as_deref().is_none_or(|subject| safe_text(subject, 512))
                && identity.msi_asset == format!("{}-{{version}}-windows-x64.msi", r.id)
                && identity.checksums == "SHA256SUMS.txt"
        });
    identity_valid
        && r.desktop_categories.len() <= 16
        && r.desktop_categories.iter().all(|c| identifier(c))
        && !r.startup_wm_class.chars().any(char::is_control)
        && r.details.as_ref().is_none_or(|p| p.features.len() <= 16)
}

fn identifier(value: &str) -> bool {
    !value.is_empty() && value.len() <= 80 && value.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
fn intern(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn signed(text: &str) -> Result<VerifiedCatalog, String> {
        let key = SigningKey::from_bytes(&[7; 32]);
        let signature = STANDARD.encode(key.sign(text.as_bytes()).to_bytes());
        VerifiedCatalog::verify_with_key(text.as_bytes(), signature.as_bytes(), &key.verifying_key())
    }

    fn catalog(sequence: u64, rows: &str) -> String {
        format!("catalog_sequence = {sequence}\n\n[launcher]\nid = \"lantern\"\nname = \"Lantern\"\nrepo = \"Bluetwinklez/lantern\"\n{rows}")
    }

    fn community(owner: &str) -> String {
        format!(
            r#"
[[apps]]
id = "example-app"
name = "Example App"
tagline = "Catalog fixture"
kind = "community"
color = [1, 2, 3]
ink_light = [1, 2, 3]
ink_dark = [4, 5, 6]
repo = "{owner}/example-app"
publisher = "Example Org"
msi_publisher = "Example Org"
authenticode_subject = "CN=Example Corp"
upgrade_code = "E8E7E334-D5EE-40F7-98D3-0438B81E53C7"
msi_asset = "example-app-{{version}}-windows-x64.msi"
checksums = "SHA256SUMS.txt"
icon_sha256 = "{hash}"
icon_url = "{ICON_BASE}/example-app-{hash}.png"
"#,
            hash = "1".repeat(64)
        )
    }

    const BUNDLED_ROW: &str = "\n[[apps]]\nid = \"old-bundled\"\nkind = \"official\"\nformer_ids = [\"older\"]\n";

    #[test]
    fn the_signed_seed_lists_only_community_apps() {
        let catalog = VerifiedCatalog::verify(BUILD_CATALOG_TOML, BUILD_CATALOG_SIG).unwrap();
        let count = catalog.records.len();
        let snapshot = catalog.into_snapshot(HashMap::new());
        assert_eq!(snapshot.apps.len(), count);
        assert!(snapshot.apps.iter().all(|a| a.kind == AppKind::Community && snapshot.metadata[a.id].installation.is_some()));
    }

    #[test]
    fn bundled_rows_of_an_earlier_cache_are_dropped() {
        let old = signed(&catalog(3, &format!("{BUNDLED_ROW}{}", community("Bluetwinklez")))).unwrap();
        assert_eq!(old.records.len(), 1);
        assert_eq!(old.records[0].id, "example-app");
        assert!(signed(&catalog(3, BUNDLED_ROW)).unwrap().records.is_empty());
    }

    #[test]
    fn tampered_and_wrong_key_uploads_fail_before_parsing() {
        let mut tampered = BUILD_CATALOG_TOML.to_vec();
        tampered.push(b' ');
        assert!(VerifiedCatalog::verify(&tampered, BUILD_CATALOG_SIG).is_err());
        let wrong = STANDARD.encode(SigningKey::from_bytes(&[7; 32]).sign(BUILD_CATALOG_TOML).to_bytes());
        assert!(VerifiedCatalog::verify(BUILD_CATALOG_TOML, wrong.as_bytes()).is_err());
        assert!(VerifiedCatalog::verify(BUILD_CATALOG_TOML, b"bad").is_err());
    }

    #[test]
    fn a_hyphenated_lantern_app_is_accepted() {
        let rows = community("Bluetwinklez").replace("example-app", "lantern-pdf").replace("Example App", "Lantern PDF");
        let snapshot = signed(&catalog(2, &rows)).unwrap().into_snapshot(HashMap::new());
        assert_eq!((snapshot.apps[0].id, snapshot.apps[0].name), ("lantern-pdf", "Lantern PDF"));
        let identity = snapshot.metadata["lantern-pdf"].installation.clone().unwrap();
        assert_eq!(identity.msi_asset, "lantern-pdf-{version}-windows-x64.msi");
    }

    #[test]
    fn an_own_app_may_name_no_certificate() {
        let unsigned = community("Bluetwinklez").replace("authenticode_subject = \"CN=Example Corp\"\n", "");
        let snapshot = signed(&catalog(2, &unsigned)).unwrap().into_snapshot(HashMap::new());
        let identity = snapshot.metadata["example-app"].installation.clone().unwrap();
        assert_eq!(identity.authenticode_subject, None);
        assert!(signed(&catalog(2, &community("Bluetwinklez").replace("CN=Example Corp", "CN=\u{7}"))).is_err());
    }

    #[test]
    fn rejects_all_rows_if_a_single_entry_violates_policy() {
        assert!(signed(&catalog(2, &community("unapproved"))).is_err());
        let reserved = community("Bluetwinklez").replace("E8E7E334-D5EE-40F7-98D3-0438B81E53C7", RESERVED_UPGRADES[1]);
        assert!(signed(&catalog(2, &reserved)).is_err());
        assert!(signed(&catalog(2, &format!("{}\n[[apps]]\nid = 42\n", community("Bluetwinklez")))).is_err());
    }

    #[test]
    fn rejects_changed_or_rolled_back_identity_and_keeps_removed_installs() {
        let baseline = signed(&catalog(1, "")).unwrap();
        let next = catalog(2, &community("Bluetwinklez"));
        let accepted = signed(&next).unwrap();
        accepted.admit_after(&baseline).unwrap();
        assert!(baseline.admit_after(&accepted).is_err());
        assert!(signed(&(next.clone() + "\n")).unwrap().admit_after(&accepted).is_err());
        let changed = next.replace("catalog_sequence = 2", "catalog_sequence = 3").replace("Bluetwinklez/example-app", "Bluetwinklez/replacement");
        assert!(signed(&changed).unwrap().admit_after(&accepted).is_err());
        let mut removed = signed(&catalog(3, "")).unwrap();
        assert!(removed.has_removed_entries(&accepted));
        removed.admit_after(&accepted).unwrap();
        removed.retain_retired(&accepted, |_| true);
        let snapshot = removed.into_snapshot(HashMap::new());
        assert!(snapshot.retired.contains("example-app"));
        assert!(snapshot.metadata["example-app"].installation.is_some());
    }
}
