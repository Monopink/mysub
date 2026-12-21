use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

const LOCK: &str = include_str!("../../base/rules/rules.lock.json");

#[derive(Deserialize)]
struct RuleCatalog {
    revision: String,
    sources: BTreeMap<String, RuleSource>,
}

#[derive(Deserialize)]
struct RuleSource {
    branch: String,
    #[serde(default)]
    snapshots: BTreeMap<String, String>,
    #[serde(default)]
    device: BTreeMap<String, String>,
}

static CATALOG: LazyLock<RuleCatalog> =
    LazyLock::new(|| serde_json::from_str(LOCK).expect("invalid embedded rule catalog"));

pub(crate) fn revision() -> &'static str {
    &CATALOG.revision
}

pub(crate) fn snapshot_reference(id: &str) -> Option<String> {
    let upstream_path = CATALOG
        .sources
        .values()
        .find_map(|source| source.snapshots.get(id))?;
    if upstream_path.ends_with(".yaml") {
        Some(format!(
            "clash-classic:embedded://base/rules/vendor/{id}.yaml"
        ))
    } else {
        Some(format!("embedded://base/rules/vendor/{id}.list"))
    }
}

pub(crate) fn device_url(id: &str) -> Option<String> {
    CATALOG.sources.iter().find_map(|(repo, source)| {
        source.device.get(id).map(|path| {
            format!(
                "https://raw.githubusercontent.com/{repo}/{}/{path}",
                source.branch
            )
        })
    })
}
