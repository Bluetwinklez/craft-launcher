//! Product pages: what each app is. The text comes from the verified catalog; what changes with every
//! release (version, date, size, notes) comes from the GitHub release instead. An app without an
//! entry simply has no details page.

/// One feature: a short name and a sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feature {
    pub title: &'static str,
    pub text: &'static str,
}

/// The editorial half of an app's page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppDetails {
    /// Matches [`crate::LanternApp::id`].
    pub id: &'static str,
    /// One line under the name.
    pub headline: &'static str,
    /// One or two paragraphs, separated by a blank line.
    pub about: &'static str,
    pub features: &'static [Feature],
    /// Where it runs, for display (`"Windows"`).
    pub platforms: &'static str,
}

impl AppDetails {
    pub fn by_id(id: &str) -> Option<&'static AppDetails> {
        crate::hosted_catalog::details(id).or_else(|| unloaded(id))
    }

    pub fn paragraphs(&self) -> impl Iterator<Item = &'static str> {
        self.about.split("\n\n").map(str::trim).filter(|p| !p.is_empty())
    }
}

#[cfg(not(any(test, feature = "test-support")))]
fn unloaded(_: &str) -> Option<&'static AppDetails> {
    None
}

/// Tests that activate no catalog run against the fixture pages.
#[cfg(any(test, feature = "test-support"))]
fn unloaded(id: &str) -> Option<&'static AppDetails> {
    crate::test_catalog::details(id)
}
