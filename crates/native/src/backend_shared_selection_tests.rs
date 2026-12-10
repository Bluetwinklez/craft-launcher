//! Authored representative main-supported release shapes, not live third-party metadata or payloads.
use super::*;
use crate::source::Answer;

fn representative(app: &LanternApp, tag: &str, at: i64) -> Release {
    let parsed = version::parse(tag).unwrap();
    let name = format!("{}-{parsed}-windows-x64-portable.zip", app.id);
    let prefix = format!("https://github.com/{}/releases/download/{tag}/", app.repo);
    let mut release = lantern_core::release::parse_github_release(
        &serde_json::json!({
        "draft":false,"prerelease":true,"tag_name":tag,"assets":[
            {"name":name,"size":123,"browser_download_url":format!("{prefix}{name}")},
            {"name":"SHA256SUMS.txt","size":100,"browser_download_url":format!("{prefix}SHA256SUMS.txt")}
        ]})
        .to_string(),
        app.repo,
    )
    .unwrap();
    release.published_at = Some(at);
    release
}
struct Published(Vec<Release>);
impl ReleaseSource for Published {
    fn latest(&self, _query: &ReleaseQuery, _pre: bool) -> Answer {
        Answer { latest: LatestRelease::None, source: Source::GitHubApi }
    }
    fn versions(&self, _query: &ReleaseQuery) -> Result<Vec<Release>, String> {
        Ok(self.0.clone())
    }
    fn cached(&self, _query: &ReleaseQuery, _pre: bool) -> Option<LatestRelease> {
        None
    }
    fn rate_limited_until(&self) -> Option<i64> {
        None
    }
    fn save(&self) {}
}
#[test]
fn shared_selection_legacy_native_follow_and_pin_keep_main_tag_checksums_and_publication_order() {
    // Apps without their own Nightly channel keep main's publication-time ordering.
    for id in ["solidcraft", "mailcraft"] {
        let app = lantern_core::test_catalog::app(id).unwrap();
        for prefix in ["v1.0.0-dev.nightly.1", "v1.0.0-nightly.1"] {
            let mut older = representative(app, prefix, 200);
            if prefix == "v1.0.0-nightly.1" {
                older.assets.truncate(1);
                older.assets[0].sha256 = Some("ab".repeat(32));
            }
            let newer = representative(app, "v2.0.0-nightly.1", 100);
            assert!(lantern_core::release::has_published_checksum(&older));
            for releases in [vec![newer.clone(), older.clone()], vec![older.clone(), newer.clone()]] {
                let published = Published(releases);
                let answer = published.chosen(&ReleaseQuery::for_app(app, app.repo), &VersionTrack::Nightly);
                let LatestRelease::Found(chosen) = answer.latest else { panic!("main-supported Nightly must remain selectable for {id}") };
                assert_eq!(chosen, older, "legacy follows publication time, not first-party canonical order");
                let pin = published.chosen(&ReleaseQuery::for_app(app, app.repo), &VersionTrack::Pinned(newer.tag.clone()));
                assert!(matches!(pin.latest, LatestRelease::Found(ref selected) if selected==&newer));
                let mut equal = newer.clone();
                equal.published_at = older.published_at;
                for tied in [vec![older.clone(), equal.clone()], vec![equal, older.clone()]] {
                    let expected = tied.last().unwrap().clone();
                    let selected = Published(tied).chosen(&ReleaseQuery::for_app(app, app.repo), &VersionTrack::Nightly);
                    assert_eq!(selected.latest, LatestRelease::Found(expected), "main keeps the last input on equal publication timestamps");
                }
            }
        }
    }
}

#[test]
fn shared_selection_a_feed_repo_rename_keeps_the_apps_separate_channel_policy() {
    let feed = Feed::parse(r#"{"repo_renames":[{"old_name":"storytold/photocraft","new_name":"storytold/photocraft-studio"}]}"#).unwrap();
    let photo = release_query(Some(&feed), LanternApp::by_id("photocraft").unwrap());
    assert_eq!(photo.repo, "storytold/photocraft-studio");
    assert!(photo.separate_nightly, "the policy follows the app, not the renamed repo string");
    assert!(!release_query(Some(&feed), lantern_core::test_catalog::app("solidcraft").unwrap()).separate_nightly);
}
