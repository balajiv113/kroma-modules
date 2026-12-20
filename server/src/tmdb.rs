use kroma::domain::MatchCandidate;
use kroma::host::HostCtx;

const MIN_HOST_SCORE: f32 = 0.5;
const HOST_YEAR_WEIGHT: f32 = 0.25;
const YEAR_WEIGHT: f32 = 0.60;
const KIND: &str = "movie";
const CUT_AT: &[&str] = &[" (", " - ", " HD", " UHD", " TRUE", " WEB"];

pub struct Matched {
    pub tmdb_id: u64,
    pub title: String,
}

pub fn lookup(host: &dyn HostCtx, title: &str) -> Option<Matched> {
    let (name, year) = split(title);
    resolve(&name, year, |query| {
        host.metadata_candidates(query, KIND, year)
    })
}

fn resolve(
    name: &str,
    year: Option<u32>,
    mut search: impl FnMut(&str) -> Vec<MatchCandidate>,
) -> Option<Matched> {
    let hits = search(name);
    if year.is_some() && !hits.iter().any(|hit| hit.year == year) {
        if let Some(short) = shorter(name) {
            let mut close = search(short)
                .into_iter()
                .filter(|hit| hit.year == year && nearby(name, &hit.title));
            if let Some(hit) = close.next().filter(|_| close.next().is_none()) {
                return Some(matched(hit));
            }
        }
    }
    hits.into_iter()
        .filter_map(|hit| Some((match_score(year, hit.year, hit.score)?, hit)))
        .reduce(|a, b| if b.0 > a.0 { b } else { a })
        .map(|(_, hit)| matched(hit))
}

fn matched(hit: MatchCandidate) -> Matched {
    Matched {
        tmdb_id: hit.tmdb_id,
        title: hit.title,
    }
}

fn shorter(name: &str) -> Option<&str> {
    let (head, tail) = name.rsplit_once(char::is_whitespace)?;
    let head = head.trim_end();
    (head.chars().count() >= 5 && tail.chars().all(char::is_alphabetic)).then_some(head)
}

fn nearby(name: &str, candidate: &str) -> bool {
    let a = crate::names::clean(name);
    let b = crate::names::clean(candidate);
    if a.chars().count() < 8
        || a.chars()
            .filter(char::is_ascii_digit)
            .ne(b.chars().filter(char::is_ascii_digit))
    {
        return false;
    }
    let prefix = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let suffix = a
        .chars()
        .rev()
        .zip(b.chars().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let left = a.chars().count();
    let right = b.chars().count();
    left.abs_diff(right) <= 1 && prefix + suffix + 1 >= left.max(right)
}

fn match_score(year: Option<u32>, candidate: Option<u32>, score: f32) -> Option<f32> {
    if !(MIN_HOST_SCORE..=1.0).contains(&score) {
        return None;
    }
    let Some(year) = year else { return Some(score) };
    if candidate.is_some_and(|other| other != year) {
        return None;
    }
    let same = candidate == Some(year);
    let bonus = if same { HOST_YEAR_WEIGHT } else { 0.0 };
    let similarity = ((score - bonus) / (1.0 - HOST_YEAR_WEIGHT)).min(1.0);
    Some((if same { YEAR_WEIGHT } else { 0.0 }) + (1.0 - YEAR_WEIGHT) * similarity)
}

pub fn retitle(original: &str, canonical: &str) -> String {
    let original = original.trim_start();
    let (name, _) = split(original);
    format!("{canonical}{}", &original[name.len()..])
}

pub fn split(title: &str) -> (String, Option<u32>) {
    let end = name_end(title);
    let prefix = title[..end].trim_end();
    if let Some(year) = title[end..]
        .strip_prefix(" (")
        .and_then(|s| s.split_once(')'))
        .and_then(|(digits, _)| release_year(digits))
    {
        return (prefix.trim().to_owned(), Some(year));
    }
    for (at, _) in prefix.rmatch_indices(char::is_whitespace) {
        let Some(word) = prefix[at..].split_whitespace().next() else {
            continue;
        };
        if let Some(year) = release_year(word).filter(|_| !prefix[..at].trim().is_empty()) {
            return (prefix[..at].trim().to_owned(), Some(year));
        }
    }
    (prefix.trim().to_owned(), None)
}

fn release_year(word: &str) -> Option<u32> {
    word.parse()
        .ok()
        .filter(|year| word.len() == 4 && (1888..=2099).contains(year))
}

pub fn is_episodic(title: &str) -> bool {
    let lower = title.to_lowercase();
    lower.contains(" ep ")
        || lower.contains(" ep(")
        || lower.contains(" s0")
        || lower.contains(" s1")
}

fn name_end(title: &str) -> usize {
    CUT_AT
        .iter()
        .filter_map(|marker| title.find(marker))
        .min()
        .unwrap_or(title.len())
}

#[cfg(test)]
mod tests {
    use super::{is_episodic, match_score, retitle, split};
    use kroma::domain::MatchCandidate;

    fn film(title: &str, year: u32) -> MatchCandidate {
        MatchCandidate {
            title: title.into(),
            year: Some(year),
            score: 0.6,
            tmdb_id: 1,
            original_title: None,
            poster_url: None,
            overview: None,
            rating: None,
            current: false,
        }
    }

    #[test]
    fn a_same_year_hit_stops_the_search_before_shortening() {
        let found = super::resolve("Ramayana Rise of a Legend", Some(2026), |query| {
            assert_eq!(query, "Ramayana Rise of a Legend");
            vec![film("Ramayana: Rise of a Legend", 2026)]
        });

        assert_eq!(found.unwrap().title, "Ramayana: Rise of a Legend");
    }

    #[test]
    fn older_namesakes_trigger_a_retry_checked_against_the_full_title() {
        let found = super::resolve("Sathyavan Savithri", Some(2026), |query| match query {
            "Sathyavan Savithri" => vec![film(query, 2007), film("Satyavan Savithri", 1977)],
            "Sathyavan" => vec![
                film("Sathyavan Returns", 2026),
                film("Sathyavan Savithiri", 2026),
            ],
            _ => panic!("unexpected query {query}"),
        });

        assert_eq!(found.unwrap().title, "Sathyavan Savithiri");
    }

    #[test]
    fn an_undated_release_never_triggers_a_short_search() {
        let found = super::resolve("Sathyavan Savithri", None, |query| {
            assert_eq!(query, "Sathyavan Savithri");
            vec![]
        });

        assert!(found.is_none());
    }

    #[test]
    fn a_shared_first_word_cannot_confirm_a_different_movie() {
        let found = super::resolve("Sathyavan Savithri", Some(2026), |query| match query {
            "Sathyavan" => vec![
                film("Sathyavan Returns", 2026),
                film("Sathyavan Savithri", 2007),
            ],
            _ => vec![],
        });

        assert!(found.is_none());
    }

    #[test]
    fn the_year_outweighs_an_undated_match_but_cannot_rescue_an_unrelated_title() {
        let year = Some(2026);

        let ramayana = match_score(year, year, 0.5887).unwrap();

        assert!((ramayana - 0.7806).abs() < 0.001);
        assert!(ramayana > match_score(year, None, 0.75).unwrap());
        assert!(match_score(year, year, 0.25).is_none());
        assert!(match_score(year, Some(1993), 0.9).is_none());
    }

    #[test]
    fn a_bare_year_counts_for_matching_and_survives_retitling() {
        let release = "Ramayana 2026 Tamil TRUE WEB-DL - 1080p";

        let parsed = split(release);

        assert_eq!(parsed, ("Ramayana".into(), Some(2026)));
        assert_eq!(
            retitle(release, "Ramayana: Rise of a Legend"),
            "Ramayana: Rise of a Legend 2026 Tamil TRUE WEB-DL - 1080p"
        );
    }

    #[test]
    fn a_number_in_the_title_is_not_the_release_year() {
        assert_eq!(
            split("Blade Runner 2049 (2017)"),
            ("Blade Runner 2049".into(), Some(2017))
        );
        assert_eq!(split("1917 (2019)"), ("1917".into(), Some(2019)));
    }

    #[test]
    fn a_tamilmv_line_splits_into_its_name_and_year() {
        assert_eq!(
            split("Sathyavan Savithri (2026) UHD + ESub - [4K]"),
            ("Sathyavan Savithri".to_string(), Some(2026))
        );
    }

    #[test]
    fn only_the_name_is_replaced_and_the_tags_stay() {
        assert_eq!(
            retitle(
                "Sathyavan Savithri (2026) UHD + ESub - [1080p] - 4GB",
                "Sathyavan Savithiri"
            ),
            "Sathyavan Savithiri (2026) UHD + ESub - [1080p] - 4GB"
        );
    }

    #[test]
    fn a_season_line_is_episodic() {
        assert!(is_episodic("The Court (2026) S01 EP (01-60) HD"));
        assert!(!is_episodic("Sathyavan Savithri (2026) UHD"));
    }
}
