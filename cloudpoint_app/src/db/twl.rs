use crate::{
    app::{RefreshProgress, UiMsg},
    config::AppPath,
    db::TitleDetails,
};
use anyhow::Result;
use cloudpoint_lib::db::Persist;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, mpsc::Sender},
};

#[derive(Serialize, Deserialize, Default)]
pub struct TwlDb(HashMap<String, TwlTitle>, BTreeSet<u64>);

mod migrate;

impl Persist for TwlDb {
    fn path() -> std::path::PathBuf {
        AppPath::Db.join("twl.db")
    }
}

impl TwlDb {
    pub fn new(ui_tx: &Sender<UiMsg>) -> Result<Self> {
        log::debug!("building new twl db");

        let mut twl_db = Self::default();
        twl_db.refresh(ui_tx);

        Ok(twl_db)
    }

    pub fn refresh(&mut self, ui_tx: &Sender<UiMsg>) {
        log::debug!("refreshing twl db records");

        let Some(twl) = &*SD_TWL else {
            log::debug!("no twl items to process");
            return;
        };

        let mut refresh_progress = RefreshProgress::new(ui_tx.clone());
        let total = SD_TWL.and_then(|r| Some(r.len())).unwrap_or_default();

        for (i, (stem, (bin, saves))) in twl.iter().enumerate() {
            match self.handle_twl(stem, bin, saves) {
                Ok(_) => log::info!("processed {stem}"),
                Err(e) => match self.0.remove(stem) {
                    Some(_) => {
                        log::warn!("could not process {stem}, was removed: {e}")
                    }
                    None => {
                        log::warn!("could not process {stem}, was not added: {e}")
                    }
                },
            }

            refresh_progress
                .message("Refreshing twl files")
                .progress((i + 1) * 100 / total)
                .send();
        }

        self.0.retain(|k, _| twl.contains_key(k));
        // self.1 = SD_TWL_FILES_SET.clone();
    }

    fn handle_twl(&mut self, stem: &str, bin: &PathBuf, saves: &[PathBuf]) -> Result<()> {
        log::debug!("processing {stem}");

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

        match self.0.get_mut(&title_id) {
            Some(title) => {
                title.savedata_sync_item = savedata_sync_item;
                title.extdata_sync_item = extdata_sync_item;
            }
            None => {
                let UniversalSmdh {
                    title_short,
                    title_publisher,
                } = universal_smdh(title_id)?;

                let title = TitleDetails {
                    title_id,
                    product_code,
                    title_short,
                    title_publisher,
                    savedata_sync_item,
                    extdata_sync_item,
                };

                self.0.insert(title_id, title);
            }
        }

        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
pub struct TwlTitle {
    pub title_id: u64,
    pub product_code: String,
    pub title_short: String,
    pub bin: PathBuf,
    pub saves: Vec<PathBuf>,
}

const SAV_PATH: &str = "sdmc:/nds/roms/sav";
const BIN_PATH: &str = "sdmc:/nds/roms";

pub static SD_TWL: LazyLock<Option<HashMap<String, (PathBuf, Vec<PathBuf>)>>> =
    LazyLock::new(|| {
        log::info!("building cached list of twl titles on SD");

        let mut saves = HashMap::<_, Vec<_>>::new();

        for p in dir_ext_search(Path::new(SAV_PATH), &["sav", "pub", "prv"])? {
            let stem = p.file_stem()?.to_str()?.to_owned();
            saves.entry(stem).or_default().push(p);
        }

        if saves.is_empty() {
            log::info!("no saves found, will not attempt bin listing");
            return None;
        }

        let mut twl = HashMap::new();

        for p in dir_ext_search(Path::new(BIN_PATH), &["nds", "dsi"])? {
            let stem = p.file_stem()?.to_str()?;

            if let Some((k, v)) = saves.remove_entry(stem) {
                twl.insert(k, (p, v));
            }
        }

        Some(twl)
    });

fn dir_ext_search(dir: &Path, exts: &[&str]) -> Option<impl Iterator<Item = PathBuf>> {
    Some(
        fs::read_dir(dir)
            .ok()?
            .flatten()
            .filter_map(|f| f.file_type().is_ok_and(|t| t.is_file()).then(|| f.path()))
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| exts.iter().any(|s| e.eq_ignore_ascii_case(s)))
            }),
    )
}
