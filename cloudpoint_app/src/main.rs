#![feature(oneshot_channel)]
#![feature(io_const_error)]
#![feature(int_from_ascii)]

mod app;
mod app_logger;
mod cfgi;
mod cfgu;
mod config;
mod ctr_fs;
mod db;
mod gfx;
mod link;
mod ndmu;
mod net;
mod nwm;
mod pxi;
mod screens;
mod setup;
mod title;

fn main() -> anyhow::Result<()> {
    ctru::set_panic_hook(false);

    let _logger = app_logger::AppLogger::new()?;
    let _new_mode = cfgu::NewMode::new()?;
    let _wlan = nwm::ForceWlan::new()?;
    let _sdmc = setup::sdmc()?;
    let _ctr_svc = setup::ambient_ctr_services()?;

    app::App::run()?;

    Ok(())
}
