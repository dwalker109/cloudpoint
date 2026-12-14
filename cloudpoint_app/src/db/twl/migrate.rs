use super::TwlDb;
use cloudpoint_lib::db::{Migrate, MigrateRoot};

impl Migrate for TwlDb {
    const VERSION_ID: u16 = 0;

    type Previous = MigrateRoot;

    fn migrate(_prev: Self::Previous) -> anyhow::Result<Self> {
        unreachable!()
    }
}
