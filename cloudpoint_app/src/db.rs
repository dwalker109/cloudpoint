use crate::{
    app::{OpenModalMsg, UiMsg},
    title::twl::TwlService,
};
use anyhow::Result;
use cloudpoint_lib::db::Persist;
pub use install_history::{InstallHistoryDb, InstallStatus};
pub use state::StateDb;
use std::sync::mpsc::Sender;
pub use {
    title::{TitleDb, TitleDetails},
    twl::{TwlDb, TwlTitle},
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
        Existing,
        Refreshed,
        New,
    }

    let (mut install_history_db, _install_history_db_load) = match InstallHistoryDb::open() {
        Ok(db) => (db, LoadResult::Existing),
        Err(e) => {
            log::info!("could not load install history db: {e}");

            let mut db = InstallHistoryDb::new()?;
            db.commit()?;

            (db, LoadResult::New)
        }
    };

    let (twl_db, twl_db_load) = match TwlDb::open() {
        Ok(mut twl_db) => {
            if install_history_db.twl_stale() {
                modal_tx.send(OpenModalMsg::Refresh).ok();

                twl_db.refresh(ui_tx);
                twl_db.commit()?;

                install_history_db.touch_twl();
                install_history_db.commit()?;

                ui_tx.send(UiMsg::RefreshDone).ok();

                (twl_db, LoadResult::Refreshed)
            } else {
                (twl_db, LoadResult::Existing)
            }
        }
        Err(e) => {
            log::info!("could not load twl db: {e}");

            modal_tx.send(OpenModalMsg::Refresh).ok();

            let mut db = TwlDb::new(ui_tx)?;
            db.commit()?;

            install_history_db.touch_twl();
            install_history_db.commit()?;

            ui_tx.send(UiMsg::RefreshDone).ok();

            (db, LoadResult::New)
        }
    };

    TwlService::init(&twl_db);

    let (title_db, title_db_load) = match TitleDb::open() {
        Ok(mut title_db) => {
            if install_history_db.ctr_stale() {
                modal_tx.send(OpenModalMsg::Refresh).ok();

                title_db.refresh(ui_tx);
                title_db.commit()?;

                install_history_db.touch_ctr();
                install_history_db.commit()?;

                ui_tx.send(UiMsg::RefreshDone).ok();

                (title_db, LoadResult::Refreshed)
            } else {
                (title_db, LoadResult::Existing)
            }
        }
        Err(e) => {
            log::info!("could not load title db: {e}");

            modal_tx.send(OpenModalMsg::Refresh).ok();

            let mut db = TitleDb::new(ui_tx)?;
            db.commit()?;

            install_history_db.touch_ctr();
            install_history_db.commit()?;

            ui_tx.send(UiMsg::RefreshDone).ok();

            (db, LoadResult::New)
        }
    };

    let (mut state_db, state_db_load) = match StateDb::open() {
        Ok(db) => (db, LoadResult::Existing),
        Err(e) => {
            log::info!("could not load state db: {e}");

            let mut db = StateDb::new(&title_db, ui_tx)?;
            db.commit()?;

            (db, LoadResult::New)
        }
    };

    if state_db_load != LoadResult::New
        && (title_db_load != LoadResult::Existing || twl_db_load != LoadResult::Existing)
    {
        modal_tx.send(OpenModalMsg::Refresh).ok();

        state_db.refresh(true, &title_db, ui_tx);
        state_db.commit()?;

        ui_tx.send(UiMsg::RefreshDone).ok();
    }

    Ok((title_db, twl_db, state_db, install_history_db))
}
