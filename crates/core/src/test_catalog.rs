//! Fixture apps for tests: they exercise layouts with mixed publishers and missing releases.
//! These rows never enter the signed catalog.
use crate::catalog::{AppKind, LanternApp};
use crate::details::{AppDetails, Feature};

const fn feature(title: &'static str, text: &'static str) -> Feature {
    Feature { title, text }
}
include!("../tests/fixtures/legacy-ui/catalog.rs");
include!("../tests/fixtures/legacy-ui/details.rs");

pub fn app(id: &str) -> Option<&'static LanternApp> {
    SUITE.iter().find(|a| a.id == id)
}
pub fn details(id: &str) -> Option<&'static AppDetails> {
    DETAILS.iter().find(|d| d.id == id)
}
