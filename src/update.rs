//! Verifica se há versão nova no GitHub. Uma consulta por abertura, em
//! segundo plano; sem rede ou com erro, simplesmente não mostra nada.

use std::sync::{Arc, Mutex};

use serde::Deserialize;

const RELEASES: &str = "https://api.github.com/repos/lucascampos42/chathist/releases?per_page=10";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Release {
    pub tag: String,
    pub url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Dispara a verificação numa thread e pede repaint quando terminar.
pub(crate) fn spawn(ctx: egui::Context) -> Arc<Mutex<Option<Release>>> {
    let slot = Arc::new(Mutex::new(None));
    let out = slot.clone();
    std::thread::spawn(move || {
        if let Some(found) = fetch() {
            if let Ok(mut guard) = out.lock() {
                *guard = Some(found);
            }
            ctx.request_repaint();
        }
    });
    slot
}

fn fetch() -> Option<Release> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .build()
        .new_agent();
    let releases: Vec<GhRelease> = agent
        .get(RELEASES)
        .header("User-Agent", "chathist")
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?
        .body_mut()
        .read_json()
        .ok()?;
    newer_than(env!("CARGO_PKG_VERSION"), &releases)
}

/// Maior versão publicada acima da atual. Pre-releases (beta) só contam
/// enquanto a versão atual também for pre-release.
fn newer_than(current: &str, releases: &[GhRelease]) -> Option<Release> {
    let current = semver::Version::parse(current).ok()?;
    let accept_pre = !current.pre.is_empty();
    releases
        .iter()
        .filter(|r| !r.draft && (accept_pre || !r.prerelease))
        .filter_map(|r| {
            let version = semver::Version::parse(r.tag_name.trim_start_matches('v')).ok()?;
            (version > current).then_some((version, r))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, r)| Release {
            tag: r.tag_name.clone(),
            url: r.html_url.clone(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, prerelease: bool) -> GhRelease {
        GhRelease {
            tag_name: tag.into(),
            html_url: format!("https://x/{tag}"),
            draft: false,
            prerelease,
        }
    }

    #[test]
    fn picks_highest_newer_release() {
        let list = [
            rel("v0.1.0-beta.1", true),
            rel("v0.1.0-beta.2", true),
            rel("v0.1.0", false),
        ];
        let found = newer_than("0.1.0-beta.1", &list).unwrap();
        assert_eq!(found.tag, "v0.1.0");
        assert!(newer_than("0.1.0", &list).is_none());
    }

    #[test]
    fn stable_ignores_prereleases() {
        let list = [rel("v0.3.0-beta.1", true), rel("v0.2.0", false)];
        assert_eq!(newer_than("0.2.0", &list), None);
        assert_eq!(newer_than("0.1.0", &list).unwrap().tag, "v0.2.0");
    }
}
