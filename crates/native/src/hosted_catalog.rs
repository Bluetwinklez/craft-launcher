//! Verifies and durably accepts one catalog snapshot before any jobs can use it.
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::Once;
use std::time::Duration;

use lantern_core::hosted_catalog::{
    BUILD_CATALOG_SIG, BUILD_CATALOG_TOML, CATALOG_URL, CHANNEL, ICON_BASE, MAX_CATALOG_BYTES, MAX_ICON_BYTES, MAX_SIGNATURE_BYTES, SIGNATURE_URL,
    VerifiedCatalog, valid_icon,
};
use serde::{Deserialize, Serialize};

use crate::http::Http;
use crate::paths::{Paths, write_atomic};

static LOADED: Once = Once::new();
const MAX_CACHE_BYTES: usize = 16 << 20;

#[derive(Serialize, Deserialize)]
struct SignedPair {
    catalog: String,
    signature: String,
}

impl SignedPair {
    fn verify(&self) -> Result<VerifiedCatalog, String> {
        VerifiedCatalog::verify(self.catalog.as_bytes(), self.signature.as_bytes())
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    latest: SignedPair,
    sequence: u64,
    digest: String,
    // Preserve signed identities of removed apps, including across restarts.
    archived: Vec<SignedPair>,
}

impl Saved {
    fn open(path: &Path) -> Result<Self, String> {
        let bytes = read_capped(path, MAX_CACHE_BYTES).ok_or("catalog cache missing or exceeds the size limit")?;
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())
    }

    fn verified(&self) -> Result<(VerifiedCatalog, Vec<VerifiedCatalog>), String> {
        let latest = self.latest.verify()?;
        if latest.sequence() != self.sequence || latest.digest() != self.digest {
            return Err("catalog cache metadata does not match its signed payload".into());
        }
        let archived = self.archived.iter().map(SignedPair::verify).collect::<Result<Vec<_>, _>>()?;
        for (i, prior) in archived.iter().enumerate() {
            latest.admit_after(prior)?;
            for older in &archived[..i] {
                prior.admit_after(older)?;
            }
        }
        Ok((latest, archived))
    }
}

fn fetcher() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(12)))
            .user_agent(concat!("lantern/", env!("CARGO_PKG_VERSION")))
            .build(),
    )
}

fn fetch(agent: &ureq::Agent, url: &str, max: usize) -> Result<Vec<u8>, String> {
    let icon_base = format!("{ICON_BASE}/");
    if url != CATALOG_URL && url != SIGNATURE_URL && !url.starts_with(&icon_base) {
        return Err("unapproved catalog resource URL".into());
    }
    let mut result = agent.get(url).call().map_err(|e| format!("{url}: {e}"))?;
    let mut out = Vec::new();
    result.body_mut().as_reader().take(max as u64 + 1).read_to_end(&mut out).map_err(|e| e.to_string())?;
    if out.len() > max {
        return Err("catalog response exceeds size limit".into());
    }
    Ok(out)
}

fn fetch_pair(agent: &ureq::Agent) -> Result<SignedPair, String> {
    let fetch_text = |url, max| String::from_utf8(fetch(agent, url, max)?).map_err(|e| e.to_string());
    Ok(SignedPair { catalog: fetch_text(CATALOG_URL, MAX_CATALOG_BYTES)?, signature: fetch_text(SIGNATURE_URL, MAX_SIGNATURE_BYTES)? })
}

pub fn load_once(http: Option<&Http>, paths: &Paths) {
    LOADED.call_once(|| {
        let cache = paths.feed_cache().with_file_name(format!("lantern-{CHANNEL}-apps.json"));
        // Earlier releases cached another catalog here. Its sequence numbers belong to that file, so
        // it is only read for the identities of apps that have since left the catalog.
        let earlier = paths.feed_cache().with_file_name(format!("lantern-{CHANNEL}-catalog.json"));
        let agent = http.map(|_| fetcher());
        let remote = agent.as_ref().map(fetch_pair);
        let result = select_and_cache(&cache, remote);
        let Some(mut catalog) = result else { return };
        retain_earlier(&mut catalog, &earlier, still_installed);
        let mut icons = HashMap::new();
        let mut network_available = true;
        for (id, url, digest) in catalog.icons() {
            if lantern_core::catalog::app_icon_png(id).is_some_and(|b| valid_icon(b, digest)) {
                continue;
            }
            if let Some(icon) = fetch_cached_icon(agent.as_ref(), &cache, url, digest, &mut network_available) {
                icons.insert(id.to_string(), icon);
            }
        }
        // Unit tests run against the fixture apps; a snapshot is process-wide and would replace them.
        #[cfg(not(test))]
        catalog.activate(icons);
        #[cfg(test)]
        drop((catalog, icons));
    });
}

fn retain_earlier(catalog: &mut VerifiedCatalog, earlier: &Path, installed: impl Fn(&lantern_core::hosted_catalog::CommunityInstall) -> bool) {
    let Ok((latest, archived)) = Saved::open(earlier).and_then(|saved| saved.verified()) else { return };
    catalog.retain_retired(&latest, &installed);
    for prior in &archived {
        catalog.retain_retired(prior, &installed);
    }
}

fn select_and_cache(cache: &Path, remote: Option<Result<SignedPair, String>>) -> Option<VerifiedCatalog> {
    let seed = || VerifiedCatalog::verify(BUILD_CATALOG_TOML, BUILD_CATALOG_SIG).ok();
    let Some(parent) = cache.parent() else { return seed() };
    let lock = std::fs::create_dir_all(parent)
        .and_then(|()| std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(cache.with_extension("lock")))
        .and_then(|file| {
            file.lock()?;
            Ok(file)
        });
    let Ok(_lock) = lock else {
        return verified_fallback(cache);
    };
    let previous = Saved::open(cache).ok().and_then(|saved| {
        let (latest, archived) = saved.verified().ok()?;
        latest.admit_after(&seed()?).ok()?;
        Some((saved, latest, archived))
    });

    let accepted = remote.map(|response| -> Result<_, String> {
        let pair = response?;
        let next = pair.verify()?;
        next.admit_after(&seed().ok_or("bundled catalog signature is invalid")?)?;
        let archived = if let Some((saved, latest, history)) = &previous {
            next.admit_after(latest)?;
            for older in history {
                next.admit_after(older)?;
            }
            if next.digest() == latest.digest() {
                return Ok(None);
            }
            let mut records: Vec<_> = saved.archived.iter().collect();
            if next.has_removed_entries(latest) {
                records.push(&saved.latest);
            }
            records
        } else {
            Vec::new()
        };
        #[derive(Serialize)]
        struct Commit<'a> {
            latest: &'a SignedPair,
            sequence: u64,
            digest: &'a str,
            archived: Vec<&'a SignedPair>,
        }
        let bytes =
            serde_json::to_vec(&Commit { latest: &pair, sequence: next.sequence(), digest: next.digest(), archived }).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_CACHE_BYTES {
            return Err("catalog cache exceeds the size limit".into());
        }
        write_atomic(cache, &bytes)?;
        Ok(Some(next))
    });
    match accepted {
        Some(Ok(Some(mut next))) => {
            if let Some((_, latest, archived)) = previous {
                next.retain_retired(&latest, still_installed);
                for prior in &archived {
                    next.retain_retired(prior, still_installed);
                }
            }
            Some(next)
        }
        outcome => {
            if let Some(Err(why)) = outcome {
                log::warn!("Lantern catalog unavailable: {why}");
            }
            previous
                .map(|(_, mut latest, archived)| {
                    for prior in &archived {
                        latest.retain_retired(prior, still_installed);
                    }
                    latest
                })
                .or_else(seed)
        }
    }
}

fn still_installed(identity: &lantern_core::hosted_catalog::CommunityInstall) -> bool {
    #[cfg(windows)]
    {
        // If detection itself failed, preserve the inactive card so the user can still manage the copy.
        crate::install::community_msi::related_products(identity).map_or_else(
            |why| {
                log::warn!("could not check a removed catalog application: {why}");
                true
            },
            |products| !products.is_empty(),
        )
    }
    #[cfg(not(windows))]
    {
        let _ = identity;
        false
    }
}

fn verified_fallback(cache: &Path) -> Option<VerifiedCatalog> {
    let seed = VerifiedCatalog::verify(BUILD_CATALOG_TOML, BUILD_CATALOG_SIG).ok()?;
    let candidate = || {
        let (mut latest, archived) = Saved::open(cache).ok()?.verified().ok()?;
        latest.admit_after(&seed).ok()?;
        for prior in &archived {
            latest.retain_retired(prior, still_installed);
        }
        Some(latest)
    };
    candidate().or(Some(seed))
}

fn fetch_cached_icon(agent: Option<&ureq::Agent>, cache: &Path, url: &str, digest: &str, network_available: &mut bool) -> Option<Vec<u8>> {
    let saved = cache.with_file_name(format!("catalog-icon-{digest}.png"));
    read_capped(&saved, MAX_ICON_BYTES).filter(|b| valid_icon(b, digest)).or_else(|| {
        if !*network_available {
            return None;
        }
        let bytes = fetch(agent?, url, MAX_ICON_BYTES)
            .map_err(|_| {
                *network_available = false;
            })
            .ok()?;
        if !valid_icon(&bytes, digest) {
            return None;
        }
        if let Err(why) = write_atomic(&saved, &bytes) {
            log::warn!("could not cache catalog icon: {why}");
        }
        Some(bytes)
    })
}

fn read_capped(path: &Path, max: usize) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > max as u64 {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= max).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_start_reverifies_one_atomic_cache_and_uses_seed_after_tampering() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("catalog.json");
        let pair = SignedPair {
            catalog: String::from_utf8(BUILD_CATALOG_TOML.to_vec()).unwrap(),
            signature: String::from_utf8(BUILD_CATALOG_SIG.to_vec()).unwrap(),
        };
        let digest = pair.verify().unwrap().digest().to_string();
        assert_eq!(select_and_cache(&cache, Some(Ok(pair))).unwrap().digest(), digest);
        assert!(cache.is_file());
        assert_eq!(select_and_cache(&cache, None).unwrap().digest(), digest);
        let mut saved = Saved::open(&cache).unwrap();
        saved.latest.catalog.push('\n');
        write_atomic(&cache, &serde_json::to_vec(&saved).unwrap()).unwrap();
        assert!(Saved::open(&cache).unwrap().verified().is_err());
        assert_eq!(select_and_cache(&cache, None).unwrap().digest(), digest);
    }

    #[test]
    fn cached_icons_must_match_the_signed_digest() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("catalog.json");
        let catalog = VerifiedCatalog::verify(BUILD_CATALOG_TOML, BUILD_CATALOG_SIG).unwrap();
        let (id, url, digest) = catalog.icons().next().unwrap();
        let icon = lantern_core::catalog::app_icon_png(id).unwrap();
        let saved = cache.with_file_name(format!("catalog-icon-{digest}.png"));
        std::fs::write(&saved, icon).unwrap();
        assert_eq!(fetch_cached_icon(None, &cache, url, digest, &mut false).as_deref(), Some(icon));
        std::fs::write(&saved, b"tampered").unwrap();
        assert!(fetch_cached_icon(None, &cache, url, digest, &mut false).is_none());
    }
}
