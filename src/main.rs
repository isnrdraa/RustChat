mod config;
mod i18n;
mod tray;
mod ui;
mod webview;

use gio::prelude::*;
use gtk::prelude::*;
use i18n::Language;
use std::process;

const APP_ID: &str = "id.rustchat.App";
const VERSION: &str = env!("CARGO_PKG_VERSION");

struct CliOptions {
    initial_profile: Option<String>,
    initial_language: Option<Language>,
    enable_devtools: bool,
    disable_dmabuf: bool,
    enable_tray: bool,
}

fn default_cli_language() -> Language {
    config::AppConfig::load().resolved_language()
}

fn parse_cli(args: &[String]) -> CliOptions {
    let mut opts = CliOptions {
        initial_profile: None,
        initial_language: None,
        enable_devtools: false,
        disable_dmabuf: false,
        enable_tray: true,
    };
    let mut help_requested = false;

    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => help_requested = true,
            "-V" | "--version" => {
                println!("rustchat {VERSION}");
                process::exit(0);
            }
            "--devtools" => opts.enable_devtools = true,
            "--disable-dmabuf" => opts.disable_dmabuf = true,
            "--no-tray" => opts.enable_tray = false,
            "--profile" => {
                i += 1;
                if i >= args.len() {
                    let lang = opts.initial_language.unwrap_or_else(default_cli_language);
                    eprintln!("{}", lang.cli_missing_value("--profile"));
                    process::exit(2);
                }
                opts.initial_profile = Some(args[i].clone());
            }
            _ if arg.starts_with("--profile=") => {
                let value = arg.trim_start_matches("--profile=");
                if value.is_empty() {
                    let lang = opts.initial_language.unwrap_or_else(default_cli_language);
                    eprintln!("{}", lang.cli_missing_value("--profile="));
                    process::exit(2);
                }
                opts.initial_profile = Some(value.to_string());
            }
            "--lang" => {
                i += 1;
                if i >= args.len() {
                    let lang = opts.initial_language.unwrap_or_else(default_cli_language);
                    eprintln!("{}", lang.cli_missing_value("--lang"));
                    process::exit(2);
                }
                match Language::from_str_code(&args[i]) {
                    Some(parsed) => opts.initial_language = Some(parsed),
                    None => {
                        let lang = opts.initial_language.unwrap_or_else(default_cli_language);
                        eprintln!("{}", lang.cli_invalid_lang(&args[i]));
                        process::exit(2);
                    }
                }
            }
            _ if arg.starts_with("--lang=") => {
                let value = arg.trim_start_matches("--lang=");
                if value.is_empty() {
                    let lang = opts.initial_language.unwrap_or_else(default_cli_language);
                    eprintln!("{}", lang.cli_missing_value("--lang="));
                    process::exit(2);
                }
                match Language::from_str_code(value) {
                    Some(parsed) => opts.initial_language = Some(parsed),
                    None => {
                        let lang = opts.initial_language.unwrap_or_else(default_cli_language);
                        eprintln!("{}", lang.cli_invalid_lang(value));
                        process::exit(2);
                    }
                }
            }
            unknown => {
                let lang = opts.initial_language.unwrap_or_else(default_cli_language);
                eprintln!("{}", lang.cli_unknown_option(unknown));
                process::exit(2);
            }
        }
        i += 1;
    }

    if help_requested {
        let lang = opts.initial_language.unwrap_or_else(default_cli_language);
        println!(
            "{}",
            lang.cli_help(
                VERSION,
                &config::config_file_path(),
                &config::default_download_base_dir()
            )
        );
        process::exit(0);
    }

    opts
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let opts = parse_cli(&args);

    if opts.disable_dmabuf {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }

    let app = gtk::Application::new(Some(APP_ID), gio::ApplicationFlags::FLAGS_NONE);
    let initial_profile = opts.initial_profile;
    let initial_language = opts.initial_language;
    let enable_devtools = opts.enable_devtools;
    let enable_tray = opts.enable_tray;

    app.connect_activate(move |app| {
        if let Some(win) = app.windows().into_iter().next() {
            win.show();
            win.present();
            return;
        }
        let win = ui::build_ui(
            app,
            initial_profile.clone(),
            initial_language,
            enable_devtools,
            enable_tray,
        );
        win.show_all();
    });

    let program_arg = args.first().map(String::as_str).unwrap_or("rustchat");
    app.run_with_args(&[program_arg])
}
