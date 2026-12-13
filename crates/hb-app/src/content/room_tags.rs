use super::{local_storage, profiles::PandaAccent};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    io::{BufReader, Read},
};

pub(super) type Tags = HashMap<String, PandaAccent>;
#[derive(Default, Deserialize)]
#[serde(default)]
struct Entry {
    #[serde(alias = "n")]
    name: Option<String>,
    #[serde(alias = "u")]
    uid: Option<String>,
    tag: Option<PandaAccent>,
    t: i64,
}
#[derive(Deserialize)]
struct List {
    ok: serde_json::Value,
    list: Vec<Entry>,
}

fn collect(cached: Option<&str>, fresh: Vec<Entry>, uid: &str, nickname: &str) -> Tags {
    let cached: BTreeMap<String, Entry> = cached
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let mut latest = HashMap::<String, (i64, Option<PandaAccent>)>::new();
    for (key, entry) in cached
        .into_iter()
        .chain(fresh.into_iter().map(|e| (String::new(), e)))
    {
        let name = entry
            .name
            .filter(|n| !n.is_empty())
            .unwrap_or(key)
            .to_lowercase();
        let id = entry.uid.as_deref().unwrap_or("");
        if name.is_empty() || (!id.is_empty() && id == uid) || (id.is_empty() && name == nickname) {
            continue;
        }
        if latest.get(&name).map_or(true, |(t, _)| entry.t >= *t) {
            latest.insert(name, (entry.t, entry.tag));
        }
    }
    latest
        .into_iter()
        .filter_map(|(name, (_, t))| {
            Some((
                name,
                t.filter(|tag| matches!(tag.t.as_str(), "solid" | "grad"))?,
            ))
        })
        .collect()
}

pub(super) fn load(agent: &ureq::Agent, server: &str, uid: &str, name: &str) -> Tags {
    let cached = local_storage::get("pandaRemoteCache");
    let fresh: Option<List> = agent
        .get(&format!("{server}/profiles?light=1"))
        .call()
        .ok()
        .and_then(|r| {
            serde_json::from_reader(BufReader::new(r.into_reader().take(10 * 1024 * 1024))).ok()
        });
    collect(
        cached.as_deref(),
        fresh
            .filter(|l| super::profiles_client::is_ok(Some(&l.ok)))
            .map(|l| l.list)
            .unwrap_or_default(),
        uid,
        &name.to_lowercase(),
    )
}

