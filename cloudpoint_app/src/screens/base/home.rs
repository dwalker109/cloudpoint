use super::*;
use crate::{
    app::TaskMsg,
    config::{APP_VER, USER_KEY},
};
use cloudpoint_lib::{preflight::Connect, utils::basic_singularise};
use std::sync::mpsc::Sender;

pub struct HomeScreen {
    task_tx: Sender<TaskMsg>,
    status_text: String,
    connect: Connect,
}

impl HomeScreen {
    pub fn new(task_tx: Sender<TaskMsg>) -> Self {
        Self {
            task_tx,
            status_text: "0 items enabled across 0 titles".into(),
            connect: Connect::default(),
        }
    }
}

impl BaseScreen for HomeScreen {
    fn id(&self) -> ScreenId {
        ScreenId::Home
    }
}

impl Screen for HomeScreen {
    fn draw_upper(&self, ctx: &DrawContext) {
        super::shared::header(ctx, self.id());

        ctx.text_centered(0.0, 100.0, TOP_W, 1.0, ACCENT, "Ready");
        ctx.text_centered(0.0, 140.0, TOP_W, 0.7, BLACK, &self.status_text);
        if let Some(app_update) = &self.connect.app_update {
            ctx.text(
                10.0,
                TOP_H - 35.0,
                0.4,
                ATTENTION,
                &format!("{} available", app_update.version),
            );
        }
        if self.connect.srv_update.is_some() {
            ctx.text(
                280.0,
                TOP_H - 35.0,
                0.4,
                ATTENTION,
                "Server update available",
            );
        }
        ctx.text(10.0, TOP_H - 20.0, 0.4, ACCENT_TRANS, &APP_VER.to_string());
        ctx.text(
            315.0,
            TOP_H - 20.0,
            0.4,
            ACCENT_TRANS,
            &format!("User {}", &USER_KEY.to_string()[..8]),
        );
    }

    fn draw_lower(&self, ctx: &DrawContext) {
        ctx.rect(0.0, 0.0, BOT_W, BOT_H, ACCENT);
        ctx.text_centered(0.0, 90.0, BOT_W, 0.9, WHITE, "\u{E000} Auto sync");
        ctx.text_centered(0.0, 130.0, BOT_W, 0.9, WHITE, "\u{E002} Refresh");
    }

    fn handle_msg(&mut self, msg: &UiMsg) -> ScreenCommand {
        match msg {
            UiMsg::Ready {
                qty_auto,
                titles,
                connect,
                ..
            } => {
                self.status_text = format!(
                    "{qty_auto} {i} enabled across {n} titles",
                    i = basic_singularise("items", *qty_auto),
                    n = titles.len()
                );
                self.connect = connect.clone();
            }
            _ => {}
        }

        ScreenCommand::Noop
    }

    fn handle_input(&mut self, keys_down: &KeyPad, _keys_held: &KeyPad) -> ScreenCommand {
        if keys_down.contains(KeyPad::A) {
            self.task_tx.send(TaskMsg::SyncAuto).ok();
            return ScreenCommand::OpenModal(Box::new(SyncModalScreen::new()));
        } else if keys_down.contains(KeyPad::X) {
            self.task_tx.send(TaskMsg::Refresh).ok();
        } else if keys_down.contains(KeyPad::L) {
            return ScreenCommand::SwitchTo(ScreenId::Titles);
        } else if keys_down.contains(KeyPad::R) {
            return ScreenCommand::SwitchTo(ScreenId::Link);
        }

        ScreenCommand::Noop
    }
}
