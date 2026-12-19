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
    let mut require_state_db_refresh = false;

    let title_db = match TitleDb::open() {
        Ok(mut db) => {
            if db.is_stale() {
                modal_tx.send(OpenModalMsg::Refresh).ok();

                db.refresh(ui_tx);
                db.commit()?;
                require_state_db_refresh = true;

                ui_tx.send(UiMsg::RefreshDone).ok();
            }

            db
        }
        Err(e) => {
            log::info!("could not load title db: {e}");

            let mut db = TitleDb::new(ui_tx)?;
            db.commit()?;
            require_state_db_refresh = true;

            db
        }
    };

    let twl_db = match TwlDb::open() {
        Ok(mut db) => {
            if db.is_stale() {
                modal_tx.send(OpenModalMsg::Refresh).ok();

                db.refresh(ui_tx);
                db.commit()?;
                require_state_db_refresh = true;

                ui_tx.send(UiMsg::RefreshDone).ok();
            }

            db
        }
        Err(e) => {
            log::info!("could not load twl db: {e}");

            let mut db = TwlDb::new(ui_tx)?;
            db.commit()?;
            require_state_db_refresh = true;

            db
        }
    };

    let mut state_db = match StateDb::open() {
        Ok(db) => db,
        Err(e) => {
            log::info!("could not load state db: {e}");

            let mut db = StateDb::new(&title_db, &twl_db, ui_tx)?;
            db.commit()?;
            require_state_db_refresh = false;

            db
        }
    };

    let install_history_db = match InstallHistoryDb::open() {
        Ok(db) => db,
        Err(e) => {
            log::info!("could not load install history db: {e}");

            let mut db = InstallHistoryDb::new()?;
            db.commit()?;

            db
        }
    };

    if require_state_db_refresh {
        modal_tx.send(OpenModalMsg::Refresh).ok();

        state_db.refresh(true, &title_db, &twl_db, ui_tx);
        state_db.commit()?;

        ui_tx.send(UiMsg::RefreshDone).ok();
    }

    Ok((title_db, twl_db, state_db, install_history_db))
}
