use kroma::db::Pool;
use kroma::Result;

use crate::store;

const DEFAULT: &str = "https://www.1tamilmv.de";
const KEY: &str = "site";

pub fn current(pool: &Pool) -> Result<String> {
    Ok(store::setting(pool, KEY)?.unwrap_or_else(|| DEFAULT.to_owned()))
}

pub fn chosen(pool: &Pool, typed: &str) -> Result<String> {
    let site = address(typed)?;
    if current(pool)? != site {
        store::set_setting(pool, KEY, &site)?;
    }
    Ok(site)
}

fn address(typed: &str) -> Result<String> {
    let site = typed.trim().trim_end_matches('/');
    if site.is_empty() {
        return Ok(DEFAULT.to_owned());
    }
    if !site.starts_with("https://") && !site.starts_with("http://") {
        return Err(kroma::anyhow::anyhow!(
            "the TamilMV address must start with https:// or http://"
        )
        .into());
    }
    Ok(site.to_owned())
}

#[cfg(test)]
mod tests {
    use super::{chosen, current, DEFAULT};

    fn pool() -> kroma::db::testing::TempPool {
        let pool = kroma::db::testing::temp_pool("tamilmv-site");
        pool.get()
            .unwrap()
            .execute_batch(include_str!("../../migrations/0002_settings.sql"))
            .unwrap();
        pool
    }

    #[test]
    fn a_typed_address_is_kept_for_the_refresh_without_its_trailing_slash() {
        let pool = pool();

        let site = chosen(&pool, " https://www.1tamilmv.fi/ ").unwrap();

        assert_eq!(site, "https://www.1tamilmv.fi");
        assert_eq!(current(&pool).unwrap(), "https://www.1tamilmv.fi");
    }

    #[test]
    fn an_empty_address_returns_to_the_default() {
        let pool = pool();
        chosen(&pool, "https://www.1tamilmv.fi").unwrap();

        let site = chosen(&pool, "").unwrap();

        assert_eq!(site, DEFAULT);
        assert_eq!(current(&pool).unwrap(), DEFAULT);
    }

    #[test]
    fn an_address_without_a_scheme_is_refused_and_changes_nothing() {
        let pool = pool();

        let refused = chosen(&pool, "1tamilmv.fi");

        assert!(refused.is_err());
        assert_eq!(current(&pool).unwrap(), DEFAULT);
    }
}
