use crate::contract::engine::Provider;
use crate::contract::{Caps, Endpoint, EngineQuery, EngineSearchAsk, Release};
use crate::{names, site, store, tamilmv};
use kroma::db::Pool;
use kroma::host::HostStorage as _;
use kroma::{Ctx, Host, Result};

const LIVE_LIMIT: usize = 3;

pub struct TamilmvEngine;

impl Provider for TamilmvEngine {
    async fn caps(&self, ctx: Ctx, ask: Endpoint) -> Result<Caps> {
        let host = Host::from(ctx);
        kroma::blocking(move || site::chosen(host.store(), &ask.url)).await?;
        Ok(Caps {
            search_tmdb: true,
            search_imdb: false,
            tv_search_season: true,
            tv_search_tmdb: false,
            server_title: Some("TamilMV".to_string()),
        })
    }

    async fn search(&self, ctx: Ctx, ask: EngineSearchAsk) -> Result<Vec<Release>> {
        let host = Host::from(ctx);
        kroma::blocking(move || {
            let site = site::chosen(host.store(), &ask.endpoint.url)?;
            cached(host.store(), Search::from(&ask.query), |title| {
                live(&site, title)
            })
        })
        .await
    }
}

#[derive(Clone, Copy)]
struct Search<'a> {
    title: &'a str,
    season: Option<u32>,
    episode: Option<u32>,
}

fn cached(
    pool: &Pool,
    query: Search<'_>,
    fetch: impl FnOnce(&str) -> Result<Vec<Release>>,
) -> Result<Vec<Release>> {
    let query = query.with_title_scope();
    let title = query.title;
    let key = names::clean(title);
    if key.is_empty() && !title.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut stored = store::search(pool, &key)?;
    stored.retain(|release| query.includes(&release.title));
    tracing::info!(target: "tamilmv", "search: title={key:?} season={:?} episode={:?} stored={}", query.season, query.episode, stored.len());
    if key.is_empty() || !stored.is_empty() {
        return Ok(stored);
    }
    let stamp = format!("live:{key}");
    if query.season.is_some() && recently_checked(pool, &stamp)? {
        return Ok(stored);
    }
    let mut releases = fetch(&key)?;
    if query.season.is_some() {
        remember_series(pool, &releases, &stamp)?;
    }
    releases.retain(|release| query.includes(&release.title));
    tracing::info!(target: "tamilmv", "search: title={key:?} live={}", releases.len());
    Ok(releases)
}

impl Search<'_> {
    fn with_title_scope(self) -> Self {
        if self.season.is_some() || self.title.is_empty() {
            return self;
        }
        let parsed = kroma_scene::parse_release_name(self.title);
        Self {
            season: parsed.season,
            episode: parsed.episode,
            ..self
        }
    }

    fn includes(self, title: &str) -> bool {
        let Some(season) = self.season else {
            return true;
        };
        let parsed = kroma_scene::parse_release_name(title);
        if parsed.season != Some(season) {
            return false;
        }
        let Some(wanted) = self.episode else {
            return true;
        };
        parsed
            .episode
            .is_some_and(|start| (start..=parsed.episode_end.unwrap_or(start)).contains(&wanted))
    }
}

fn recently_checked(pool: &Pool, stamp: &str) -> Result<bool> {
    let now = kroma::primitives::now_ms();
    Ok(store::setting(pool, stamp)?
        .and_then(|s| s.parse::<i64>().ok())
        .is_some_and(|at| (0..900_000).contains(&now.saturating_sub(at))))
}

fn remember_series(pool: &Pool, releases: &[Release], stamp: &str) -> Result<()> {
    let now = kroma::primitives::now_ms();
    for release in releases {
        if kroma_scene::parse_release_name(&release.title)
            .season
            .is_none()
        {
            continue;
        }
        let name = names::clean(&release.title);
        store::save(
            pool,
            Some(release),
            &release.guid,
            &release.title,
            release.tmdb_id,
            &name,
            now,
        )?;
    }
    store::set_setting(pool, stamp, &now.to_string())
}

fn live(site: &str, title: &str) -> Result<Vec<Release>> {
    let urls = tamilmv::search_topics(site, title)?;
    Ok(urls
        .into_iter()
        .take(LIVE_LIMIT)
        .flat_map(|url| {
            tamilmv::fetch(&url)
                .map(|page| tamilmv::releases_of(&url, &page))
                .unwrap_or_default()
        })
        .filter(|release| names::contains_whole(&names::clean(&release.title), title))
        .collect())
}

impl<'a> From<&'a EngineQuery> for Search<'a> {
    fn from(query: &'a EngineQuery) -> Self {
        match query {
            EngineQuery::Movie { title, .. } => Self {
                title,
                season: None,
                episode: None,
            },
            EngineQuery::Episode {
                title,
                season,
                episode,
                ..
            } => Self {
                title,
                season: Some(*season),
                episode: Some(*episode),
            },
            EngineQuery::Season { title, season, .. } => Self {
                title,
                season: Some(*season),
                episode: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_season_search_supplies_the_following_episode_queries_without_refetching() {
        let pool = kroma::db::testing::temp_pool("tamilmv-season");
        for sql in [
            include_str!("../../migrations/0001_baseline.sql"),
            include_str!("../../migrations/0002_settings.sql"),
            include_str!("../../migrations/0003_names.sql"),
        ] {
            pool.get().unwrap().execute_batch(sql).unwrap();
        }
        let html = r#"<a href="magnet:?xt=urn:btih:111&dn=The Court (2026) S01 EP (01-04) 720p">one</a>
            <a href="magnet:?xt=urn:btih:222&dn=The Court (2026) S01 EP (05-08) 720p">two</a>
            <a href="magnet:?xt=urn:btih:333&dn=The Court (2026) S02E01 720p">three</a>"#;
        let season = Search {
            title: "The Court",
            season: Some(1),
            episode: None,
        };

        let packs = cached(&pool, season, |_| {
            Ok(tamilmv::releases_of("https://example.org", html))
        })
        .unwrap();
        let episode = cached(
            &pool,
            Search {
                episode: Some(4),
                ..season
            },
            |_| panic!("repeat lookup"),
        )
        .unwrap();
        let missing = cached(
            &pool,
            Search {
                title: "The Court S01E09",
                season: None,
                episode: None,
            },
            |_| panic!("repeat miss"),
        )
        .unwrap();

        assert_eq!(packs.len(), 2);
        assert_eq!(episode.len(), 1);
        assert_eq!(episode[0].guid, "111");
        assert!(missing.is_empty());
    }
}
