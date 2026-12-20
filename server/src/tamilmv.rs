use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use scraper::{Html, Selector};
use serde_json::Value;

use crate::contract::Release;
use kroma::Result;

pub const MAX_TOPICS: usize = 60;
const MOVIES: u32 = 2000;
const TV: u32 = 5000;
const REQUEST_GAP: Duration = Duration::from_secs(2);
static LAST_REQUEST: Mutex<Option<Instant>> = Mutex::new(None);

pub fn topic_links(html: &str, base: &str) -> Vec<String> {
    let document = Html::parse_document(html);
    let anchor = Selector::parse("a[href]").expect("static selector");
    let mut seen = HashSet::new();
    document
        .select(&anchor)
        .filter_map(|a| a.value().attr("href"))
        .filter(|href| href.contains("/forums/topic/"))
        .map(|href| absolute(href, base))
        .filter(|url| seen.insert(url.clone()))
        .take(MAX_TOPICS)
        .collect()
}

pub fn search_topics(site: &str, term: &str) -> Result<Vec<String>> {
    let url = format!(
        "{}/search/api/search.php?q={}&page=1&per_page=100&sort=newest",
        site.trim_end_matches('/'),
        encode(term)
    );
    let body = fetch(&url)?;
    Ok(parse_search(&body, site))
}

fn parse_search(body: &str, site: &str) -> Vec<String> {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(results) = json.get("results").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    results
        .iter()
        .filter(|item| {
            item.get("starter_role")
                .and_then(Value::as_str)
                .is_some_and(|r| !r.trim().is_empty())
        })
        .filter_map(|item| {
            let tid = item
                .get("tid")
                .and_then(Value::as_i64)
                .filter(|tid| *tid > 0)?;
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default();
            Some(format!(
                "{}/index.php?/forums/topic/{tid}-{}/",
                site.trim_end_matches('/'),
                slugify(title)
            ))
        })
        .filter(|url| seen.insert(url.clone()))
        .collect()
}

fn slugify(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars().filter(|c| *c != '\'') {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

fn encode(term: &str) -> String {
    term.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

pub fn releases_of(url: &str, html: &str) -> Vec<Release> {
    let document = Html::parse_document(html);
    let anchor = Selector::parse("a[href]").expect("static selector");
    let published = posted_at(&document);
    document
        .select(&anchor)
        .filter_map(|a| a.value().attr("href"))
        .filter(|href| href.starts_with("magnet:"))
        .filter_map(|magnet| release_from(url, magnet, published.clone()))
        .collect()
}

fn posted_at(document: &Html) -> Option<String> {
    let time = Selector::parse("time[datetime]").expect("static selector");
    document
        .select(&time)
        .find_map(|t| t.value().attr("datetime"))
        .map(str::to_string)
}

fn release_from(url: &str, magnet: &str, published: Option<String>) -> Option<Release> {
    let hash = info_hash(magnet)?;
    let params = query_params(magnet);
    let title = params
        .get("dn")
        .map(|dn| clean_name(dn))
        .unwrap_or_else(|| url.to_string());
    let category = if crate::tmdb::is_episodic(&title) {
        TV
    } else {
        MOVIES
    };
    Some(Release {
        title,
        guid: hash.clone(),
        protocol: "torrent".to_string(),
        link: None,
        magnet: Some(magnet.to_string()),
        info_hash: Some(hash),
        size_bytes: params.get("xl").and_then(|xl| xl.parse().ok()),
        seeders: Some(1),
        leechers: Some(1),
        grabs: None,
        tmdb_id: None,
        imdb_id: None,
        published_at: published,
        details_url: Some(url.to_string()),
        categories: vec![category],
        download_volume_factor: Some(0.0),
        upload_volume_factor: Some(1.0),
    })
}

fn clean_name(dn: &str) -> String {
    let name = dn.trim_end_matches(".mkv").trim();
    let lower = name.to_lowercase();
    match lower.starts_with("www.1tamilmv") {
        true => name
            .split_once(" - ")
            .map(|(_, rest)| rest.to_string())
            .unwrap_or_else(|| name.to_string()),
        false => name.to_string(),
    }
}

fn query_params(magnet: &str) -> std::collections::HashMap<String, String> {
    let query = magnet.split_once('?').map(|(_, q)| q).unwrap_or_default();
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, value)| (key.to_string(), percent_decode(value)))
        .collect()
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match (bytes[i], bytes.get(i + 1..i + 3)) {
            (b'+', _) => out.push(b' '),
            (b'%', Some(hex)) => match std::str::from_utf8(hex)
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                Some(byte) => {
                    out.push(byte);
                    i += 2;
                }
                None => out.push(b'%'),
            },
            (other, _) => out.push(other),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn fetch(url: &str) -> Result<String> {
    pace();
    let response = kroma::http::Fetch::new()
        .purpose("tamilmv")
        .max_time(30)
        .get(url)?
        .ensure_ok()?;
    Ok(response.text())
}

fn pace() {
    let mut last = LAST_REQUEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(at) = *last {
        if let Some(wait) = REQUEST_GAP.checked_sub(at.elapsed()) {
            std::thread::sleep(wait);
        }
    }
    *last = Some(Instant::now());
}

fn absolute(href: &str, base: &str) -> String {
    if href.starts_with("http") {
        href.to_string()
    } else {
        format!(
            "{}/{}",
            base.trim_end_matches('/'),
            href.trim_start_matches('/')
        )
    }
}

fn info_hash(magnet: &str) -> Option<String> {
    let rest = magnet.split("xt=urn:btih:").nth(1)?;
    let hash: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    (!hash.is_empty()).then(|| hash.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::{info_hash, releases_of, topic_links};

    const HOME: &str = r#"<html><body>
        <a href="https://www.1tamilmv.de/index.php?/forums/topic/202024-sathyavan-savithri/">one</a>
        <a href="/index.php?/forums/topic/202040-ramayana/">two</a>
        <a href="https://www.1tamilmv.de/index.php?/forums/topic/202024-sathyavan-savithri/">again</a>
        <a href="/about">about</a>
    </body></html>"#;

    const TOPIC: &str = r#"<html><body>
        <a href="magnet:?xt=urn:btih:ABCDEF0123&dn=www.1TamilMV.de%20-%20Sathyavan%20Savithri%20%282026%29%20-%204K%20SDR.mkv&xl=4711319537">4k</a>
        <a href="magnet:?xt=urn:btih:1122334455&dn=www.1TamilMV.de%20-%20Sathyavan%20Savithri%20%282026%29%20-%201080p.mkv&xl=1400000000">1080</a>
    </body></html>"#;

    #[test]
    fn topic_links_are_absolute_unique_and_in_page_order() {
        let links = topic_links(HOME, "https://www.1tamilmv.de");

        assert_eq!(
            links,
            vec![
                "https://www.1tamilmv.de/index.php?/forums/topic/202024-sathyavan-savithri/"
                    .to_string(),
                "https://www.1tamilmv.de/index.php?/forums/topic/202040-ramayana/".to_string(),
            ]
        );
    }

    #[test]
    fn every_magnet_of_a_topic_is_its_own_release_named_by_its_file() {
        let releases = releases_of("https://site/topic/1", TOPIC);

        assert_eq!(releases.len(), 2);
        assert_eq!(releases[0].title, "Sathyavan Savithri (2026) - 4K SDR");
        assert_eq!(releases[1].title, "Sathyavan Savithri (2026) - 1080p");
    }

    #[test]
    fn each_release_carries_its_own_hash_and_size() {
        let releases = releases_of("https://site/topic/1", TOPIC);

        assert_eq!(releases[0].info_hash.as_deref(), Some("abcdef0123"));
        assert_eq!(releases[1].size_bytes, Some(1_400_000_000));
    }

    #[test]
    fn a_topic_without_a_magnet_has_no_releases() {
        assert!(releases_of("https://site/topic/2", "<html><h1>x</h1></html>").is_empty());
    }

    #[test]
    fn the_hash_is_read_from_the_magnet_and_lowercased() {
        assert_eq!(
            info_hash("magnet:?xt=urn:btih:ABC123&dn=x").as_deref(),
            Some("abc123")
        );
    }

    #[test]
    fn a_search_result_becomes_its_topic_url_with_a_slug_of_its_title() {
        let body = r#"{"results":[{"tid":202024,"title":"The Court (2026) S01 EP (01-60)","starter_role":"Admin"},{"tid":5,"title":"Skipped","starter_role":""}]}"#;

        let urls = super::parse_search(body, "https://www.1tamilmv.de");

        assert_eq!(urls, vec!["https://www.1tamilmv.de/index.php?/forums/topic/202024-the-court-2026-s01-ep-01-60/".to_string()]);
    }

    #[test]
    fn a_slug_drops_apostrophes_and_collapses_separators() {
        assert_eq!(
            super::slugify("Jackie Chan's The Tuxedo (2002)"),
            "jackie-chans-the-tuxedo-2002"
        );
    }

    #[test]
    fn a_search_term_is_percent_encoded() {
        assert_eq!(super::encode("The Court S01"), "The+Court+S01");
    }
}
