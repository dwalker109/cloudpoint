use crate::{
    config::AppPath,
    title::{
        ctr::{SD_CTR_TITLES, get_installed_at_for_title},
        twl::SD_TWL_FILES,
    },
};
use anyhow::Result;
use cloudpoint_lib::{db::Persist, sync::SyncItem};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
};

mod migrate;

#[derive(Serialize, Deserialize, Default)]
pub struct InstallHistoryDb {
    ctr_title_tmd_mtimes: HashMap<(u64, SyncItem), Option<u64>>,
    ctr_title_set: BTreeSet<u64>,
    twl_bin_set: BTreeSet<PathBuf>,
}

impl Persist for InstallHistoryDb {
    fn path() -> PathBuf {
        AppPath::Db.join("install_history.db")
    }
}

impl InstallHistoryDb {
    pub fn new() -> Result<Self> {
        log::debug!("building install history db");

        Ok(Self::default())
    }

    pub fn check_tmd(&self, title_id: u64, sync_item: SyncItem) -> InstallStatus {
        let latest_mtime = &get_installed_at_for_title(title_id);
        let cached_mtime = self.ctr_title_tmd_mtimes.get(&(title_id, sync_item));

        log::debug!("latest_mtime is {:?}", latest_mtime);
        log::debug!("cached_mtime is {:?}", cached_mtime);

        match cached_mtime {
            Some(cached) if cached == latest_mtime => InstallStatus::Unchanged,
            _ => InstallStatus::Updated,
        }
    }

    pub fn touch_tmd(&mut self, title_id: u64, sync_item: SyncItem) {
        self.ctr_title_tmd_mtimes
            .insert((title_id, sync_item), get_installed_at_for_title(title_id));
    }

    pub fn ctr_stale(&self) -> bool {
        !self
            .ctr_title_set
            .iter()
            .eq(SD_CTR_TITLES.keys().collect::<BTreeSet<_>>())
    }

    pub fn touch_ctr(&mut self) {
        self.ctr_title_set = SD_CTR_TITLES.keys().copied().collect();
    }

    pub fn twl_stale(&self) -> bool {
        !self
            .twl_bin_set
            .iter()
            .eq(SD_TWL_FILES.keys().collect::<BTreeSet<_>>())
    }

    pub fn touch_twl(&mut self) {
        self.twl_bin_set = SD_TWL_FILES.keys().cloned().collect();
    }
}

pub enum InstallStatus {
    Unchanged,
    Updated,
}
