use std::collections::HashSet;

use kroma::db::Pool;
use kroma::Result;
use rusqlite::params;

use crate::contract::Release;

pub fn known(pool: &Pool) -> Result<HashSet<String>> {
    let conn = pool.get()?;
    let mut stmt = conn.prepare("SELECT guid FROM releases")?;
    let guids = stmt.query_map([], |row| row.get::<_, String>(0))?;
    Ok(guids.collect::<rusqlite::Result<HashSet<_>>>()?)
}

pub fn save(
    pool: &Pool,
    release: Option<&Release>,
    guid: &str,
    title: &str,
    tmdb_id: Option<u64>,
    names: &str,
    now: i64,
) -> Result<()> {
    let conn = pool.get()?;
    let json = match release {
        Some(release) => Some(serde_json::to_string(release)?),
        None => None,
    };
    conn.execute(
        "INSERT OR REPLACE INTO releases (guid, title, tmdb_id, release, names, seen_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![guid, title, tmdb_id.map(|id| id as i64), json, names, now],
    )?;
    Ok(())
}

pub fn search(pool: &Pool, key: &str) -> Result<Vec<Release>> {
    let conn = pool.get()?;
    let mut stmt = conn.prepare(
        "SELECT release, names, title FROM releases WHERE release IS NOT NULL
         AND (?1 = '' OR names = '' OR instr(' ' || names || ' ', ' ' || ?1 || ' ') > 0)
         ORDER BY seen_at DESC, guid LIMIT CASE WHEN ?1 = '' THEN 500 ELSE -1 END",
    )?;
    let rows = stmt.query_map(params![key], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (json, names, title) = row?;
        if !key.is_empty()
            && names.is_empty()
            && !crate::names::contains_whole(&crate::names::clean(&title), key)
        {
            continue;
        }
        out.push(serde_json::from_str(&json)?);
        if out.len() == 500 {
            break;
        }
    }
    Ok(out)
}

pub fn setting(pool: &Pool, key: &str) -> Result<Option<String>> {
    let conn = pool.get()?;
    let mut stmt = conn.prepare("SELECT value FROM module_settings WHERE key = ?1")?;
    let mut rows = stmt.query_map(params![key], |row| row.get::<_, String>(0))?;
    Ok(rows.next().transpose()?)
}

pub fn set_setting(pool: &Pool, key: &str, value: &str) -> Result<()> {
    let conn = pool.get()?;
    conn.execute(
        "INSERT OR REPLACE INTO module_settings (key, value) VALUES (?1, ?2)",
        params![key, value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{names, tamilmv};

    #[test]
    fn a_search_finds_each_recent_title_including_a_pre_migration_row() {
        let pool = kroma::db::testing::temp_pool("tamilmv-recent");
        let conn = pool.get().unwrap();
        conn.execute_batch(include_str!("../../migrations/0001_baseline.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../../migrations/0003_names.sql"))
            .unwrap();
        drop(conn);
        let cases = [
            (
                "Ramayana Rise of a Legend 2026",
                "Ramayana: Rise of a Legend (2026) TRUE WEB-DL",
                "Ramayana (2026)",
            ),
            (
                "Sathyavan Savithiri 2026",
                "Sathyavan Savithiri (2026) HQ HDRip",
                "Sathyavan Savithri (2026)",
            ),
            ("The Court", "The Court (2026) S01 EP (01-04) 720p", ""),
            (
                "The Hurricane Heist 2018",
                "The Hurricane Heist (2018) BluRay",
                "",
            ),
        ];
        for (id, (_, title, original)) in cases.iter().enumerate() {
            let html =
                format!(r#"<a href="magnet:?xt=urn:btih:{id:040x}&dn={title}">download</a>"#);
            let release = tamilmv::releases_of("https://example.org", &html)
                .pop()
                .unwrap();
            let names = if original.is_empty() {
                String::new()
            } else {
                names::names_for(title, original)
            };
            super::save(&pool, Some(&release), &release.guid, title, None, &names, 1).unwrap();
        }

        for (query, expected, _) in cases {
            let found = super::search(&pool, &names::clean(query)).unwrap();
            assert_eq!(found.len(), 1, "{query}");
            assert_eq!(found[0].title, expected);
        }
    }
}
