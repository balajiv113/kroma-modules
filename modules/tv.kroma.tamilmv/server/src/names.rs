const CUT_AT: &[&str] = &[
    " (", " - ", " HD", " UHD", " TRUE", " WEB", " BR", " HQ", " S0", " EP ", " EP(", " 720",
    " 1080", " 2160", " 4K",
];
const SITE_PREFIX: &str = "www.1tamilmv";

pub fn clean(name: &str) -> String {
    let trimmed = match name.to_lowercase().starts_with(SITE_PREFIX) {
        true => name.split_once(" - ").map_or(name, |(_, rest)| rest),
        false => name,
    };
    let trimmed = trimmed.trim();
    let trimmed = trimmed
        .rsplit_once(char::is_whitespace)
        .filter(|(_, tail)| is_suffix(tail))
        .map_or(trimmed, |(name, _)| name.trim_end());
    let end = CUT_AT
        .iter()
        .filter_map(|marker| trimmed.find(marker))
        .min()
        .unwrap_or(trimmed.len());
    trimmed[..end]
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_suffix(token: &str) -> bool {
    if token
        .parse::<u32>()
        .is_ok_and(|year| (1888..=2099).contains(&year))
    {
        return true;
    }
    let token = token.to_ascii_lowercase();
    let Some(tag) = token.strip_prefix('s') else {
        return false;
    };
    let (season, episode) = tag.split_once('e').unwrap_or((tag, "0"));
    season.parse::<u32>().is_ok() && episode.parse::<u32>().is_ok()
}

pub fn names_for(tmdb_title: &str, tamilmv_title: &str) -> String {
    let tmdb = clean(tmdb_title);
    let own = clean(tamilmv_title);
    match (tmdb.is_empty(), own == tmdb) {
        (true, _) => own,
        (false, true) => tmdb,
        (false, false) => format!("{tmdb} {own}"),
    }
}

pub fn contains_whole(names: &str, key: &str) -> bool {
    !key.is_empty() && format!(" {names} ").contains(&format!(" {key} "))
}

#[cfg(test)]
mod tests {
    use super::{clean, contains_whole, names_for};

    #[test]
    fn a_movie_query_with_its_year_matches_the_indexed_names() {
        let names = names_for(
            "Ramayana: Rise of a Legend",
            "Ramayana (2026) Tamil TRUE WEB-DL",
        );

        assert!(contains_whole(
            &names,
            &clean("Ramayana Rise of a Legend 2026")
        ));
        assert!(contains_whole(&names, &clean("Ramayana 2026")));
    }

    #[test]
    fn episode_search_keeps_the_entire_show_name() {
        assert_eq!(clean("The Court s01e01"), "the court");
    }

    #[test]
    fn a_tamilmv_line_is_cleaned_to_its_plain_name() {
        assert_eq!(
            clean("www.1TamilMV.de - The Court (2026) S01 EP (01-60) HD"),
            "the court"
        );
    }

    #[test]
    fn a_query_matches_whole_words_only() {
        assert!(contains_whole("the court", "court"));
        assert!(!contains_whole("thecourt", "court"));
    }

    #[test]
    fn both_the_tmdb_and_the_tamilmv_spelling_are_searchable() {
        let names = names_for(
            "Sathyavan Savithiri (2026) UHD",
            "Sathyavan Savithri (2026) TRUE WEB-DL",
        );

        assert!(contains_whole(&names, "sathyavan savithri"));
        assert!(contains_whole(&names, "sathyavan savithiri"));
    }
}
