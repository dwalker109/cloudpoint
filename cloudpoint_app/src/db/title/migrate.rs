use super::TitleDb;
use super::TitleDetails;
use cloudpoint_lib::{
    db::{Migrate, MigrateRoot},
    sync::SyncItem,
};
use serde::Deserialize;
use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
};

impl Migrate for TitleDb {
    const VERSION_ID: u16 = 2;

    type Previous = TitleDbV1;

    fn migrate(prev: Self::Previous) -> anyhow::Result<Self> {
        let TitleDbV1(items, installed) = prev;

        let updated_items = items
            .into_iter()
            .map(|(k, v)| {
                let TitleDetailsV0 {
                    title_id,
                    product_code,
                    title_short,
                    title_publisher,
                    savedata_sync_item,
                    extdata_sync_item,
                } = v;

                (
                    k,
                    TitleDetails {
                        title_id,
                        product_code,
                        title_short,
                        title_publisher,
                        sync_items: [savedata_sync_item, extdata_sync_item]
                            .into_iter()
                            .flatten()
                            .collect(),
                    },
                )
            })
            .collect();

        Ok(Self(updated_items, installed))
    }
}

#[derive(Deserialize)]
pub struct TitleDbV1(HashMap<u64, TitleDetailsV0>, BTreeSet<u64>);

impl Migrate for TitleDbV1 {
    const VERSION_ID: u16 = 1;

    type Previous = TitleDbV0;

    fn migrate(prev: Self::Previous) -> anyhow::Result<Self> {
        let TitleDbV0(_path, items, installed) = prev;

        Ok(Self(items, installed))
    }
}

#[derive(Deserialize)]
pub struct TitleDbV0(
    #[serde(skip)] PathBuf,
    HashMap<u64, TitleDetailsV0>,
    BTreeSet<u64>,
);

#[derive(Deserialize)]
pub struct TitleDetailsV0 {
    pub title_id: u64,
    pub product_code: String,
    pub title_short: String,
    pub title_publisher: String,
    pub savedata_sync_item: Option<SyncItem>,
    pub extdata_sync_item: Option<SyncItem>,
}

impl Migrate for TitleDbV0 {
    const VERSION_ID: u16 = 0;

    type Previous = MigrateRoot;

    fn migrate(_prev: Self::Previous) -> anyhow::Result<Self> {
        unreachable!()
    }
}
