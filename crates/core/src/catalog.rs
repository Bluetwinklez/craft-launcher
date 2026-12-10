//! What an app is. The list of apps comes from the signed [`crate::hosted_catalog`].
//!
//! Text here is English, the source the UI translates from: each `tagline` has a catalog row
//! keyed by the app id (`tr_ctx(app.id, app.tagline)` in `ui-egui`).

/// Who makes an app. Official apps live under [`GITHUB_OWNER`]; a community app comes from the
/// catalog and is labelled as such wherever it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppKind {
    Official,
    Community,
}

/// One app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanternApp {
    /// Machine name: repo, binary, package and asset stem (`photoshelf`).
    pub id: &'static str,
    /// Display name (`PhotoShelf`).
    pub name: &'static str,
    /// What it's for, in a few words (English; the UI translates it by app id).
    pub tagline: &'static str,
    /// Brand colour (sRGB), for surfaces: getartshelf.com's `--app`.
    pub color: [u8; 3],
    /// The brand colour for text on a light background (the site's light `--app-ink`).
    pub ink_light: [u8; 3],
    /// The brand colour for text on a dark background (the site's dark `--app-ink`).
    pub ink_dark: [u8; 3],
    /// GitHub `owner/repo`.
    pub repo: &'static str,
    /// The repo's `owner/repo` before its owner was renamed, asked whenever `repo` has no release, so
    /// the launcher works on either side of the rename (MailShelf: `UCS-Care-Group` became `UCSLabs`).
    // lean: one former name; drop it once the old name stops redirecting (storytold/shelf-launcher#1593).
    pub former_repo: Option<&'static str>,
    /// Older names its release assets may carry (`PdfShelf` shipped as `PrintShelf` until 0.2.1).
    pub former_ids: &'static [&'static str],
    /// Older display names its installers registered (`PdfShelf`'s MSI said `PrintShelf` until 0.2.1).
    pub former_names: &'static [&'static str],
    /// The `.app` bundle stem on macOS when it differs from `name` (`ArtShelf` for `ArtShelf Studio`).
    pub mac_bundle_name: Option<&'static str>,
    pub kind: AppKind,
    /// Who publishes it, as the card's byline shows it (`ArtShelf`, `Tangency Labs`).
    pub publisher: &'static str,
    /// The publisher its Windows installer names, when it isn't upstream's (`Learning Machines LLC`).
    pub msi_publisher: Option<&'static str>,
    /// The bundle id when it isn't `ai.storyteller.<id>` (a community app brings its own).
    pub bundle: Option<&'static str>,
    /// Older bundle ids its Flatpak shipped under (`SolidShelf` was `ai.storyteller.solidshelf`).
    pub former_bundles: &'static [&'static str],
    /// Its website, when it isn't a page on getartshelf.com (a community app has its own).
    pub site: Option<&'static str>,
    /// The Apple Developer team whose Developer ID signature its macOS build must carry. `None`
    /// while those builds carry no signature the launcher can check: it then opens a copy that's
    /// there and links to the releases, but installs nothing.
    pub mac_team: Option<&'static str>,
}

impl LanternApp {
    /// `ai.storyteller.<id>`: macOS bundle id, Flatpak id and Linux desktop-file id.
    pub fn bundle_id(&self) -> String {
        self.bundle.map_or_else(|| format!("ai.storyteller.{}", self.id), str::to_string)
    }

    pub fn releases_url(&self) -> String {
        format!("https://github.com/{}/releases", self.repo)
    }

    pub fn repo_url(&self) -> String {
        format!("https://github.com/{}", self.repo)
    }

    /// The app's website: its page on getartshelf.com, or a community app's own site.
    pub fn website(&self) -> String {
        self.site.map_or_else(|| self.repo_url(), str::to_string)
    }

    /// Whether the launcher installs this app from a `kind` package.
    pub fn installs(&self, kind: crate::PackageKind) -> bool {
        if crate::hosted_catalog::is_retired(self.id) {
            return false;
        }
        if crate::hosted_catalog::community_install(self.id).is_some() {
            return kind == crate::PackageKind::Msi;
        }
        kind != crate::PackageKind::Dmg || self.mac_team.is_some()
    }

    /// Whether this app runs on the given operating system.
    pub fn runs_on(&self, _os: crate::Os) -> bool {
        true
    }

    /// Bundle ids this app may be installed under, current first.
    pub fn bundle_ids(&self) -> impl Iterator<Item = String> + '_ {
        std::iter::once(self.bundle_id()).chain(self.former_bundles.iter().map(ToString::to_string))
    }

    /// Asset stems this app's releases may use, current first.
    pub fn stems(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.id).chain(self.former_ids.iter().copied())
    }

    /// Display names this app's installers may have registered, current first.
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.name).chain(self.former_names.iter().copied())
    }

    /// The primary `.app` bundle stem on macOS (`ArtShelf` or `PhotoShelf`).
    pub fn mac_bundle_name(&self) -> &'static str {
        self.mac_bundle_name.unwrap_or(self.name)
    }

    /// Bundle stems a macOS `.app` may carry (`ArtShelf` and `ArtShelf Studio`), release name first.
    pub fn mac_bundle_names(&self) -> impl Iterator<Item = &'static str> + '_ {
        let primary = self.mac_bundle_name();
        std::iter::once(primary)
            .chain(std::iter::once(self.name).filter(move |&n| n != primary))
            .chain(self.former_names.iter().copied().filter(move |&n| n != primary && n != self.name))
    }

    pub fn by_id(id: &str) -> Option<&'static LanternApp> {
        crate::hosted_catalog::apps().iter().find(|a| a.id == id)
    }
}

const fn app(
    id: &'static str,
    name: &'static str,
    tagline: &'static str,
    [color, ink_light, ink_dark]: [[u8; 3]; 3],
    repo: &'static str,
) -> LanternApp {
    LanternApp {
        id,
        name,
        tagline,
        color,
        ink_light,
        ink_dark,
        repo,
        former_repo: None,
        former_ids: &[],
        former_names: &[],
        mac_bundle_name: None,
        kind: AppKind::Official,
        publisher: "Bluetwinklez",
        msi_publisher: None,
        bundle: None,
        former_bundles: &[],
        site: None,
        mac_team: Some(SUITE_TEAM_ID),
    }
}

/// The Apple Developer team the inherited macOS signature check expects.
pub const SUITE_TEAM_ID: &str = "DJ6XS33FX8";

/// The GitHub account the release feed may move an official app within.
pub const GITHUB_OWNER: &str = "storytold";

/// Lantern itself, described like an app so the release check and the version list use the same
/// machinery. Its release assets are named `lantern-<ver>-…`.
pub const LAUNCHER: LanternApp = LanternApp {
    msi_publisher: Some("Bluetwinklez"),
    ..app(
        "lantern",
        "Lantern",
        "Installs and updates your apps",
        [[0x0f, 0x76, 0x6e], [0x0f, 0x76, 0x6e], [0xf2, 0xf1, 0xee]],
        "Bluetwinklez/lantern",
    )
};

/// The name the launcher's MSI keeps its registry key and install folder under.
pub const LAUNCHER_REGISTRY_NAME: &str = "Lantern";

/// The launcher's own repo, checked so it can say when a newer Lantern is out.
pub const LAUNCHER_REPO: &str = "Bluetwinklez/lantern";
/// The launcher's own asset stem.
pub const LAUNCHER_ID: &str = "lantern";

include!(concat!(env!("OUT_DIR"), "/app_icons.rs"));

/// An app's icon (PNG) from the signed hosted catalog, or the copy bundled at build time.
pub fn app_icon_png(id: &str) -> Option<&'static [u8]> {
    if let Some(icon) = crate::hosted_catalog::icon(id) {
        return Some(icon);
    }
    bundled_app_icon_png(id).or_else(|| fixture_icon(id))
}

#[cfg(not(any(test, feature = "test-support")))]
fn fixture_icon(_: &str) -> Option<&'static [u8]> {
    None
}

/// The fixture apps have no artwork of their own; they borrow one of the bundled icons.
#[cfg(any(test, feature = "test-support"))]
fn fixture_icon(id: &str) -> Option<&'static [u8]> {
    crate::test_catalog::app(id).and_then(|_| bundled_app_icon_png("noesis"))
}
