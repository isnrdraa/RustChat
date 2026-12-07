mod tray;
mod ui;
mod webview;

use crate::CliOptions;
use gio::prelude::*;
use gtk::prelude::*;
use std::process::ExitCode;

const APP_ID: &str = "id.rustchat.App";

pub fn run(opts: CliOptions, program_arg: &str) -> ExitCode {
    if opts.disable_dmabuf {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }

    let app = gtk::Application::new(Some(APP_ID), gio::ApplicationFlags::FLAGS_NONE);
    let initial_profile = opts.initial_profile;
    let initial_language = opts.initial_language;
    let enable_devtools = opts.enable_devtools;
    let enable_tray = opts.enable_tray;
    let start_minimized = opts.start_minimized;

    app.connect_activate(move |app| {
        if let Some(win) = app.windows().into_iter().next() {
            win.show();
            win.present();
            return;
        }
        let (win, tray_active) = ui::build_ui(
            app,
            initial_profile.clone(),
            initial_language,
            enable_devtools,
            enable_tray,
        );
        win.show_all();
        if start_minimized && tray_active {
            win.hide();
        }
    });

    let code = app.run_with_args(&[program_arg]);
    if code == glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
