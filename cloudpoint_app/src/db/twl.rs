use crate::{
    app::{RefreshProgress, UiMsg},
    config::AppPath,
    title::TitleFamily,
};
use anyhow::Result;
use cloudpoint_lib::db::Persist;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap},
    fs::{self, File},
    io::{BufReader, Read},
    path::{Path, PathBuf},
    sync::{LazyLock, mpsc::Sender},
};

#[derive(Serialize, Deserialize, Default)]
pub struct TwlDb(HashMap<String, TwlTitle>, BTreeSet<String>);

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
        let total = twl.len();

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
        self.1 = SD_TWL_SET.clone();
    }

    fn handle_twl(&mut self, stem: &str, bin: &PathBuf, saves: &[PathBuf]) -> Result<()> {
        log::debug!("processing {stem}");

        let mut bin_reader = BufReader::with_capacity(16, File::open(bin)?);
        let mut title_short: [u8; 12] = [0; 12];
        let mut product_code: [u8; 4] = [0; 4];
        bin_reader.read_exact(&mut title_short)?;
        bin_reader.read_exact(&mut product_code)?;

        match self.0.get_mut(stem) {
            Some(title) => {
                title.saves = saves.to_vec();
            }
            None => {
                let title = TwlTitle {
                    title_id: TitleFamily::Ntr.apply(u32::from_be_bytes(product_code) as u64),
                    product_code: String::from_utf8(product_code.to_vec())?,
                    title_short: String::from_utf8(title_short.to_vec())?,
                    bin: bin.to_owned(),
                    saves: saves.to_vec(),
                };

                self.0.insert(stem.to_owned(), title);
            }
        }

        Ok(())
    }

    pub fn is_stale(&self) -> bool {
        self.1 != *SD_TWL_SET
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

const SAV_PATH: &str = "sdmc:/roms/nds/saves";
const BIN_PATH: &str = "sdmc:/roms/nds";

pub static SD_TWL: LazyLock<Option<HashMap<String, (PathBuf, Vec<PathBuf>)>>> =
    LazyLock::new(|| {
        log::info!("building cached list of twl titles on SD");

        let mut saves = HashMap::<_, Vec<_>>::new();

        for p in dir_ext_search(Path::new(SAV_PATH), &["sav", "pub", "prv"])? {
            let stem = p.file_stem()?.to_str()?.to_owned();
            saves.entry(stem).or_default().push(p);
        }

        let mut twl = HashMap::new();

        for p in dir_ext_search(Path::new(BIN_PATH), &["nds", "dsi"])? {
            let stem = p.file_stem()?.to_str()?;

            if let Some((k, v)) = saves.remove_entry(stem) {
                twl.insert(k, (p, v));
            }
        }

        log::info!("found {} twl titles in scope", twl.len());

        Some(twl)
    });

static SD_TWL_SET: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    SD_TWL
        .as_ref()
        .map(|twl| twl.keys().cloned().collect())
        .unwrap_or_default()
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
