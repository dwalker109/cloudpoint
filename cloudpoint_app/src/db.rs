use crate::app::{OpenModalMsg, UiMsg};
use anyhow::Result;
use cloudpoint_lib::db::Persist;
pub use install_history::{InstallHistoryDb, InstallStatus};
pub use state::StateDb;
use std::sync::mpsc::Sender;
pub use {
    title::{TitleDb, TitleDetails},
    twl::TwlDb,
};

mod install_history;
mod state;
mod title;
mod twl;

pub fn load(
    ui_tx: &Sender<UiMsg>,
    modal_tx: &Sender<OpenModalMsg>,
) -> Result<(TitleDb, TwlDb, StateDb, InstallHistoryDb)> {
    #[derive(PartialEq)]
    enum LoadResult {
        Ok,
        Refreshed,
        New,
    }

    let (title_db, title_db_load) = match TitleDb::open() {
        Ok(mut db) => {
            if db.is_stale() {
                modal_tx.send(OpenModalMsg::Refresh).ok();

                db.refresh(ui_tx);
                db.commit()?;

                ui_tx.send(UiMsg::RefreshDone).ok();

                (db, LoadResult::Refreshed)
            } else {
                (db, LoadResult::Ok)
            }
        }
        Err(e) => {
            log::info!("could not load title db: {e}");

            let mut db = TitleDb::new(ui_tx)?;
            db.commit()?;

            (db, LoadResult::New)
        }
    };

    let (twl_db, twl_db_load) = match TwlDb::open() {
        Ok(mut db) => {
            if db.is_stale() {
                modal_tx.send(OpenModalMsg::Refresh).ok();

                db.refresh(ui_tx);
                db.commit()?;

                ui_tx.send(UiMsg::RefreshDone).ok();

                (db, LoadResult::Refreshed)
            } else {
                (db, LoadResult::Ok)
            }
        }
        Err(e) => {
            log::info!("could not load twl db: {e}");

            let mut db = TwlDb::new(ui_tx)?;
            db.commit()?;

            (db, LoadResult::New)
        }
    };

    let (mut state_db, state_db_load) = match StateDb::open() {
        Ok(db) => (db, LoadResult::Ok),
        Err(e) => {
            log::info!("could not load state db: {e}");

            let mut db = StateDb::new(&title_db, &twl_db, ui_tx)?;
            db.commit()?;

            (db, LoadResult::New)
        }
    };

    let (install_history_db, _install_history_db_load) = match InstallHistoryDb::open() {
        Ok(db) => (db, LoadResult::Ok),
        Err(e) => {
            log::info!("could not load install history db: {e}");

            let mut db = InstallHistoryDb::new()?;
            db.commit()?;

            (db, LoadResult::New)
        }
    };

    if state_db_load != LoadResult::New
        && (title_db_load != LoadResult::Ok || twl_db_load != LoadResult::Ok)
    {
        modal_tx.send(OpenModalMsg::Refresh).ok();

        state_db.refresh(true, &title_db, &twl_db, ui_tx);
        state_db.commit()?;

        ui_tx.send(UiMsg::RefreshDone).ok();
    }

    Ok((title_db, twl_db, state_db, install_history_db))
}
