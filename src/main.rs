mod config;
mod ui;
mod webview;

use gio::prelude::*;
use gtk::prelude::*;
use std::process;

const APP_ID: &str = "id.rustchat.App";
const VERSION: &str = env!("CARGO_PKG_VERSION");

struct CliOptions {
    initial_profile: Option<String>,
    enable_devtools: bool,
    disable_dmabuf: bool,
}

fn print_help() {
    println!(
        "RustChat v{VERSION} - Klien WhatsApp Web ringan berbasis Rust (GTK3 + WebKit2GTK)

PENGGUNAAN:
    rustchat [OPSI]

OPSI:
    --profile <NAMA|ID>   Buka langsung profil tertentu saat startup
    --disable-dmabuf      Nonaktifkan DMABUF renderer WebKitGTK (untuk masalah GPU/Wayland)
    --devtools            Aktifkan WebKit Inspector / DevTools
    -h, --help            Tampilkan pesan bantuan ini
    -V, --version         Tampilkan versi aplikasi

DIREKTORI:
    Konfigurasi : {}
    Data profil : ~/.local/share/rustchat/profiles/<id>/
    Cache profil: ~/.cache/rustchat/profiles/<id>/
    Download    : {}/<NamaProfil>/",
        config::config_file_path().display(),
        config::default_download_base_dir().display()
    );
}

fn parse_cli(args: &[String]) -> CliOptions {
    let mut opts = CliOptions {
        initial_profile: None,
        enable_devtools: false,
        disable_dmabuf: false,
    };

    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                process::exit(0);
            }
            "-V" | "--version" => {
                println!("rustchat {VERSION}");
                process::exit(0);
            }
            "--devtools" => opts.enable_devtools = true,
            "--disable-dmabuf" => opts.disable_dmabuf = true,
            "--profile" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("Opsi --profile membutuhkan nilai <NAMA|ID>.");
                    process::exit(2);
                }
                opts.initial_profile = Some(args[i].clone());
            }
            _ if arg.starts_with("--profile=") => {
                let value = arg.trim_start_matches("--profile=");
                if value.is_empty() {
                    eprintln!("Opsi --profile= membutuhkan nilai <NAMA|ID>.");
                    process::exit(2);
                }
                opts.initial_profile = Some(value.to_string());
            }
            unknown => {
                eprintln!("Opsi tidak dikenal: {unknown}\nJalankan 'rustchat --help' untuk bantuan.");
                process::exit(2);
            }
        }
        i += 1;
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
    let enable_devtools = opts.enable_devtools;

    app.connect_activate(move |app| {
        if let Some(win) = app.active_window() {
            win.present();
            return;
        }
        let win = ui::build_ui(app, initial_profile.clone(), enable_devtools);
        win.show_all();
    });

    let program_arg = args.first().map(String::as_str).unwrap_or("rustchat");
    app.run_with_args(&[program_arg])
}
