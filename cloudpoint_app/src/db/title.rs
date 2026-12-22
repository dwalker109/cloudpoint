use crate::{
    app::{RefreshProgress, UiMsg},
    config::AppPath,
    ctr_fs::smdh,
    title::{
        ctr::{
            SD_CTR_TITLES, infer_extdata_sync_item_for_title, lookup_extdata_sync_item_for_title,
            lookup_gba_sync_item_for_title, lookup_savedata_sync_item_for_title,
        },
        twl::TwlService,
    },
};
use anyhow::{Result, bail};
use cloudpoint_lib::{
    ctr::SmdhLanguage,
    db::Persist,
    sync::{SyncItem, SyncItemStatus, SyncState},
    utils::ellipsis,
};
use itertools::Itertools;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf, sync::mpsc::Sender};

mod migrate;

#[derive(Serialize, Deserialize, Default)]
pub struct TitleDb(HashMap<u64, TitleDetails>);

impl Persist for TitleDb {
    fn path() -> PathBuf {
        AppPath::Db.join("title.db")
    }
}

impl TitleDb {
    pub fn new(ui_tx: &Sender<UiMsg>) -> Result<Self> {
        log::debug!("building new title db");

        let mut title_db = Self::default();
        title_db.refresh(ui_tx);

        Ok(title_db)
    }

    pub fn refresh(&mut self, ui_tx: &Sender<UiMsg>) {
        self.refresh_ctr(ui_tx);
        self.refresh_twl(ui_tx);
    }

    fn refresh_ctr(&mut self, ui_tx: &Sender<UiMsg>) {
        log::debug!("refreshing ctr title db records");

        let mut refresh_progress = RefreshProgress::new(ui_tx.clone());
        let total = SD_CTR_TITLES.len();

        for (i, title_id) in SD_CTR_TITLES.keys().enumerate() {
            match self.handle_ctr_title(*title_id) {
                Ok(_) => log::info!("processed {title_id:016X}"),
                Err(e) => match self.0.remove(&title_id) {
                    Some(_) => {
                        log::warn!("could not process {title_id:016X}, was removed: {e}")
                    }
                    None => {
                        log::warn!("could not process {title_id:016X}, was not added: {e}")
                    }
                },
            }

            refresh_progress
                .message("Refreshing CTR titles")
                .progress((i + 1) * 100 / total)
                .send();
        }

        self.0.retain(|k, _| SD_CTR_TITLES.contains_key(k));
    }

    fn handle_ctr_title(&mut self, title_id: u64) -> Result<()> {
        log::debug!("processing {title_id:016X}");

        let (title_id, product_code) = match SD_CTR_TITLES.get(&title_id) {
            Some(title) => (title.title_id, title.product_code.clone()),
            None => bail!("cannot find title {title_id:016X}"),
        };

        let savedata_sync_item = lookup_savedata_sync_item_for_title(title_id)
            .or_else(|| lookup_gba_sync_item_for_title(title_id));

        let extdata_sync_item = lookup_extdata_sync_item_for_title(title_id)
            .or_else(|| infer_extdata_sync_item_for_title(title_id));

        if let (None, None) = (savedata_sync_item, extdata_sync_item) {
            bail!("no savedata/gba savedata/extdata for title {title_id:016X}")
        };

        let sync_items = [savedata_sync_item, extdata_sync_item]
            .into_iter()
            .flatten()
            .collect();

        match self.0.get_mut(&title_id) {
            Some(title) => title.sync_items = sync_items,
            None => {
                log::debug!("looking up CTR smdh for {title_id:016X} via faked SyncItem");

                let fake_sync_item = SyncItem::Savedata(title_id);
                let smdh = smdh(fake_sync_item)?;

                let title = TitleDetails {
                    title_id,
                    product_code,
                    title_short: smdh.title_short(SmdhLanguage::English),
                    title_publisher: smdh.title_publisher(SmdhLanguage::English),
                    sync_items,
                };

                self.0.insert(title_id, title);
            }
        }

        Ok(())
    }

    fn refresh_twl(&mut self, ui_tx: &Sender<UiMsg>) {
        log::debug!("refreshing twl title db records");

        let mut refresh_progress = RefreshProgress::new(ui_tx.clone());
        let total = TwlService::titles().len();

        for (i, title_id) in TwlService::titles().keys().enumerate() {
            match self.handle_twl_title(*title_id) {
                Ok(_) => log::info!("processed {title_id:016X}"),
                Err(e) => match self.0.remove(&title_id) {
                    Some(_) => {
                        log::warn!("could not process {title_id:016X}, was removed: {e}")
                    }
                    None => {
                        log::warn!("could not process {title_id:016X}, was not added: {e}")
                    }
                },
            }

            refresh_progress
                .message("Refreshing TWL titles")
                .progress((i + 1) * 100 / total)
                .send();
        }

        self.0.retain(|k, _| TwlService::titles().contains_key(k));
    }

    fn handle_twl_title(&mut self, title_id: u64) -> Result<()> {
        log::debug!("processing {title_id:016X}");

        let titles_list = TwlService::titles();

        let (title_id, title) = match titles_list.get(&title_id) {
            Some(title) => (title.title_id, title),
            None => bail!("cannot find title {title_id:016X}"),
        };

        if title.saves.is_empty() {
            bail!("no savedata for title {title_id:016X}")
            //TODO! Check they exist? Unsure.
        };

        if !self.0.contains_key(&title_id) {
            log::debug!("adding header extracted TWL data for {title_id:016X}");

            let title = TitleDetails {
                title_id,
                product_code: title.product_code.clone(),
                title_short: title.title_short.clone(),
                title_publisher: "N/A".to_string(),
                sync_items: vec![SyncItem::Nds(title_id)],
            };

            self.0.insert(title_id, title);
        }

        Ok(())
    }

    pub fn titles(&self) -> impl Iterator<Item = &TitleDetails> {
        self.0.values()
    }

    pub fn titles_qty(&self) -> usize {
        self.0.len()
    }

    pub fn titles_sorted_vec(&self) -> Vec<TitleDetails> {
        self.0
            .values()
            .sorted_by_key(|t| t.title_short.to_lowercase())
            .cloned()
            .collect()
    }

    pub fn sync_state_label(&self, sync_state: &SyncState) -> String {
        let (mut t, mut p) = (Vec::new(), Vec::new());

        for title in self
            .0
            .values()
            .filter(|t| sync_state.via_title_ids.contains(&t.title_id))
        {
            t.push(title.title_short.clone());
            p.push(title.title_publisher.clone());
        }

        ellipsis(&format!("{} ({})", t.join("/"), p.join("/")), 35)
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct TitleDetails {
    pub title_id: u64,
    pub product_code: String,
    pub title_short: String,
    pub title_publisher: String,
    pub sync_items: Vec<SyncItem>,
}

impl TitleDetails {
    pub fn sync_items_summary(&self, states: &HashMap<SyncItem, SyncState>) -> String {
        let (enabled, disabled): (Vec<&SyncItem>, Vec<&SyncItem>) =
            self.sync_items.iter().partition(|sync_item| {
                match Self::sync_item_status(sync_item, states) {
                    SyncItemStatus::Enabled => true,
                    _ => false,
                }
            });

        itertools::chain(
            enabled.iter().map(|s| s.kind_label().to_string()),
            disabled
                .iter()
                .map(|s| format!("{} (no auto sync)", s.kind_label())),
        )
        .sorted()
        .join(", ")
    }

    fn sync_item_status(
        sync_item: &SyncItem,
        states: &HashMap<SyncItem, SyncState>,
    ) -> SyncItemStatus {
        match states.get(sync_item) {
            Some(s) => match s.auto_enabled {
                true => SyncItemStatus::Enabled,
                false => SyncItemStatus::Disabled,
            },
            None => SyncItemStatus::Unavailable,
        }
    }
}
