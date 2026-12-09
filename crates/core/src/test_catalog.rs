//! Read-only UI and package-migration fixtures. The legacy UI suite exercises layouts with
//! mixed publishers, missing releases and screenshot galleries. These rows never enter the
//! installer's signed catalog. Source: the upstream launcher-catalog.toml at the fork point,
//! SHA-256 1272623a17318ddbe350304ec3ed64eeb8528d268dc936ebd1285e2f5c32b948.
use crate::catalog::{AppKind, LanternApp};
use crate::details::{AppDetails, Feature, Shot};

const fn feature(title: &'static str, text: &'static str) -> Feature {
    Feature { title, text }
}
const fn shot(key: &'static str, caption: &'static str) -> Shot {
    Shot { key, caption }
}

include!("../tests/fixtures/legacy-ui/catalog.rs");
include!("../tests/fixtures/legacy-ui/details.rs");

pub fn app(id: &str) -> Option<&'static LanternApp> {
    SUITE.iter().find(|a| a.id == id)
}
pub fn details(id: &str) -> Option<&'static AppDetails> {
    DETAILS.iter().find(|d| d.id == id)
}
