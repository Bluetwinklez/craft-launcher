//! Craft Hub is a fork of ArtCraft Launcher: the ArtCraft marks may not appear anywhere a user
//! sees them (docs/brand/LICENSE-brand.txt), the MSI must never upgrade or replace the official
//! launcher, and Craft Hub must never update itself from the official launcher's repository.

const OFFICIAL_UPGRADE_CODE: &str = "1AC08DBF-D4CF-4BA4-A81E-CAA5C1004974";
const HUB_UPGRADE_CODE: &str = "799B7328-2EAB-4C1A-8D51-674CF7FB0753";

const WXS: &str = include_str!("../../../packaging/windows/artcraft-launcher.wxs");
const WXL: &str = include_str!("../../../packaging/windows/artcraft-launcher.en-us.wxl");
const POLICY: &str = include_str!("../../../packaging/windows/install-policy.json");
const SELF_UPDATE: &str = include_str!("../../../crates/native/src/self_update.rs");

/// The translation catalogs: every user-visible string of the UI, in every language.
const CATALOGS: &[(&str, &str)] = &[
    ("bs", include_str!("../../../crates/ui-egui/src/i18n/bs.tsv")),
    ("cs", include_str!("../../../crates/ui-egui/src/i18n/cs.tsv")),
    ("de", include_str!("../../../crates/ui-egui/src/i18n/de.tsv")),
    ("es", include_str!("../../../crates/ui-egui/src/i18n/es.tsv")),
    ("fr", include_str!("../../../crates/ui-egui/src/i18n/fr.tsv")),
    ("hu", include_str!("../../../crates/ui-egui/src/i18n/hu.tsv")),
    ("ja", include_str!("../../../crates/ui-egui/src/i18n/ja.tsv")),
    ("ka", include_str!("../../../crates/ui-egui/src/i18n/ka.tsv")),
    ("pl", include_str!("../../../crates/ui-egui/src/i18n/pl.tsv")),
    ("pt-BR", include_str!("../../../crates/ui-egui/src/i18n/pt-BR.tsv")),
    ("ru", include_str!("../../../crates/ui-egui/src/i18n/ru.tsv")),
    ("uk", include_str!("../../../crates/ui-egui/src/i18n/uk.tsv")),
    ("zh-CN", include_str!("../../../crates/ui-egui/src/i18n/zh-CN.tsv")),
    ("zh-TW", include_str!("../../../crates/ui-egui/src/i18n/zh-TW.tsv")),
];

/// `text` without XML comments, which may still credit the upstream project.
fn without_xml_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        rest = rest[start..].find("-->").map_or("", |end| &rest[start + end + 3..]);
    }
    out.push_str(rest);
    out
}

#[test]
fn no_artcraft_mark_or_website_in_anything_a_user_sees() {
    for (name, text) in [("artcraft-launcher.wxs", without_xml_comments(WXS)), ("artcraft-launcher.en-us.wxl", without_xml_comments(WXL))]
        .into_iter()
        .chain(CATALOGS.iter().map(|(lang, text)| (*lang, (*text).to_string())))
    {
        // Catalog comment lines (`#`) and XML comments may credit the upstream project.
        for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.starts_with('#')) {
            let lower = line.to_lowercase();
            assert!(!lower.contains("artcraft launcher") && !lower.contains("getartcraft"), "{name}:{}: {line}", n + 1);
        }
    }
}

#[test]
fn the_installer_is_its_own_product() {
    for text in [WXS, POLICY] {
        assert!(text.contains(HUB_UPGRADE_CODE));
        assert!(!text.contains(OFFICIAL_UPGRADE_CODE));
        assert!(!text.contains("Learning Machines LLC"));
    }
    assert!(WXS.contains(r#"Manufacturer="Bluetwinklez""#));
}

#[test]
fn self_update_never_points_at_the_official_launcher() {
    assert!(!SELF_UPDATE.contains("storytold/craft-launcher"));
    assert!(SELF_UPDATE.contains("pub const SELF_UPDATE_ENABLED: bool = false;"));
}
