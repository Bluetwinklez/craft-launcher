//! Every app in the bundled catalog reads in Turkish when Turkish is chosen. In its own test
//! binary: activating the catalog is once per process.
#![cfg(not(target_arch = "wasm32"))]

use lantern_core::details::AppDetails;
use lantern_core::hosted_catalog::{BUILD_CATALOG_SIG, BUILD_CATALOG_TOML, VerifiedCatalog, apps};
use lantern_ui_egui::{Lang, tr_ctx};

#[test]
fn catalog_apps_are_described_in_turkish() {
    VerifiedCatalog::verify(BUILD_CATALOG_TOML, BUILD_CATALOG_SIG).unwrap().activate(Default::default());
    assert!(!apps().is_empty());
    for app in apps() {
        let page = AppDetails::by_id(app.id).unwrap();
        let features = page.features.iter().flat_map(|f| [f.title, f.text]);
        for text in [app.tagline, page.headline].into_iter().chain(page.paragraphs()).chain(features) {
            assert_ne!(tr_ctx(Lang::TR, app.id, text), text, "{}: no Turkish for {text:?}", app.id);
        }
    }
}
