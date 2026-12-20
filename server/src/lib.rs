#[cfg(target_family = "wasm")]
extern crate kroma_sqlite_guest as rusqlite;

use kroma::prelude::*;
use kroma::Host;

mod contract;
mod engine;
mod names;
mod refresh;
mod site;
mod store;
mod tamilmv;
mod tmdb;

const SCHEMA: kroma::db::Migrations = kroma::migrations!();
const REFRESH_JOB: &str = "tamilmv.refresh";

pub struct TamilmvModule;

impl Module for TamilmvModule {
    fn routes(&self) -> Routes {
        routes![]
    }

    fn points(&self) -> Router {
        contract::engine::provide(engine::TamilmvEngine)
    }

    fn jobs(&self) -> Jobs {
        Jobs::new()
            .category("tamilmv")
            .cron(REFRESH_JOB, "17 * * * *", refresh_job)
    }

    fn migrations(&self) -> &'static str {
        SCHEMA.baseline
    }

    fn steps(&self) -> &'static [kroma::db::Step] {
        SCHEMA.steps
    }
}

async fn refresh_job(ctx: Ctx) -> kroma::Result {
    let host = Host::from(ctx);
    kroma::blocking(move || refresh::run(&host).map(|_| ())).await
}
