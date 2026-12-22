use crate::db::{TwlDb, TwlTitle};
use std::{
    collections::{BTreeSet, HashMap},
    fs::read_dir,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, RwLock},
};

const SAV_PATH: &str = "sdmc:/roms/nds/saves";
const BIN_PATH: &str = "sdmc:/roms/nds";

pub static SD_TWL_FILES: LazyLock<HashMap<String, (PathBuf, Vec<PathBuf>)>> = LazyLock::new(|| {
    log::info!("building cached list of twl titles on SD");

    let locate = || {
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
    };

    locate().unwrap_or_default()
});

fn dir_ext_search(dir: &Path, exts: &[&str]) -> Option<impl Iterator<Item = PathBuf>> {
    Some(
        read_dir(dir)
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

static TWL_SERVICE_DATA: LazyLock<RwLock<Arc<HashMap<u64, TwlTitle>>>> =
    LazyLock::new(|| RwLock::new(Arc::new(HashMap::new())));

pub struct TwlService;

impl TwlService {
    const LOCK_MSG: &'static str = "should lock TWL_TITLE_SVC";

    pub fn init(twl_db: &TwlDb) {
        *TWL_SERVICE_DATA.write().expect(Self::LOCK_MSG) =
            Arc::new(twl_db.values().map(|t| (t.title_id, t.clone())).collect());
    }

    pub fn titles() -> Arc<HashMap<u64, TwlTitle>> {
        Arc::clone(&*TWL_SERVICE_DATA.read().expect(Self::LOCK_MSG))
    }
}
