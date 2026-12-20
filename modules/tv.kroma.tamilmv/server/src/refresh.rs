use kroma::host::HostStorage as _;
use kroma::Host;

use crate::{names, site, store, tamilmv, tmdb};

pub fn run(host: &Host) -> kroma::Result<usize> {
    let known = store::known(host.store())?;
    let now = kroma::primitives::now_ms();
    let site = site::current(host.store())?;
    let home = tamilmv::fetch(&site)?;
    let mut added = 0;
    for url in tamilmv::topic_links(&home, &site) {
        if known.contains(&url) {
            continue;
        }
        let Ok(page) = tamilmv::fetch(&url) else {
            continue;
        };
        let releases = tamilmv::releases_of(&url, &page);
        if releases.is_empty() {
            store::save(host.store(), None, &url, "", None, "", now)?;
        }
        for mut release in releases {
            let original = release.title.clone();
            let mut matched_name = String::new();
            let matched = if tmdb::is_episodic(&original) {
                None
            } else {
                tmdb::lookup(host, &original)
            };
            if let Some(found) = &matched {
                release.title = tmdb::retitle(&original, &found.title);
                release.tmdb_id = Some(found.tmdb_id);
                matched_name = found.title.clone();
            }
            let names = names::names_for(&matched_name, &original);
            let guid = release.guid.clone();
            store::save(
                host.store(),
                Some(&release),
                &guid,
                &release.title,
                release.tmdb_id,
                &names,
                now,
            )?;
        }
        store::save(host.store(), None, &url, "", None, "", now)?;
        added += 1;
    }
    tracing::info!(target: "tamilmv", "refresh: processed {added} new topics");
    Ok(added)
}
