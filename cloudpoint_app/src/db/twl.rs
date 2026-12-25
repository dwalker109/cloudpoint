use crate::{
    app::{RefreshProgress, UiMsg},
    config::AppPath,
    title::{TitleFamily, twl::SD_TWL_FILES},
};
use anyhow::Result;
use cloudpoint_lib::db::Persist;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufReader, Read},
    path::PathBuf,
    sync::mpsc::Sender,
};

#[derive(Serialize, Deserialize, Default)]
pub struct TwlDb(HashMap<PathBuf, TwlTitle>);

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

        for (i, (bin, saves)) in SD_TWL_FILES.iter().enumerate() {
            match self.handle_twl(bin, saves) {
                Ok(_) => log::info!("processed {}", bin.display()),
                Err(e) => match self.0.remove(bin) {
                    Some(_) => {
                        log::warn!("could not process {}, was removed: {e}", bin.display())
                    }
                    None => {
                        log::warn!("could not process {}, was not added: {e}", bin.display())
                    }
                },
            }

            refresh_progress
                .message("Refreshing twl files")
                .progress((i + 1) * 100 / total)
                .send();
        }

        self.0.retain(|k, _| SD_TWL_FILES.contains_key(k));
    }

    fn handle_twl(&mut self, bin: &PathBuf, saves: &[PathBuf]) -> Result<()> {
        log::debug!("processing {}", bin.display());

        let mut bin_reader = BufReader::with_capacity(16, File::open(bin)?);
        let mut title_short: [u8; 12] = [0; 12];
        let mut product_code: [u8; 4] = [0; 4];
        bin_reader.read_exact(&mut title_short)?;
        bin_reader.read_exact(&mut product_code)?;

        match self.0.get_mut(bin) {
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

                self.0.insert(bin.to_owned(), title);
            }
        }

        Ok(())
    }

    pub fn values(&self) -> impl Iterator<Item = &TwlTitle> {
        self.0.values()
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct TwlTitle {
    pub title_id: u64,
    pub product_code: String,
    pub title_short: String,
    pub bin: PathBuf,
    pub saves: Vec<PathBuf>,
}
