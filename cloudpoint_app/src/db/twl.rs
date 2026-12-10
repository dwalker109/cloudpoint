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
pub struct TwlDb(HashMap<u64, TitleDetails>, BTreeSet<u64>);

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

        let mut refresh_progress = RefreshProgress::new(ui_tx.clone());
        let total = SD_TWL_FILES.len();

        for (i, title_id) in SD_TWL_FILES.keys().enumerate() {
            match self.handle_file(*title_id) {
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
                .message("Refreshing twl files")
                .progress((i + 1) * 100 / total)
                .send();
        }

        self.0.retain(|k, _| SD_TWL_FILES_SET.contains(k));
        self.1 = SD_TWL_FILES_SET.clone();
    }
}

pub struct TwlTitle {
    pub title_id: u64,
    pub product_code: String,
    pub title_short: String,
    pub savs: Vec<PathBuf>,
}

const SAV_PATH: &str = "sdmc:/nds/roms/sav";
const ROM_PATH: &str = "sdmc:/nds/roms";

pub static SD_TWL_SAVES: LazyLock<Option<HashMap<String, Vec<PathBuf>>>> = LazyLock::new(|| {
    log::info!("building cached list of twl saves on SD");

    let mut saves = HashMap::<_, Vec<_>>::new();

    for p in dir_ext_search(Path::new(SAV_PATH), &["sav", "pub", "prv"])? {
        let stem = p.file_stem()?.to_str()?.to_owned();
        saves.entry(stem).or_default().push(p);
    }

    Some(saves)
});

pub static SD_TWL_ROMS: LazyLock<Option<HashMap<String, PathBuf>>> = LazyLock::new(|| {
    log::info!("building cached list of twl roms on SD");

    let Some(saves) = &*SD_TWL_SAVES else {
        log::info!("no saves found, will not attempt rom listing");
        return None;
    };

    let mut roms = HashMap::new();

    for p in dir_ext_search(Path::new(ROM_PATH), &["nds", "dsi"])? {
        let stem = p.file_stem()?.to_str()?;
        if saves.contains_key(stem) {
            roms.insert(stem.to_owned(), p);
        }
    }

    Some(roms)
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
