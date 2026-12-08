use super::TwlDb as TwlDbV0;
use cloudpoint_lib::db::{Migrate, MigrateRoot};

impl Migrate for TwlDbV0 {
    const VERSION_ID: u16 = 0;

    type Previous = MigrateRoot;

    fn migrate(_prev: Self::Previous) -> anyhow::Result<Self> {
        unreachable!()
    }
}
