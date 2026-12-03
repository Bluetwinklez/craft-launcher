use artcraft_launcher_core::protocol::{Backend, Capabilities, Command, Event};
use artcraft_launcher_core::{Arch, Os, Platform};
use artcraft_launcher_ui_egui::{Host, LauncherUi, Settings, settings::ViewMode};
use egui_kittest::{Harness, kittest::Queryable};

struct OfflineBackend;

impl Backend for OfflineBackend {
    fn send(&mut self, _command: Command) {}

    fn poll(&mut self) -> Vec<Event> {
        Vec::new()
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities { manage_apps: true, reveal_label: "Show in Explorer", self_update: false, desktop_shortcuts: false }
    }

    fn platform(&self) -> Option<Platform> {
        Some(Platform { os: Os::Windows, arch: Arch::X64 })
    }

    fn now(&self) -> i64 {
        1_791_500_000
    }
}

struct NoHost;
impl Host for NoHost {}

fn check_cards(expected: &[&str]) {
    let settings = Settings { view: ViewMode::Grid, language: "en".into(), notify: false, ..Settings::default() };
    let mut harness = Harness::builder()
        .with_context_setup(artcraft_launcher_ui_egui::framework::install_headless)
        .with_size(egui::vec2(1440.0, 1200.0))
        .build_ui_state(
            move |ui, state: &mut Option<LauncherUi>| {
                let launcher = state.get_or_insert_with(|| LauncherUi::new(ui.ctx(), Box::new(OfflineBackend), settings.clone()));
                launcher.logic(ui.ctx(), &mut NoHost);
                launcher.ui(ui, &mut NoHost);
            },
            None,
        );
    harness.run_steps(8);

    let count = harness
        .query_all_by_role(egui::accesskit::Role::Image)
        .filter(|node| {
            use egui_kittest::kittest::NodeT;
            node.accesskit_node().label().is_some_and(|label| label.ends_with(" icon"))
        })
        .count();
    assert_eq!(count, expected.len());
    for app in expected {
        assert_eq!(harness.query_all_by_label(&format!("{app} icon")).count(), 1, "{app}");
    }
    println!("Verified exactly {count} Windows grid cards: {}", expected.join(", "));
}

#[test]
fn windows_grid_shows_the_signed_catalog() {
    let official = ["PdfCraft", "WordCraft", "GridCraft", "DeckCraft", "DesignCraft", "FilmCraft", "PhotoCraft", "VectorCraft", "FigCraft"];
    check_cards(&official);
    if artcraft_launcher_core::hosted_catalog::CHANNEL == "test" {
        let bytes = include_bytes!("../../core/tests/fixtures/hosted-catalog.toml");
        let sig = include_bytes!("../../core/tests/fixtures/hosted-catalog.toml.sig");
        let catalog = artcraft_launcher_core::hosted_catalog::VerifiedCatalog::verify(bytes, sig).unwrap();
        catalog.activate(Default::default());
        let mut expected = official.to_vec();
        expected.push("Craft Hub Test App");
        check_cards(&expected);
    }
}
