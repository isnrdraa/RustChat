use crate::config::{AppConfig, ThemeMode};
use crate::i18n::Language;
use crate::updater::{self, UpdateCheckOutcome, UpdateInfo, UpdateInstallOutcome};
use super::tray::{TrayCommand, TrayHandle};
use super::webview::{
    apply_webview_background_throttle, apply_webview_privacy_blur, apply_webview_theme,
    clear_webview_cache, create_profile_webview, open_directory, open_external_url,
};
use gdk::prelude::*;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;
use std::rc::Rc;
use webkit2gtk::{WebView, WebViewExt};

const APP_ICON_SVG: &[u8] = include_bytes!("../../../assets/icons/rustchat.svg");
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const AUTHOR_HANDLE: &str = "@isnrdraa";
const AUTHOR_GITHUB_URL: &str = "https://github.com/isnrdraa";
const REPO_GITHUB_URL: &str = "https://github.com/isnrdraa/RustChat";
const ISSUES_GITHUB_URL: &str = "https://github.com/isnrdraa/RustChat/issues";

#[derive(Clone)]
struct TranslatableWidgets {
    add_btn: gtk::Button,
    reload_btn: gtk::Button,
    privacy_btn: gtk::ToggleButton,
    theme_btn: gtk::Button,
    downloads_btn: gtk::Button,
    settings_btn: gtk::Button,
    open_folder_btn: Option<gtk::Button>,
    update_now_btn: Option<gtk::Button>,
}

struct UiState {
    window: gtk::ApplicationWindow,
    config: Rc<RefCell<AppConfig>>,
    css_provider: gtk::CssProvider,
    stack: gtk::Stack,
    profile_bar: gtk::Box,
    profile_buttons: HashMap<String, gtk::ToggleButton>,
    loaded_webviews: HashMap<String, WebView>,
    unread_counts: HashMap<String, u32>,
    info_bar: gtk::InfoBar,
    info_label: gtk::Label,
    info_generation: u64,
    last_download_dir: Rc<RefCell<Option<PathBuf>>>,
    pending_update: Rc<RefCell<Option<UpdateInfo>>>,
    update_in_progress: Rc<Cell<bool>>,
    settings_window: Option<gtk::Window>,
    settings_refresher: Option<Rc<dyn Fn()>>,
    widgets: TranslatableWidgets,
    tray: Option<TrayHandle>,
    privacy_blur: Rc<Cell<bool>>,
    notif_click_tx: async_channel::Sender<String>,
    updating_buttons: Rc<Cell<bool>>,
    enable_devtools: bool,
}

/// Builds the main application window with multi-profile header bar, WebView stack, and shortcuts.
pub fn build_ui(
    app: &gtk::Application,
    initial_profile: Option<String>,
    initial_language: Option<Language>,
    enable_devtools: bool,
    enable_tray: bool,
) -> (gtk::ApplicationWindow, bool) {
    let mut cfg = AppConfig::load();
    if let Some(lang) = initial_language {
        cfg.language = Some(lang);
    }
    let startup_lang = cfg.resolved_language();

    if let Some(ref query) = initial_profile {
        if let Some(profile) = cfg.find_profile(query) {
            cfg.active_profile_id = profile.id.clone();
        } else {
            eprintln!("{}", startup_lang.warn_profile_not_found(query));
        }
    }

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("RustChat")
        .default_width(cfg.window_width)
        .default_height(cfg.window_height)
        .build();
    set_window_icon(&window);

    let header = gtk::HeaderBar::new();
    header.set_show_close_button(true);
    header.set_title(Some("RustChat"));

    let left_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let profile_bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let add_btn = gtk::Button::from_icon_name(Some("list-add-symbolic"), gtk::IconSize::Button);

    left_box.pack_start(&profile_bar, false, false, 0);
    left_box.pack_start(&add_btn, false, false, 0);
    header.pack_start(&left_box);

    let reload_btn =
        gtk::Button::from_icon_name(Some("view-refresh-symbolic"), gtk::IconSize::Button);
    let privacy_btn = gtk::ToggleButton::new();
    let theme_btn = gtk::Button::new();
    let downloads_btn =
        gtk::Button::from_icon_name(Some("folder-download-symbolic"), gtk::IconSize::Button);

    let settings_btn =
        gtk::Button::from_icon_name(Some("emblem-system-symbolic"), gtk::IconSize::Button);

    header.pack_end(&settings_btn);
    header.pack_end(&downloads_btn);
    header.pack_end(&theme_btn);
    header.pack_end(&privacy_btn);
    header.pack_end(&reload_btn);
    window.set_titlebar(Some(&header));

    let stack = gtk::Stack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);

    let info_bar = gtk::InfoBar::new();
    info_bar.set_message_type(gtk::MessageType::Info);
    info_bar.set_show_close_button(true);
    info_bar.set_no_show_all(true);
    let info_label = gtk::Label::new(None);
    info_label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    info_label.show();
    info_bar.content_area().add(&info_label);
    let open_folder_btn = info_bar.add_button("", gtk::ResponseType::Apply);
    if let Some(ref btn) = open_folder_btn {
        btn.set_no_show_all(true);
        btn.show();
    }
    let update_now_btn = info_bar.add_button("", gtk::ResponseType::Other(2));
    if let Some(ref btn) = update_now_btn {
        btn.set_no_show_all(true);
        btn.hide();
    }

    let main_vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
    main_vbox.pack_start(&stack, true, true, 0);
    main_vbox.pack_start(&info_bar, false, false, 0);
    window.add(&main_vbox);

    let active_id = cfg.active_profile_id.clone();
    let widgets = TranslatableWidgets {
        add_btn: add_btn.clone(),
        reload_btn: reload_btn.clone(),
        privacy_btn: privacy_btn.clone(),
        theme_btn: theme_btn.clone(),
        downloads_btn: downloads_btn.clone(),
        settings_btn: settings_btn.clone(),
        open_folder_btn,
        update_now_btn,
    };

    let css_provider = gtk::CssProvider::new();
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &css_provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let (tray_handle, tray_rx) = if enable_tray {
        match TrayHandle::spawn(startup_lang) {
            Ok((handle, rx)) => (Some(handle), Some(rx)),
            Err(err) => {
                eprintln!("{err}");
                (None, None)
            }
        }
    } else {
        (None, None)
    };

    let (notif_click_tx, notif_click_rx) = async_channel::unbounded::<String>();
    let privacy_blur = Rc::new(Cell::new(false));
    let updating_buttons = Rc::new(Cell::new(false));

    let state = Rc::new(RefCell::new(UiState {
        window: window.clone(),
        config: Rc::new(RefCell::new(cfg)),
        css_provider,
        stack,
        profile_bar,
        profile_buttons: HashMap::new(),
        loaded_webviews: HashMap::new(),
        unread_counts: HashMap::new(),
        info_bar: info_bar.clone(),
        info_label,
        info_generation: 0,
        last_download_dir: Rc::new(RefCell::new(None)),
        pending_update: Rc::new(RefCell::new(None)),
        update_in_progress: Rc::new(Cell::new(false)),
        settings_window: None,
        settings_refresher: None,
        widgets,
        tray: tray_handle,
        privacy_blur,
        notif_click_tx,
        updating_buttons: Rc::clone(&updating_buttons),
        enable_devtools,
    }));

    apply_language(&state);
    apply_theme(&state, false);
    rebuild_profile_bar(&state);
    select_profile(&state, &active_id);

    {
        let state = Rc::clone(&state);
        let updating = Rc::clone(&updating_buttons);
        privacy_btn.connect_toggled(move |btn| {
            if updating.get() {
                return;
            }
            set_privacy_blur(&state, btn.is_active());
        });
    }

    {
        let state = Rc::clone(&state);
        add_btn.connect_clicked(move |_| show_add_profile_dialog(&state));
    }

    {
        let state = Rc::clone(&state);
        reload_btn.connect_clicked(move |_| reload_active_webview(&state));
    }

    {
        let state = Rc::clone(&state);
        theme_btn.connect_clicked(move |_| {
            let (lang, save_res) = {
                let st = state.borrow();
                let mut cfg = st.config.borrow_mut();
                cfg.theme = cfg.theme.toggle();
                (cfg.resolved_language(), cfg.save())
            };
            if let Err(err) = save_res {
                eprintln!("{}", err.localized(lang));
            }
            apply_theme(&state, true);
        });
    }

    {
        let state = Rc::clone(&state);
        downloads_btn.connect_clicked(move |_| {
            let dir = {
                let st = state.borrow();
                let cfg = st.config.borrow();
                cfg.profile_download_dir(&cfg.active_profile_id)
            };
            open_directory(&dir);
        });
    }

    {
        let state = Rc::clone(&state);
        settings_btn.connect_clicked(move |_| {
            open_settings_window(&state);
        });
    }

    {
        let state = Rc::clone(&state);
        info_bar.connect_response(move |bar, resp| {
            if resp == gtk::ResponseType::Other(2) {
                start_update_install(&state);
                return;
            }
            if resp == gtk::ResponseType::Apply {
                let maybe_dir = state.borrow().last_download_dir.borrow().clone();
                if let Some(dir) = maybe_dir {
                    open_directory(&dir);
                }
            }
            bar.hide();
        });
    }

    {
        let state = Rc::clone(&state);
        let app_clone = app.clone();
        window.connect_key_press_event(move |_, event| {
            handle_key_press(&state, &app_clone, event)
        });
    }

    if let Some(rx) = tray_rx {
        let state = Rc::clone(&state);
        let app_clone = app.clone();
        glib::MainContext::default().spawn_local(async move {
            while let Ok(cmd) = rx.recv().await {
                handle_tray_command(&state, &app_clone, cmd);
            }
        });
    }

    {
        let state = Rc::clone(&state);
        glib::MainContext::default().spawn_local(async move {
            while let Ok(profile_id) = notif_click_rx.recv().await {
                let (win, tray, profile_exists) = {
                    let st = state.borrow();
                    let exists = st.config.borrow().profiles.iter().any(|p| p.id == profile_id);
                    (st.window.clone(), st.tray.clone(), exists)
                };
                win.show();
                win.present();
                if let Some(tray) = tray {
                    tray.set_window_visible(true);
                }
                if profile_exists {
                    select_profile(&state, &profile_id);
                }
            }
        });
    }

    {
        let state = Rc::clone(&state);
        window.connect_show(move |_| {
            set_background_throttled(&state, false);
            if let Some(tray) = state.borrow().tray.clone() {
                tray.set_window_visible(true);
            }
        });
    }

    {
        let state = Rc::clone(&state);
        window.connect_hide(move |_| {
            set_background_throttled(&state, true);
            if let Some(tray) = state.borrow().tray.clone() {
                tray.set_window_visible(false);
            }
        });
    }

    {
        let state = Rc::clone(&state);
        window.connect_delete_event(move |win, _| {
            save_window_size(&state);
            let tray = state.borrow().tray.clone();
            if let Some(tray) = tray {
                win.hide();
                tray.set_window_visible(false);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }

    let (tray_active, auto_check_updates) = {
        let st = state.borrow();
        let auto = st.config.borrow().auto_check_updates;
        (st.tray.is_some(), auto)
    };
    if auto_check_updates {
        let state_upd = Rc::clone(&state);
        glib::timeout_add_seconds_local_once(3, move || {
            trigger_update_check(&state_upd, true);
        });
    }
    (window, tray_active)
}

fn apply_language(state: &Rc<RefCell<UiState>>) {
    let (lang, theme, blur_enabled, widgets, tray) = {
        let st = state.borrow();
        let cfg = st.config.borrow();
        (
            cfg.resolved_language(),
            cfg.theme,
            st.privacy_blur.get(),
            st.widgets.clone(),
            st.tray.clone(),
        )
    };

    if let Some(tray) = tray {
        tray.set_language(lang);
    }

    widgets
        .add_btn
        .set_tooltip_text(Some(lang.tooltip_add_profile()));
    widgets
        .reload_btn
        .set_tooltip_text(Some(lang.tooltip_reload()));
    widgets
        .downloads_btn
        .set_tooltip_text(Some(lang.tooltip_open_downloads()));
    widgets
        .settings_btn
        .set_tooltip_text(Some(lang.tooltip_settings()));
    update_theme_button_ui(&widgets.theme_btn, theme, lang);
    update_privacy_button_ui(&widgets.privacy_btn, blur_enabled, lang);

    if let Some(ref btn) = widgets.open_folder_btn {
        btn.set_label(lang.btn_open_folder());
    }
    if let Some(ref btn) = widgets.update_now_btn {
        btn.set_label(lang.btn_update_now());
    }

    refresh_open_settings(state);
}

fn update_theme_button_ui(theme_btn: &gtk::Button, theme: ThemeMode, lang: Language) {
    let (icon_name, tooltip) = if theme.is_dark() {
        ("weather-clear-symbolic", lang.tooltip_switch_to_light())
    } else {
        ("weather-clear-night-symbolic", lang.tooltip_switch_to_dark())
    };
    let icon = gtk::Image::from_icon_name(Some(icon_name), gtk::IconSize::Button);
    theme_btn.set_image(Some(&icon));
    theme_btn.set_tooltip_text(Some(tooltip));
}

fn update_privacy_button_ui(privacy_btn: &gtk::ToggleButton, enabled: bool, lang: Language) {
    let (icon_name, tooltip) = if enabled {
        ("view-reveal-symbolic", lang.tooltip_disable_privacy_blur())
    } else {
        ("view-conceal-symbolic", lang.tooltip_enable_privacy_blur())
    };
    let icon = gtk::Image::from_icon_name(Some(icon_name), gtk::IconSize::Button);
    privacy_btn.set_image(Some(&icon));
    privacy_btn.set_tooltip_text(Some(tooltip));
}

fn set_privacy_blur(state: &Rc<RefCell<UiState>>, enabled: bool) {
    let (lang, updating_buttons, privacy_btn, webviews) = {
        let st = state.borrow();
        st.privacy_blur.set(enabled);
        let lang = st.config.borrow().resolved_language();
        let webviews: Vec<WebView> = st.loaded_webviews.values().cloned().collect();
        (
            lang,
            Rc::clone(&st.updating_buttons),
            st.widgets.privacy_btn.clone(),
            webviews,
        )
    };

    // Toggle widget state outside any RefCell borrow so GTK's synchronous
    // `toggled` signal cannot re-enter `state`.
    updating_buttons.set(true);
    privacy_btn.set_active(enabled);
    updating_buttons.set(false);

    update_privacy_button_ui(&privacy_btn, enabled, lang);
    for wv in webviews {
        apply_webview_privacy_blur(&wv, enabled);
    }
}

fn set_background_throttled(state: &Rc<RefCell<UiState>>, paused: bool) {
    let webviews: Vec<WebView> = state.borrow().loaded_webviews.values().cloned().collect();
    for wv in webviews {
        apply_webview_background_throttle(&wv, paused);
    }
}

fn theme_css(theme: ThemeMode) -> &'static str {
    match theme {
        ThemeMode::Dark => {
            r#"
window,
dialog,
messagedialog {
    background-color: #111b21;
    color: #e9edef;
}
headerbar,
headerbar.titlebar,
headerbar:backdrop,
headerbar.titlebar:backdrop {
    background-color: #202c33;
    background-image: none;
    color: #e9edef;
    border-bottom: 1px solid #2a3942;
    box-shadow: none;
}
headerbar label,
headerbar image,
headerbar .title {
    color: #e9edef;
}
headerbar button,
headerbar togglebutton,
headerbar button:backdrop,
headerbar togglebutton:backdrop,
headerbar button.titlebutton,
headerbar button.titlebutton:backdrop {
    background-color: transparent;
    background-image: none;
    color: #e9edef;
    border: 1px solid transparent;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
}
headerbar button:hover,
headerbar togglebutton:hover,
headerbar button.titlebutton:hover {
    background-color: #2a3942;
    border-color: #374751;
}
headerbar togglebutton:checked,
headerbar togglebutton:checked:backdrop {
    background-color: #2a3942;
    background-image: none;
    border-color: #00a884;
    color: #ffffff;
}
popover,
popover.background {
    background-color: #233138;
    background-image: none;
    color: #e9edef;
    border: 1px solid #2a3942;
}
popover modelbutton,
popover button {
    background-color: transparent;
    background-image: none;
    color: #e9edef;
}
popover modelbutton:hover,
popover button:hover {
    background-color: #182229;
}
popover separator {
    background-color: #2a3942;
}
infobar,
infobar.info,
infobar > revealer > box {
    background-color: #202c33;
    background-image: none;
    color: #e9edef;
    border-top: 1px solid #2a3942;
}
infobar label {
    color: #e9edef;
}
infobar button {
    background-color: #2a3942;
    background-image: none;
    color: #e9edef;
    border: 1px solid #374751;
}
dialog label,
messagedialog label {
    color: #e9edef;
}
dialog entry {
    background-color: #202c33;
    color: #e9edef;
    border: 1px solid #374751;
}
dialog entry:focus {
    border-color: #00a884;
}
dialog entry selection {
    background-color: #00a884;
    color: #ffffff;
}
dialog button,
messagedialog button {
    background-color: #202c33;
    background-image: none;
    color: #e9edef;
    border: 1px solid #374751;
}
dialog button:hover,
messagedialog button:hover {
    background-color: #2a3942;
}
dialog button:disabled,
headerbar button:disabled {
    color: #667781;
}
dialog button.suggested-action,
headerbar button.suggested-action {
    background-color: #00a884;
    background-image: none;
    border-color: #00a884;
    color: #ffffff;
}
dialog button.suggested-action:hover,
headerbar button.suggested-action:hover {
    background-color: #06cf9c;
    border-color: #06cf9c;
    color: #ffffff;
}
dialog button.destructive-action,
headerbar button.destructive-action {
    background-color: #d92d20;
    background-image: none;
    border-color: #d92d20;
    color: #ffffff;
}
filechooser,
filechooser box,
dialog paned,
dialog scrolledwindow,
dialog viewport,
dialog treeview.view,
dialog treeview.view:backdrop,
dialog list,
dialog list:backdrop {
    background-color: #111b21;
    background-image: none;
    color: #e9edef;
}
placessidebar,
placessidebar:backdrop,
placessidebar > viewport.frame,
placessidebar list,
placessidebar list:backdrop {
    background-color: #182229;
    background-image: none;
    color: #e9edef;
}
placessidebar row,
placessidebar row:backdrop {
    background-color: transparent;
    background-image: none;
    color: #e9edef;
}
placessidebar row label,
placessidebar row image {
    color: #e9edef;
}
placessidebar row:hover {
    background-color: #202c33;
}
placessidebar row:selected,
placessidebar row:selected:hover,
placessidebar row:selected:backdrop {
    background-color: #00a884;
    color: #ffffff;
}
placessidebar row:selected label,
placessidebar row:selected image {
    color: #ffffff;
}
placessidebar row button.sidebar-button,
placessidebar row button.sidebar-button:backdrop {
    background-color: transparent;
    background-image: none;
    border-color: transparent;
    color: #e9edef;
    box-shadow: none;
}
placessidebar row button.sidebar-button:hover {
    background-color: #2a3942;
    color: #ffffff;
}
placessidebar row:selected button.sidebar-button {
    color: #ffffff;
}
placessidebar separator,
dialog paned > separator {
    background-color: #2a3942;
    color: #2a3942;
}
dialog treeview.view:hover {
    background-color: #182229;
    color: #e9edef;
}
dialog treeview.view:selected,
dialog treeview.view:selected:focus {
    background-color: #00a884;
    color: #ffffff;
}
dialog treeview.view header button,
dialog treeview.view header button:backdrop {
    background-color: #202c33;
    background-image: none;
    color: #e9edef;
    border: 0;
    border-right: 1px solid #2a3942;
    border-bottom: 1px solid #2a3942;
    border-radius: 0;
    box-shadow: none;
}
dialog treeview.view header button:hover {
    background-color: #2a3942;
}
dialog list row {
    background-color: transparent;
    color: #e9edef;
}
dialog list row:hover {
    background-color: #182229;
}
dialog list row:selected,
dialog list row:selected:hover {
    background-color: #00a884;
    color: #ffffff;
}
dialog list row:selected label {
    color: #ffffff;
}
filechooser searchbar,
filechooser actionbar,
filechooser actionbar > revealer > box {
    background-color: #182229;
    background-image: none;
    color: #e9edef;
    border-top: 1px solid #2a3942;
}
filechooser pathbar button,
dialog .path-bar button {
    background-color: #202c33;
    background-image: none;
    color: #e9edef;
    border: 1px solid #2a3942;
}
filechooser pathbar button:checked,
dialog .path-bar button:checked {
    background-color: #2a3942;
    border-color: #00a884;
    color: #ffffff;
}
menu,
.context-menu {
    background-color: #233138;
    background-image: none;
    color: #e9edef;
    border: 1px solid #2a3942;
}
menu menuitem {
    color: #e9edef;
}
menu menuitem:hover {
    background-color: #182229;
    color: #ffffff;
}
menu separator {
    background-color: #2a3942;
}
dialog scrollbar,
dialog scrollbar trough {
    background-color: #111b21;
}
dialog scrollbar slider {
    background-color: #374751;
    border-radius: 6px;
}
dialog scrollbar slider:hover {
    background-color: #4f626e;
}
window.settings-window label {
    color: #e9edef;
}
window.settings-window .dim-label {
    color: #8696a0;
}
window.settings-window entry {
    background-color: #202c33;
    color: #e9edef;
    border: 1px solid #374751;
}
window.settings-window button {
    background-color: #202c33;
    background-image: none;
    color: #e9edef;
    border: 1px solid #374751;
}
window.settings-window button:hover {
    background-color: #2a3942;
}
window.settings-window button.suggested-action {
    background-color: #00a884;
    background-image: none;
    border-color: #00a884;
    color: #ffffff;
}
window.settings-window button.suggested-action:hover {
    background-color: #06cf9c;
    border-color: #06cf9c;
}
window.settings-window button.destructive-action {
    background-color: #d92d20;
    background-image: none;
    border-color: #d92d20;
    color: #ffffff;
}
window.settings-window button.link-btn {
    background-color: transparent;
    background-image: none;
    border: 0;
    box-shadow: none;
    color: #00a884;
    padding: 0 4px;
}
window.settings-window button.link-btn:hover {
    background-color: #202c33;
    color: #06cf9c;
}
notebook,
notebook stack {
    background-color: #111b21;
    background-image: none;
    color: #e9edef;
    border-color: #2a3942;
}
notebook header {
    background-color: #182229;
    background-image: none;
    border-color: #2a3942;
}
notebook header tabs tab {
    background-color: transparent;
    background-image: none;
    color: #8696a0;
    border: 0;
    padding: 6px 12px;
}
notebook header tabs tab:checked {
    background-color: #202c33;
    color: #e9edef;
    border-bottom: 2px solid #00a884;
}
switch {
    background-color: #374751;
    background-image: none;
    border: 1px solid #4f626e;
    border-radius: 12px;
}
switch:checked {
    background-color: #00a884;
    border-color: #00a884;
}
switch slider {
    background-color: #e9edef;
    background-image: none;
    border-radius: 10px;
}
"#
        }
        ThemeMode::Light => {
            r#"
window,
dialog,
messagedialog {
    background-color: #ffffff;
    color: #111b21;
}
headerbar,
headerbar.titlebar,
headerbar:backdrop,
headerbar.titlebar:backdrop {
    background-color: #f0f2f5;
    background-image: none;
    color: #111b21;
    border-bottom: 1px solid #d1d7db;
    box-shadow: none;
}
headerbar label,
headerbar image,
headerbar .title {
    color: #111b21;
}
headerbar button,
headerbar togglebutton,
headerbar button:backdrop,
headerbar togglebutton:backdrop,
headerbar button.titlebutton,
headerbar button.titlebutton:backdrop {
    background-color: transparent;
    background-image: none;
    color: #111b21;
    border: 1px solid transparent;
    box-shadow: none;
    text-shadow: none;
    -gtk-icon-shadow: none;
}
headerbar button:hover,
headerbar togglebutton:hover,
headerbar button.titlebutton:hover {
    background-color: #e2e7eb;
    border-color: #d1d7db;
}
headerbar togglebutton:checked,
headerbar togglebutton:checked:backdrop {
    background-color: #d9fdd3;
    background-image: none;
    border-color: #00a884;
    color: #111b21;
}
popover,
popover.background {
    background-color: #ffffff;
    background-image: none;
    color: #111b21;
    border: 1px solid #d1d7db;
}
popover modelbutton,
popover button {
    background-color: transparent;
    background-image: none;
    color: #111b21;
}
popover modelbutton:hover,
popover button:hover {
    background-color: #f0f2f5;
}
popover separator {
    background-color: #d1d7db;
}
infobar,
infobar.info,
infobar > revealer > box {
    background-color: #f0f2f5;
    background-image: none;
    color: #111b21;
    border-top: 1px solid #d1d7db;
}
infobar label {
    color: #111b21;
}
infobar button {
    background-color: #ffffff;
    background-image: none;
    color: #111b21;
    border: 1px solid #d1d7db;
}
dialog label,
messagedialog label {
    color: #111b21;
}
dialog entry {
    background-color: #ffffff;
    color: #111b21;
    border: 1px solid #d1d7db;
}
dialog entry:focus {
    border-color: #00a884;
}
dialog entry selection {
    background-color: #00a884;
    color: #ffffff;
}
dialog button,
messagedialog button {
    background-color: #f0f2f5;
    background-image: none;
    color: #111b21;
    border: 1px solid #d1d7db;
}
dialog button:hover,
messagedialog button:hover {
    background-color: #e2e7eb;
}
dialog button:disabled,
headerbar button:disabled {
    color: #8696a0;
}
dialog button.suggested-action,
headerbar button.suggested-action {
    background-color: #00a884;
    background-image: none;
    border-color: #00a884;
    color: #ffffff;
}
dialog button.suggested-action:hover,
headerbar button.suggested-action:hover {
    background-color: #008f6f;
    border-color: #008f6f;
    color: #ffffff;
}
dialog button.destructive-action,
headerbar button.destructive-action {
    background-color: #d92d20;
    background-image: none;
    border-color: #d92d20;
    color: #ffffff;
}
filechooser,
filechooser box,
dialog paned,
dialog scrolledwindow,
dialog viewport,
dialog treeview.view,
dialog treeview.view:backdrop,
dialog list,
dialog list:backdrop {
    background-color: #ffffff;
    background-image: none;
    color: #111b21;
}
placessidebar,
placessidebar:backdrop,
placessidebar > viewport.frame,
placessidebar list,
placessidebar list:backdrop {
    background-color: #f7f8fa;
    background-image: none;
    color: #111b21;
}
placessidebar row,
placessidebar row:backdrop {
    background-color: transparent;
    background-image: none;
    color: #111b21;
}
placessidebar row label,
placessidebar row image {
    color: #111b21;
}
placessidebar row:hover {
    background-color: #e9edef;
}
placessidebar row:selected,
placessidebar row:selected:hover,
placessidebar row:selected:backdrop {
    background-color: #00a884;
    color: #ffffff;
}
placessidebar row:selected label,
placessidebar row:selected image {
    color: #ffffff;
}
placessidebar row button.sidebar-button,
placessidebar row button.sidebar-button:backdrop {
    background-color: transparent;
    background-image: none;
    border-color: transparent;
    color: #54656f;
    box-shadow: none;
}
placessidebar row button.sidebar-button:hover {
    background-color: #e2e7eb;
    color: #111b21;
}
placessidebar row:selected button.sidebar-button {
    color: #ffffff;
}
placessidebar separator,
dialog paned > separator {
    background-color: #d1d7db;
    color: #d1d7db;
}
dialog treeview.view:hover {
    background-color: #f0f2f5;
    color: #111b21;
}
dialog treeview.view:selected,
dialog treeview.view:selected:focus {
    background-color: #00a884;
    color: #ffffff;
}
dialog treeview.view header button,
dialog treeview.view header button:backdrop {
    background-color: #f0f2f5;
    background-image: none;
    color: #111b21;
    border: 0;
    border-right: 1px solid #d1d7db;
    border-bottom: 1px solid #d1d7db;
    border-radius: 0;
    box-shadow: none;
}
dialog treeview.view header button:hover {
    background-color: #e2e7eb;
}
dialog list row {
    background-color: transparent;
    color: #111b21;
}
dialog list row:hover {
    background-color: #f0f2f5;
}
dialog list row:selected,
dialog list row:selected:hover {
    background-color: #00a884;
    color: #ffffff;
}
dialog list row:selected label {
    color: #ffffff;
}
filechooser searchbar,
filechooser actionbar,
filechooser actionbar > revealer > box {
    background-color: #f0f2f5;
    background-image: none;
    color: #111b21;
    border-top: 1px solid #d1d7db;
}
filechooser pathbar button,
dialog .path-bar button {
    background-color: #f0f2f5;
    background-image: none;
    color: #111b21;
    border: 1px solid #d1d7db;
}
filechooser pathbar button:checked,
dialog .path-bar button:checked {
    background-color: #d9fdd3;
    border-color: #00a884;
    color: #111b21;
}
menu,
.context-menu {
    background-color: #ffffff;
    background-image: none;
    color: #111b21;
    border: 1px solid #d1d7db;
}
menu menuitem {
    color: #111b21;
}
menu menuitem:hover {
    background-color: #f0f2f5;
    color: #111b21;
}
menu separator {
    background-color: #d1d7db;
}
dialog scrollbar,
dialog scrollbar trough {
    background-color: #f0f2f5;
}
dialog scrollbar slider {
    background-color: #c1c9ce;
    border-radius: 6px;
}
dialog scrollbar slider:hover {
    background-color: #8696a0;
}
window.settings-window label {
    color: #111b21;
}
window.settings-window .dim-label {
    color: #54656f;
}
window.settings-window entry {
    background-color: #ffffff;
    color: #111b21;
    border: 1px solid #d1d7db;
}
window.settings-window button {
    background-color: #f0f2f5;
    background-image: none;
    color: #111b21;
    border: 1px solid #d1d7db;
}
window.settings-window button:hover {
    background-color: #e2e7eb;
}
window.settings-window button.suggested-action {
    background-color: #00a884;
    background-image: none;
    border-color: #00a884;
    color: #ffffff;
}
window.settings-window button.suggested-action:hover {
    background-color: #008f6f;
    border-color: #008f6f;
}
window.settings-window button.destructive-action {
    background-color: #d92d20;
    background-image: none;
    border-color: #d92d20;
    color: #ffffff;
}
window.settings-window button.link-btn {
    background-color: transparent;
    background-image: none;
    border: 0;
    box-shadow: none;
    color: #008069;
    padding: 0 4px;
}
window.settings-window button.link-btn:hover {
    background-color: #f0f2f5;
    color: #00a884;
}
notebook,
notebook stack {
    background-color: #ffffff;
    background-image: none;
    color: #111b21;
    border-color: #d1d7db;
}
notebook header {
    background-color: #f0f2f5;
    background-image: none;
    border-color: #d1d7db;
}
notebook header tabs tab {
    background-color: transparent;
    background-image: none;
    color: #54656f;
    border: 0;
    padding: 6px 12px;
}
notebook header tabs tab:checked {
    background-color: #ffffff;
    color: #111b21;
    border-bottom: 2px solid #00a884;
}
switch {
    background-color: #d1d7db;
    background-image: none;
    border: 1px solid #c1c9ce;
    border-radius: 12px;
}
switch:checked {
    background-color: #00a884;
    border-color: #00a884;
}
switch slider {
    background-color: #ffffff;
    background-image: none;
    border-radius: 10px;
}
"#
        }
    }
}

fn apply_theme(state: &Rc<RefCell<UiState>>, allow_reload_fallback: bool) {
    let (theme, lang, css_provider, theme_btn, webviews) = {
        let st = state.borrow();
        let cfg = st.config.borrow();
        let webviews: Vec<WebView> = st.loaded_webviews.values().cloned().collect();
        (
            cfg.theme,
            cfg.resolved_language(),
            st.css_provider.clone(),
            st.widgets.theme_btn.clone(),
            webviews,
        )
    };

    if let Err(err) = css_provider.load_from_data(theme_css(theme).as_bytes()) {
        eprintln!("Gagal memuat CSS tema GTK: {err}");
    }
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(theme.is_dark());
    }
    update_theme_button_ui(&theme_btn, theme, lang);

    for wv in webviews {
        apply_webview_theme(&wv, theme, allow_reload_fallback);
    }
}

fn rebuild_profile_bar(state: &Rc<RefCell<UiState>>) {
    let (profile_bar, updating_buttons, profiles, active_id, unread_counts) = {
        let mut st = state.borrow_mut();
        st.profile_buttons.clear();
        let cfg = st.config.borrow();
        (
            st.profile_bar.clone(),
            Rc::clone(&st.updating_buttons),
            cfg.profiles.clone(),
            cfg.active_profile_id.clone(),
            st.unread_counts.clone(),
        )
    };

    for child in profile_bar.children() {
        profile_bar.remove(&child);
    }

    let mut new_buttons = HashMap::new();
    for profile in profiles {
        let label = format_profile_label(&profile.name, unread_counts.get(&profile.id).copied());
        let btn = gtk::ToggleButton::with_label(&label);
        btn.set_active(profile.id == active_id);

        let pid = profile.id.clone();
        let state_clone = Rc::clone(state);
        let updating = Rc::clone(&updating_buttons);
        btn.connect_toggled(move |b| {
            if updating.get() {
                return;
            }
            if b.is_active() {
                select_profile(&state_clone, &pid);
            } else {
                // Keep at least the active profile toggle depressed when clicked again.
                let is_current = state_clone.borrow().config.borrow().active_profile_id == pid;
                if is_current {
                    updating.set(true);
                    b.set_active(true);
                    updating.set(false);
                }
            }
        });

        profile_bar.pack_start(&btn, false, false, 0);
        new_buttons.insert(profile.id, btn);
    }

    state.borrow_mut().profile_buttons = new_buttons;
    profile_bar.show_all();
}

fn select_profile(state: &Rc<RefCell<UiState>>, profile_id: &str) {
    let needs_webview = !state.borrow().loaded_webviews.contains_key(profile_id);

    if needs_webview {
        let (config_rc, privacy_blur, enable_devtools, stack, notif_click_tx) = {
            let st = state.borrow();
            (
                Rc::clone(&st.config),
                Rc::clone(&st.privacy_blur),
                st.enable_devtools,
                st.stack.clone(),
                st.notif_click_tx.clone(),
            )
        };

        let pid_title = profile_id.to_string();
        let state_title = Rc::clone(state);
        let on_title_change = Box::new(move |unread: Option<u32>| {
            let next = unread.filter(|&n| n > 0);
            let changed = {
                let mut st = state_title.borrow_mut();
                let prev = st.unread_counts.get(&pid_title).copied();
                if prev == next {
                    false
                } else {
                    match next {
                        Some(n) => {
                            st.unread_counts.insert(pid_title.clone(), n);
                        }
                        None => {
                            st.unread_counts.remove(&pid_title);
                        }
                    }
                    true
                }
            };
            if changed {
                refresh_profile_labels_and_title(&state_title);
            }
        });

        let state_dl = Rc::clone(state);
        let on_download_status = Box::new(move |message: String, dir: Option<PathBuf>| {
            show_info_banner(&state_dl, &message, dir);
        });

        let wv = create_profile_webview(
            profile_id.to_string(),
            config_rc,
            privacy_blur,
            enable_devtools,
            notif_click_tx,
            on_title_change,
            on_download_status,
        );
        wv.show();
        stack.add_named(&wv, profile_id);
        state
            .borrow_mut()
            .loaded_webviews
            .insert(profile_id.to_string(), wv);
    }

    let (stack, updating_buttons, buttons) = {
        let st = state.borrow();
        {
            let mut cfg = st.config.borrow_mut();
            if cfg.active_profile_id != profile_id {
                cfg.active_profile_id = profile_id.to_string();
                let lang = cfg.resolved_language();
                if let Err(err) = cfg.save() {
                    eprintln!("{}", err.localized(lang));
                }
            }
        }
        let buttons: Vec<(String, gtk::ToggleButton)> = st
            .profile_buttons
            .iter()
            .map(|(id, btn)| (id.clone(), btn.clone()))
            .collect();
        (st.stack.clone(), Rc::clone(&st.updating_buttons), buttons)
    };

    stack.set_visible_child_name(profile_id);

    updating_buttons.set(true);
    for (id, btn) in buttons {
        btn.set_active(id == profile_id);
    }
    updating_buttons.set(false);

    refresh_profile_labels_and_title(state);
    refresh_open_settings(state);
}

fn format_profile_label(name: &str, unread: Option<u32>) -> String {
    match unread {
        Some(n) if n > 0 => format!("{name} ({n})"),
        _ => name.to_string(),
    }
}

fn refresh_profile_labels_and_title(state: &Rc<RefCell<UiState>>) {
    let st = state.borrow();
    let cfg = st.config.borrow();

    for profile in &cfg.profiles {
        if let Some(btn) = st.profile_buttons.get(&profile.id) {
            let unread = st.unread_counts.get(&profile.id).copied();
            btn.set_label(&format_profile_label(&profile.name, unread));
        }
    }

    let active_name = cfg
        .profiles
        .iter()
        .find(|p| p.id == cfg.active_profile_id)
        .map(|p| p.name.as_str())
        .unwrap_or("Default");
    let active_unread = st.unread_counts.get(&cfg.active_profile_id).copied();

    let title = match active_unread {
        Some(n) if n > 0 => format!("({n}) RustChat — {active_name}"),
        _ => format!("RustChat — {active_name}"),
    };
    st.window.set_title(&title);

    let total_unread: u32 = st.unread_counts.values().copied().sum();
    let tray = st.tray.clone();
    drop(cfg);
    drop(st);
    if let Some(tray) = tray {
        tray.set_total_unread(total_unread);
    }
}

fn set_window_icon(window: &gtk::ApplicationWindow) {
    if let Ok(pixbuf) = gtk::gdk_pixbuf::Pixbuf::from_read(Cursor::new(APP_ICON_SVG)) {
        window.set_icon(Some(&pixbuf));
    } else {
        window.set_icon_name(Some("rustchat"));
    }
}

fn save_window_size(state: &Rc<RefCell<UiState>>) {
    let (lang, save_res) = {
        let st = state.borrow();
        let (width, height) = st.window.size();
        let mut cfg = st.config.borrow_mut();
        cfg.window_width = width;
        cfg.window_height = height;
        (cfg.resolved_language(), cfg.save())
    };
    if let Err(err) = save_res {
        eprintln!("{}", err.localized(lang));
    }
}

fn quit_application(state: &Rc<RefCell<UiState>>, app: &gtk::Application) {
    save_window_size(state);
    let tray = state.borrow().tray.clone();
    if let Some(tray) = tray {
        tray.shutdown();
    }
    app.quit();
}

fn handle_tray_command(
    state: &Rc<RefCell<UiState>>,
    app: &gtk::Application,
    cmd: TrayCommand,
) {
    let (win, tray) = {
        let st = state.borrow();
        (st.window.clone(), st.tray.clone())
    };

    match cmd {
        TrayCommand::ToggleWindow => {
            if win.is_visible() {
                win.hide();
                if let Some(tray) = tray {
                    tray.set_window_visible(false);
                }
            } else {
                win.show();
                win.present();
                if let Some(tray) = tray {
                    tray.set_window_visible(true);
                }
            }
        }
        TrayCommand::ShowWindow => {
            win.show();
            win.present();
            if let Some(tray) = tray {
                tray.set_window_visible(true);
            }
        }
        TrayCommand::HideWindow => {
            win.hide();
            if let Some(tray) = tray {
                tray.set_window_visible(false);
            }
        }
        TrayCommand::Quit => quit_application(state, app),
    }
}

fn show_info_banner(state: &Rc<RefCell<UiState>>, message: &str, dir: Option<PathBuf>) {
    show_banner_with_options(state, message, dir, false, true);
}

fn show_banner_with_options(
    state: &Rc<RefCell<UiState>>,
    message: &str,
    dir: Option<PathBuf>,
    show_update_btn: bool,
    auto_hide: bool,
) {
    let (info_bar, generation, open_folder_btn, update_now_btn, has_dir) = {
        let mut st = state.borrow_mut();
        st.info_generation = st.info_generation.wrapping_add(1);
        let has_dir = dir.is_some();
        *st.last_download_dir.borrow_mut() = dir;
        st.info_label.set_text(message);
        (
            st.info_bar.clone(),
            st.info_generation,
            st.widgets.open_folder_btn.clone(),
            st.widgets.update_now_btn.clone(),
            has_dir,
        )
    };

    if let Some(btn) = open_folder_btn {
        if has_dir {
            btn.show();
        } else {
            btn.hide();
        }
    }
    if let Some(btn) = update_now_btn {
        if show_update_btn {
            btn.show();
        } else {
            btn.hide();
        }
    }
    info_bar.show();

    if auto_hide {
        let state_clone = Rc::clone(state);
        glib::timeout_add_seconds_local_once(5, move || {
            if state_clone.borrow().info_generation == generation {
                info_bar.hide();
            }
        });
    }
}

fn active_webview(state: &Rc<RefCell<UiState>>) -> Option<WebView> {
    let st = state.borrow();
    let active_id = st.config.borrow().active_profile_id.clone();
    st.loaded_webviews.get(&active_id).cloned()
}

fn reload_active_webview(state: &Rc<RefCell<UiState>>) {
    if let Some(wv) = active_webview(state) {
        wv.reload();
    }
}

fn adjust_active_zoom(state: &Rc<RefCell<UiState>>, delta: f64) {
    if let Some(wv) = active_webview(state) {
        let next = (wv.zoom_level() + delta).clamp(0.5, 2.5);
        wv.set_zoom_level(next);
    }
    refresh_open_settings(state);
}

fn reset_active_zoom(state: &Rc<RefCell<UiState>>) {
    if let Some(wv) = active_webview(state) {
        wv.set_zoom_level(1.0);
    }
    refresh_open_settings(state);
}

fn handle_key_press(
    state: &Rc<RefCell<UiState>>,
    app: &gtk::Application,
    event: &gdk::EventKey,
) -> glib::Propagation {
    let keyval = event.keyval();
    if keyval == gdk::keys::constants::F5 {
        reload_active_webview(state);
        return glib::Propagation::Stop;
    }

    if !event.state().contains(gdk::ModifierType::CONTROL_MASK) {
        return glib::Propagation::Proceed;
    }

    if keyval == gdk::keys::constants::KP_Add {
        adjust_active_zoom(state, 0.1);
        return glib::Propagation::Stop;
    }
    if keyval == gdk::keys::constants::KP_Subtract {
        adjust_active_zoom(state, -0.1);
        return glib::Propagation::Stop;
    }
    if keyval == gdk::keys::constants::KP_0 {
        reset_active_zoom(state);
        return glib::Propagation::Stop;
    }

    if let Some(ch) = keyval.to_unicode() {
        match ch {
            '1'..='9' => {
                let idx = (ch as usize) - ('1' as usize);
                let target_id = state
                    .borrow()
                    .config
                    .borrow()
                    .profiles
                    .get(idx)
                    .map(|p| p.id.clone());
                if let Some(id) = target_id {
                    select_profile(state, &id);
                }
                return glib::Propagation::Stop;
            }
            'r' | 'R' => {
                reload_active_webview(state);
                return glib::Propagation::Stop;
            }
            '+' | '=' => {
                adjust_active_zoom(state, 0.1);
                return glib::Propagation::Stop;
            }
            '-' => {
                adjust_active_zoom(state, -0.1);
                return glib::Propagation::Stop;
            }
            '0' => {
                reset_active_zoom(state);
                return glib::Propagation::Stop;
            }
            'b' | 'B' if event.state().contains(gdk::ModifierType::SHIFT_MASK) => {
                let current = state.borrow().privacy_blur.get();
                set_privacy_blur(state, !current);
                return glib::Propagation::Stop;
            }
            'q' | 'Q' => {
                quit_application(state, app);
                return glib::Propagation::Stop;
            }
            _ => {}
        }
    }

    glib::Propagation::Proceed
}

fn dialog_parent(state: &Rc<RefCell<UiState>>) -> gtk::Window {
    let st = state.borrow();
    st.settings_window
        .clone()
        .unwrap_or_else(|| st.window.clone().upcast())
}

fn show_add_profile_dialog(state: &Rc<RefCell<UiState>>) {
    let lang = state.borrow().config.borrow().resolved_language();
    let parent = dialog_parent(state);
    let Some(name) = prompt_profile_name(
        &parent,
        lang,
        lang.dialog_add_title(),
        lang.dialog_add_prompt(),
        "",
        lang.dialog_add_confirm(),
    ) else {
        return;
    };

    let result = state.borrow().config.borrow_mut().add_profile(&name);
    match result {
        Ok(profile) => {
            rebuild_profile_bar(state);
            select_profile(state, &profile.id);
        }
        Err(err) => show_error_dialog(&parent, &err.localized(lang)),
    }
}

fn show_rename_profile_dialog(state: &Rc<RefCell<UiState>>) {
    let (active_id, current_name, lang) = {
        let st = state.borrow();
        let cfg = st.config.borrow();
        let id = cfg.active_profile_id.clone();
        let name = cfg
            .profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        (id, name, cfg.resolved_language())
    };
    let parent = dialog_parent(state);

    let Some(new_name) = prompt_profile_name(
        &parent,
        lang,
        lang.dialog_rename_title(),
        lang.dialog_rename_prompt(),
        &current_name,
        lang.dialog_rename_confirm(),
    ) else {
        return;
    };

    let result = state
        .borrow()
        .config
        .borrow_mut()
        .rename_profile(&active_id, &new_name);
    match result {
        Ok(()) => {
            refresh_profile_labels_and_title(state);
            refresh_open_settings(state);
        }
        Err(err) => show_error_dialog(&parent, &err.localized(lang)),
    }
}

fn show_remove_profile_dialog(state: &Rc<RefCell<UiState>>) {
    let (active_id, active_name, profile_count, download_dir, lang) = {
        let st = state.borrow();
        let cfg = st.config.borrow();
        let id = cfg.active_profile_id.clone();
        let name = cfg
            .profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| id.clone());
        let dl_dir = cfg.profile_download_dir(&id);
        (
            id,
            name,
            cfg.profiles.len(),
            dl_dir,
            cfg.resolved_language(),
        )
    };
    let parent = dialog_parent(state);

    if profile_count <= 1 {
        show_error_dialog(&parent, lang.err_min_one_profile());
        return;
    }

    let dialog = gtk::MessageDialog::new(
        Some(&parent),
        gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
        gtk::MessageType::Warning,
        gtk::ButtonsType::None,
        &lang.dialog_remove_title(&active_name),
    );
    dialog.set_secondary_text(Some(&lang.dialog_remove_body(&download_dir)));
    dialog.add_button(lang.dialog_cancel(), gtk::ResponseType::Cancel);
    dialog.add_button(lang.dialog_remove_confirm(), gtk::ResponseType::Accept);

    let response = dialog.run();
    dialog.close();
    if response != gtk::ResponseType::Accept {
        return;
    }

    let removal_result = state
        .borrow()
        .config
        .borrow_mut()
        .remove_profile(&active_id);
    match removal_result {
        Ok(_) => {
            let (stack, removed_wv, next_active_id) = {
                let mut st = state.borrow_mut();
                let removed_wv = st.loaded_webviews.remove(&active_id);
                st.unread_counts.remove(&active_id);
                let next = st.config.borrow().active_profile_id.clone();
                (st.stack.clone(), removed_wv, next)
            };
            if let Some(wv) = removed_wv {
                stack.remove(&wv);
            }
            AppConfig::delete_profile_storage(&active_id);
            rebuild_profile_bar(state);
            select_profile(state, &next_active_id);
        }
        Err(err) => show_error_dialog(&parent, &err.localized(lang)),
    }
}

fn prompt_profile_name(
    parent: &impl IsA<gtk::Window>,
    lang: Language,
    title: &str,
    prompt: &str,
    initial_text: &str,
    confirm_label: &str,
) -> Option<String> {
    let dialog = gtk::Dialog::with_buttons(
        Some(title),
        Some(parent),
        gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
        &[
            (lang.dialog_cancel(), gtk::ResponseType::Cancel),
            (confirm_label, gtk::ResponseType::Ok),
        ],
    );
    dialog.set_default_response(gtk::ResponseType::Ok);

    let content = dialog.content_area();
    content.set_spacing(8);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);

    let label = gtk::Label::new(Some(prompt));
    label.set_halign(gtk::Align::Start);

    let entry = gtk::Entry::new();
    entry.set_text(initial_text);
    entry.set_activates_default(true);
    entry.set_width_chars(30);

    content.pack_start(&label, false, false, 0);
    content.pack_start(&entry, false, false, 0);
    content.show_all();

    let response = dialog.run();
    let value = entry.text().to_string();
    dialog.close();

    if response == gtk::ResponseType::Ok {
        Some(value)
    } else {
        None
    }
}

fn show_error_dialog(parent: &impl IsA<gtk::Window>, message: &str) {
    let dialog = gtk::MessageDialog::new(
        Some(parent),
        gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
        gtk::MessageType::Error,
        gtk::ButtonsType::Ok,
        message,
    );
    dialog.run();
    dialog.close();
}

fn move_active_profile(state: &Rc<RefCell<UiState>>, delta: isize) {
    let parent = dialog_parent(state);
    let (lang, result) = {
        let st = state.borrow();
        let mut cfg = st.config.borrow_mut();
        let active_id = cfg.active_profile_id.clone();
        let lang = cfg.resolved_language();
        let res = cfg.move_profile(&active_id, delta);
        (lang, res)
    };

    match result {
        Ok(true) => {
            rebuild_profile_bar(state);
            refresh_open_settings(state);
        }
        Ok(false) => {}
        Err(err) => show_error_dialog(&parent, &err.localized(lang)),
    }
}

fn clear_active_profile_cache(state: &Rc<RefCell<UiState>>) {
    let (active_id, profile_name, lang, maybe_wv) = {
        let st = state.borrow();
        let cfg = st.config.borrow();
        let id = cfg.active_profile_id.clone();
        let name = cfg
            .profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| id.clone());
        let wv = st.loaded_webviews.get(&id).cloned();
        (id, name, cfg.resolved_language(), wv)
    };

    let msg = lang.banner_cache_cleared(&profile_name);
    if let Some(wv) = maybe_wv {
        let state_done = Rc::clone(state);
        clear_webview_cache(
            &wv,
            active_id,
            Box::new(move || {
                show_info_banner(&state_done, &msg, None);
            }),
        );
    } else {
        AppConfig::clear_profile_cache_files(&active_id);
        show_info_banner(state, &msg, None);
    }
}

fn unload_inactive_profiles(state: &Rc<RefCell<UiState>>) {
    let (stack, removed_wvs, lang) = {
        let mut st = state.borrow_mut();
        let (active_id, lang) = {
            let cfg = st.config.borrow();
            (cfg.active_profile_id.clone(), cfg.resolved_language())
        };
        let inactive_ids: Vec<String> = st
            .loaded_webviews
            .keys()
            .filter(|id| *id != &active_id)
            .cloned()
            .collect();
        let mut removed = Vec::with_capacity(inactive_ids.len());
        for id in &inactive_ids {
            if let Some(wv) = st.loaded_webviews.remove(id) {
                removed.push(wv);
            }
            st.unread_counts.remove(id);
        }
        (st.stack.clone(), removed, lang)
    };

    let unloaded_count = removed_wvs.len();
    for wv in removed_wvs {
        stack.remove(&wv);
    }

    refresh_profile_labels_and_title(state);
    if unloaded_count > 0 {
        let msg = lang.banner_unloaded_inactive_profiles(unloaded_count);
        show_info_banner(state, &msg, None);
    } else {
        show_info_banner(state, lang.banner_no_inactive_profiles(), None);
    }
}

fn show_change_downloads_dialog(state: &Rc<RefCell<UiState>>) {
    let parent = dialog_parent(state);
    let (lang, current_base) = {
        let st = state.borrow();
        let cfg = st.config.borrow();
        (cfg.resolved_language(), cfg.resolved_download_base_dir())
    };

    let dialog = gtk::FileChooserDialog::new(
        Some(lang.dialog_select_downloads_title()),
        Some(&parent),
        gtk::FileChooserAction::SelectFolder,
    );
    dialog.add_button(lang.dialog_cancel(), gtk::ResponseType::Cancel);
    dialog.add_button(lang.dialog_reset_default(), gtk::ResponseType::Other(1));
    dialog.add_button(
        lang.dialog_select_downloads_confirm(),
        gtk::ResponseType::Accept,
    );
    dialog.set_default_response(gtk::ResponseType::Accept);
    let _ = dialog.set_current_folder(&current_base);

    let response = dialog.run();
    let selected = dialog.filename();
    dialog.close();

    let new_override = match response {
        gtk::ResponseType::Accept => match selected {
            Some(path) => Some(path),
            None => return,
        },
        gtk::ResponseType::Other(1) => None,
        _ => return,
    };

    let save_res = state
        .borrow()
        .config
        .borrow_mut()
        .set_download_base_dir(new_override);
    match save_res {
        Ok(()) => {
            let resolved = state.borrow().config.borrow().resolved_download_base_dir();
            let msg = lang.banner_downloads_updated(&resolved);
            show_info_banner(state, &msg, Some(resolved));
            refresh_open_settings(state);
        }
        Err(err) => show_error_dialog(&parent, &err.localized(lang)),
    }
}

fn reset_downloads_to_default(state: &Rc<RefCell<UiState>>) {
    let parent = dialog_parent(state);
    let (lang, save_res) = {
        let st = state.borrow();
        let mut cfg = st.config.borrow_mut();
        let lang = cfg.resolved_language();
        (lang, cfg.set_download_base_dir(None))
    };
    match save_res {
        Ok(()) => {
            let resolved = state.borrow().config.borrow().resolved_download_base_dir();
            let msg = lang.banner_downloads_updated(&resolved);
            show_info_banner(state, &msg, Some(resolved));
            refresh_open_settings(state);
        }
        Err(err) => show_error_dialog(&parent, &err.localized(lang)),
    }
}

fn toggle_autostart(state: &Rc<RefCell<UiState>>) {
    let (parent, lang) = {
        let st = state.borrow();
        let lang = st.config.borrow().resolved_language();
        (st.window.clone(), lang)
    };
    let next = !crate::autostart::is_enabled();
    match crate::autostart::set_enabled(next) {
        Ok(()) => {
            apply_language(state);
            let msg = if next {
                lang.banner_autostart_enabled()
            } else {
                lang.banner_autostart_disabled()
            };
            show_info_banner(state, msg, None);
        }
        Err(err) => show_error_dialog(&parent, &err),
    }
}

fn trigger_update_check(state: &Rc<RefCell<UiState>>, silent: bool) {
    let (in_progress_rc, lang) = {
        let st = state.borrow();
        let lang = st.config.borrow().resolved_language();
        (Rc::clone(&st.update_in_progress), lang)
    };
    if in_progress_rc.get() {
        return;
    }
    in_progress_rc.set(true);

    if !silent {
        show_banner_with_options(state, lang.banner_checking_updates(), None, false, false);
    }

    let (tx, rx) = async_channel::bounded::<UpdateCheckOutcome>(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(updater::check_for_update());
    });

    let state_clone = Rc::clone(state);
    glib::MainContext::default().spawn_local(async move {
        let outcome = rx.recv().await;
        let (lang, pending_rc, in_progress_rc) = {
            let st = state_clone.borrow();
            let lang = st.config.borrow().resolved_language();
            (
                lang,
                Rc::clone(&st.pending_update),
                Rc::clone(&st.update_in_progress),
            )
        };
        in_progress_rc.set(false);

        let Ok(outcome) = outcome else {
            return;
        };

        match outcome {
            UpdateCheckOutcome::Available(info) => {
                let msg = lang.banner_update_available(&info.version);
                *pending_rc.borrow_mut() = Some(info);
                show_banner_with_options(&state_clone, &msg, None, true, false);
            }
            UpdateCheckOutcome::UpToDate { current } => {
                *pending_rc.borrow_mut() = None;
                if !silent {
                    let msg = lang.banner_up_to_date(&current);
                    show_info_banner(&state_clone, &msg, None);
                }
            }
            UpdateCheckOutcome::Failed(err) => {
                if !silent {
                    let msg = lang.banner_update_failed(&err);
                    show_info_banner(&state_clone, &msg, None);
                }
            }
        }
    });
}

fn start_update_install(state: &Rc<RefCell<UiState>>) {
    let (info, lang, in_progress_rc) = {
        let st = state.borrow();
        let info = st.pending_update.borrow().clone();
        let lang = st.config.borrow().resolved_language();
        (info, lang, Rc::clone(&st.update_in_progress))
    };

    let Some(info) = info else {
        return;
    };
    if in_progress_rc.get() {
        return;
    }
    in_progress_rc.set(true);

    let dl_msg = lang.banner_downloading_update(&info.version);
    show_banner_with_options(state, &dl_msg, None, false, false);

    let (tx, rx) = async_channel::bounded::<UpdateInstallOutcome>(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(updater::download_and_install_update(&info));
    });

    let state_clone = Rc::clone(state);
    glib::MainContext::default().spawn_local(async move {
        let outcome = rx.recv().await;
        let (lang, in_progress_rc) = {
            let st = state_clone.borrow();
            let lang = st.config.borrow().resolved_language();
            (lang, Rc::clone(&st.update_in_progress))
        };
        in_progress_rc.set(false);

        let Ok(outcome) = outcome else {
            return;
        };

        match outcome {
            UpdateInstallOutcome::LinuxPackageInstalled { version } => {
                let msg = lang.banner_update_installed_restart(&version);
                show_banner_with_options(&state_clone, &msg, None, false, false);
            }
            UpdateInstallOutcome::LinuxManualInstall { file_path } => {
                let folder = file_path.parent().map(PathBuf::from);
                let msg = lang.banner_update_downloaded_manual(&file_path);
                show_banner_with_options(&state_clone, &msg, folder, false, false);
            }
            UpdateInstallOutcome::OpenReleasePage(url) => {
                open_external_url(&url);
                state_clone.borrow().info_bar.hide();
            }
            UpdateInstallOutcome::Failed(err) => {
                let msg = lang.banner_update_failed(&err);
                show_info_banner(&state_clone, &msg, None);
            }
        }
    });
}

fn toggle_auto_check_updates(state: &Rc<RefCell<UiState>>) {
    let (parent, lang, enabled, save_res) = {
        let st = state.borrow();
        let mut cfg = st.config.borrow_mut();
        cfg.auto_check_updates = !cfg.auto_check_updates;
        let next = cfg.auto_check_updates;
        let lang = cfg.resolved_language();
        (st.window.clone(), lang, next, cfg.save())
    };

    if let Err(err) = save_res {
        show_error_dialog(&parent, &err.localized(lang));
        return;
    }

    apply_language(state);
    let msg = if enabled {
        lang.banner_auto_check_updates_enabled()
    } else {
        lang.banner_auto_check_updates_disabled()
    };
    show_info_banner(state, msg, None);
}

fn refresh_open_settings(state: &Rc<RefCell<UiState>>) {
    let refresher = state.borrow().settings_refresher.clone();
    if let Some(refresh) = refresher {
        refresh();
    }
}

fn set_language_pref(state: &Rc<RefCell<UiState>>, lang: Language) {
    let parent = dialog_parent(state);
    let save_res = {
        let st = state.borrow();
        let mut cfg = st.config.borrow_mut();
        if cfg.language == Some(lang) {
            return;
        }
        cfg.language = Some(lang);
        cfg.save()
    };
    if let Err(err) = save_res {
        show_error_dialog(&parent, &err.localized(lang));
        return;
    }
    apply_language(state);
    show_info_banner(state, lang.banner_language_switched(), None);
}

fn open_settings_window(state: &Rc<RefCell<UiState>>) {
    if let Some(existing) = state.borrow().settings_window.clone() {
        refresh_open_settings(state);
        existing.present();
        return;
    }

    let parent = state.borrow().window.clone();
    let settings_win = gtk::Window::builder()
        .type_(gtk::WindowType::Toplevel)
        .default_width(520)
        .default_height(410)
        .resizable(false)
        .transient_for(&parent)
        .destroy_with_parent(true)
        .window_position(gtk::WindowPosition::CenterOnParent)
        .build();
    settings_win.style_context().add_class("settings-window");
    if let Ok(pixbuf) = gtk::gdk_pixbuf::Pixbuf::from_read(Cursor::new(APP_ICON_SVG)) {
        settings_win.set_icon(Some(&pixbuf));
    }

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(14);
    root.set_margin_end(14);

    let notebook = gtk::Notebook::new();
    notebook.set_vexpand(true);

    // Tab 1: General
    let general_box = gtk::Box::new(gtk::Orientation::Vertical, 14);
    general_box.set_margin_top(16);
    general_box.set_margin_bottom(16);
    general_box.set_margin_start(16);
    general_box.set_margin_end(16);

    let lang_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let lang_title = gtk::Label::new(None);
    lang_title.set_halign(gtk::Align::Start);
    let lang_btn_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let en_btn = gtk::Button::with_label("English");
    let id_btn = gtk::Button::with_label("Bahasa Indonesia");
    lang_btn_box.pack_start(&en_btn, false, false, 0);
    lang_btn_box.pack_start(&id_btn, false, false, 0);
    lang_row.pack_start(&lang_title, true, true, 0);
    lang_row.pack_end(&lang_btn_box, false, false, 0);

    let dl_col = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let dl_title = gtk::Label::new(None);
    dl_title.set_halign(gtk::Align::Start);
    let dl_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let dl_entry = gtk::Entry::new();
    dl_entry.set_editable(false);
    dl_entry.set_can_focus(false);
    let dl_change_btn = gtk::Button::new();
    let dl_reset_btn = gtk::Button::new();
    dl_row.pack_start(&dl_entry, true, true, 0);
    dl_row.pack_start(&dl_change_btn, false, false, 0);
    dl_row.pack_start(&dl_reset_btn, false, false, 0);
    dl_col.pack_start(&dl_title, false, false, 0);
    dl_col.pack_start(&dl_row, false, false, 0);

    let autostart_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let autostart_title = gtk::Label::new(None);
    autostart_title.set_halign(gtk::Align::Start);
    let autostart_switch = gtk::Switch::new();
    autostart_switch.set_valign(gtk::Align::Center);
    autostart_row.pack_start(&autostart_title, true, true, 0);
    autostart_row.pack_end(&autostart_switch, false, false, 0);

    let zoom_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let zoom_title = gtk::Label::new(None);
    zoom_title.set_halign(gtk::Align::Start);
    let zoom_out_btn = gtk::Button::with_label("-");
    let zoom_value_label = gtk::Label::new(None);
    zoom_value_label.set_width_chars(6);
    let zoom_in_btn = gtk::Button::with_label("+");
    let zoom_reset_btn = gtk::Button::new();
    zoom_row.pack_start(&zoom_title, true, true, 0);
    zoom_row.pack_end(&zoom_reset_btn, false, false, 0);
    zoom_row.pack_end(&zoom_in_btn, false, false, 0);
    zoom_row.pack_end(&zoom_value_label, false, false, 0);
    zoom_row.pack_end(&zoom_out_btn, false, false, 0);

    general_box.pack_start(&lang_row, false, false, 0);
    general_box.pack_start(&dl_col, false, false, 0);
    general_box.pack_start(&autostart_row, false, false, 0);
    general_box.pack_start(&zoom_row, false, false, 0);

    let general_tab_label = gtk::Label::new(None);
    notebook.append_page(&general_box, Some(&general_tab_label));

    // Tab 2: Profile
    let profile_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
    profile_box.set_margin_top(16);
    profile_box.set_margin_bottom(16);
    profile_box.set_margin_start(16);
    profile_box.set_margin_end(16);

    let active_profile_label = gtk::Label::new(None);
    active_profile_label.set_halign(gtk::Align::Start);
    let rename_btn = gtk::Button::new();
    let move_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let move_left_btn = gtk::Button::new();
    let move_right_btn = gtk::Button::new();
    move_row.set_homogeneous(true);
    move_row.pack_start(&move_left_btn, true, true, 0);
    move_row.pack_start(&move_right_btn, true, true, 0);
    let clear_cache_btn = gtk::Button::new();
    let unload_inactive_btn = gtk::Button::new();
    let remove_btn = gtk::Button::new();
    remove_btn.style_context().add_class("destructive-action");

    profile_box.pack_start(&active_profile_label, false, false, 4);
    profile_box.pack_start(&rename_btn, false, false, 0);
    profile_box.pack_start(&move_row, false, false, 0);
    profile_box.pack_start(&clear_cache_btn, false, false, 0);
    profile_box.pack_start(&unload_inactive_btn, false, false, 0);
    profile_box.pack_start(&remove_btn, false, false, 4);

    let profile_tab_label = gtk::Label::new(None);
    notebook.append_page(&profile_box, Some(&profile_tab_label));

    // Tab 3: Updates
    let updates_box = gtk::Box::new(gtk::Orientation::Vertical, 14);
    updates_box.set_margin_top(16);
    updates_box.set_margin_bottom(16);
    updates_box.set_margin_start(16);
    updates_box.set_margin_end(16);

    let updates_version_label = gtk::Label::new(None);
    updates_version_label.set_halign(gtk::Align::Start);

    let auto_updates_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let auto_updates_title = gtk::Label::new(None);
    auto_updates_title.set_halign(gtk::Align::Start);
    let auto_updates_switch = gtk::Switch::new();
    auto_updates_switch.set_valign(gtk::Align::Center);
    auto_updates_row.pack_start(&auto_updates_title, true, true, 0);
    auto_updates_row.pack_end(&auto_updates_switch, false, false, 0);

    let check_updates_btn = gtk::Button::new();
    check_updates_btn.style_context().add_class("suggested-action");
    check_updates_btn.set_halign(gtk::Align::Start);

    updates_box.pack_start(&updates_version_label, false, false, 0);
    updates_box.pack_start(&auto_updates_row, false, false, 0);
    updates_box.pack_start(&check_updates_btn, false, false, 4);

    let updates_tab_label = gtk::Label::new(None);
    notebook.append_page(&updates_box, Some(&updates_tab_label));

    // Tab 4: About
    let about_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    about_box.set_margin_top(20);
    about_box.set_margin_bottom(16);
    about_box.set_margin_start(16);
    about_box.set_margin_end(16);
    about_box.set_halign(gtk::Align::Center);
    about_box.set_valign(gtk::Align::Center);

    if let Ok(pb) = gtk::gdk_pixbuf::Pixbuf::from_read(Cursor::new(APP_ICON_SVG)) {
        if let Some(scaled) = pb.scale_simple(56, 56, gtk::gdk_pixbuf::InterpType::Bilinear) {
            let icon_img = gtk::Image::from_pixbuf(Some(&scaled));
            about_box.pack_start(&icon_img, false, false, 4);
        }
    }

    let about_name_label = gtk::Label::new(None);
    about_name_label.set_markup(&format!("<b>RustChat v{APP_VERSION}</b>"));
    let about_tagline_label = gtk::Label::new(None);
    about_tagline_label.set_justify(gtk::Justification::Center);

    let author_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    author_row.set_halign(gtk::Align::Center);
    let about_created_label = gtk::Label::new(None);
    let author_link_btn = gtk::Button::with_label(AUTHOR_HANDLE);
    author_link_btn.style_context().add_class("link-btn");
    author_row.pack_start(&about_created_label, false, false, 0);
    author_row.pack_start(&author_link_btn, false, false, 0);

    let about_meta_label = gtk::Label::new(None);
    about_meta_label.style_context().add_class("dim-label");

    let links_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    links_row.set_halign(gtk::Align::Center);
    let repo_btn = gtk::Button::new();
    let issues_btn = gtk::Button::new();
    links_row.pack_start(&repo_btn, false, false, 0);
    links_row.pack_start(&issues_btn, false, false, 0);

    about_box.pack_start(&about_name_label, false, false, 0);
    about_box.pack_start(&about_tagline_label, false, false, 0);
    about_box.pack_start(&author_row, false, false, 4);
    about_box.pack_start(&about_meta_label, false, false, 2);
    about_box.pack_start(&links_row, false, false, 8);

    let about_tab_label = gtk::Label::new(None);
    notebook.append_page(&about_box, Some(&about_tab_label));

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let close_btn = gtk::Button::new();
    footer.pack_end(&close_btn, false, false, 0);

    root.pack_start(&notebook, true, true, 0);
    root.pack_end(&footer, false, false, 0);
    settings_win.add(&root);

    let syncing = Rc::new(Cell::new(false));
    let refresher: Rc<dyn Fn()> = {
        let state = Rc::clone(state);
        let settings_win = settings_win.clone();
        let syncing = Rc::clone(&syncing);
        let en_btn = en_btn.clone();
        let id_btn = id_btn.clone();
        let dl_title = dl_title.clone();
        let dl_entry = dl_entry.clone();
        let dl_change_btn = dl_change_btn.clone();
        let dl_reset_btn = dl_reset_btn.clone();
        let lang_title = lang_title.clone();
        let autostart_title = autostart_title.clone();
        let autostart_switch = autostart_switch.clone();
        let zoom_title = zoom_title.clone();
        let zoom_value_label = zoom_value_label.clone();
        let zoom_reset_btn = zoom_reset_btn.clone();
        let general_tab_label = general_tab_label.clone();
        let profile_tab_label = profile_tab_label.clone();
        let updates_tab_label = updates_tab_label.clone();
        let about_tab_label = about_tab_label.clone();
        let active_profile_label = active_profile_label.clone();
        let rename_btn = rename_btn.clone();
        let move_left_btn = move_left_btn.clone();
        let move_right_btn = move_right_btn.clone();
        let clear_cache_btn = clear_cache_btn.clone();
        let unload_inactive_btn = unload_inactive_btn.clone();
        let remove_btn = remove_btn.clone();
        let updates_version_label = updates_version_label.clone();
        let auto_updates_title = auto_updates_title.clone();
        let auto_updates_switch = auto_updates_switch.clone();
        let check_updates_btn = check_updates_btn.clone();
        let about_tagline_label = about_tagline_label.clone();
        let about_created_label = about_created_label.clone();
        let about_meta_label = about_meta_label.clone();
        let repo_btn = repo_btn.clone();
        let issues_btn = issues_btn.clone();
        let close_btn = close_btn.clone();

        Rc::new(move || {
            let (lang, dl_dir, active_name, can_remove, auto_updates, zoom_pct) = {
                let st = state.borrow();
                let cfg = st.config.borrow();
                let active_id = &cfg.active_profile_id;
                let active_name = cfg
                    .profiles
                    .iter()
                    .find(|p| p.id == *active_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "Default".to_string());
                let zoom = st
                    .loaded_webviews
                    .get(active_id)
                    .map(|wv| wv.zoom_level())
                    .unwrap_or(1.0);
                (
                    cfg.resolved_language(),
                    cfg.resolved_download_base_dir(),
                    active_name,
                    cfg.profiles.len() > 1,
                    cfg.auto_check_updates,
                    (zoom * 100.0).round() as i32,
                )
            };

            settings_win.set_title(lang.settings_title());
            general_tab_label.set_text(lang.settings_tab_general());
            profile_tab_label.set_text(lang.settings_tab_profile());
            updates_tab_label.set_text(lang.settings_tab_updates());
            about_tab_label.set_text(lang.settings_tab_about());

            lang_title.set_text(lang.settings_language_label());
            if lang == Language::En {
                en_btn.style_context().add_class("suggested-action");
                id_btn.style_context().remove_class("suggested-action");
            } else {
                id_btn.style_context().add_class("suggested-action");
                en_btn.style_context().remove_class("suggested-action");
            }

            dl_title.set_text(lang.settings_downloads_label());
            dl_entry.set_text(&dl_dir.display().to_string());
            dl_change_btn.set_label(lang.menu_change_downloads());
            dl_reset_btn.set_label(lang.dialog_reset_default());

            autostart_title.set_text(lang.settings_autostart_label());
            zoom_title.set_text(lang.settings_zoom_label());
            zoom_value_label.set_text(&format!("{zoom_pct}%"));
            zoom_reset_btn.set_label(lang.settings_zoom_reset());

            active_profile_label.set_text(&lang.settings_active_profile_label(&active_name));
            rename_btn.set_label(lang.menu_rename_profile());
            move_left_btn.set_label(lang.menu_move_profile_left());
            move_right_btn.set_label(lang.menu_move_profile_right());
            clear_cache_btn.set_label(lang.menu_clear_cache());
            unload_inactive_btn.set_label(lang.menu_unload_inactive_profiles());
            remove_btn.set_label(lang.menu_remove_profile());
            remove_btn.set_sensitive(can_remove);

            updates_version_label.set_text(&lang.settings_version_label(APP_VERSION));
            auto_updates_title.set_text(lang.settings_auto_updates_label());
            check_updates_btn.set_label(lang.menu_check_updates());

            about_tagline_label.set_text(lang.about_tagline());
            about_created_label.set_text(lang.about_created_by());
            about_meta_label.set_text(&format!(
                "GTK3 + WebKit2GTK 4.1  |  {}",
                lang.about_license_label()
            ));
            repo_btn.set_label(lang.about_repo_btn());
            issues_btn.set_label(lang.about_issues_btn());
            close_btn.set_label(lang.settings_close());

            syncing.set(true);
            autostart_switch.set_active(crate::autostart::is_enabled());
            auto_updates_switch.set_active(auto_updates);
            syncing.set(false);
        })
    };

    {
        let mut st = state.borrow_mut();
        st.settings_window = Some(settings_win.clone());
        st.settings_refresher = Some(Rc::clone(&refresher));
    }
    refresher();

    {
        let state = Rc::clone(state);
        en_btn.connect_clicked(move |_| set_language_pref(&state, Language::En));
    }
    {
        let state = Rc::clone(state);
        id_btn.connect_clicked(move |_| set_language_pref(&state, Language::Id));
    }
    {
        let state = Rc::clone(state);
        dl_change_btn.connect_clicked(move |_| show_change_downloads_dialog(&state));
    }
    {
        let state = Rc::clone(state);
        dl_reset_btn.connect_clicked(move |_| reset_downloads_to_default(&state));
    }
    {
        let state = Rc::clone(state);
        let syncing = Rc::clone(&syncing);
        autostart_switch.connect_active_notify(move |sw| {
            if syncing.get() {
                return;
            }
            if sw.is_active() != crate::autostart::is_enabled() {
                toggle_autostart(&state);
                refresh_open_settings(&state);
            }
        });
    }
    {
        let state = Rc::clone(state);
        zoom_out_btn.connect_clicked(move |_| adjust_active_zoom(&state, -0.1));
    }
    {
        let state = Rc::clone(state);
        zoom_in_btn.connect_clicked(move |_| adjust_active_zoom(&state, 0.1));
    }
    {
        let state = Rc::clone(state);
        zoom_reset_btn.connect_clicked(move |_| reset_active_zoom(&state));
    }
    {
        let state = Rc::clone(state);
        rename_btn.connect_clicked(move |_| show_rename_profile_dialog(&state));
    }
    {
        let state = Rc::clone(state);
        move_left_btn.connect_clicked(move |_| move_active_profile(&state, -1));
    }
    {
        let state = Rc::clone(state);
        move_right_btn.connect_clicked(move |_| move_active_profile(&state, 1));
    }
    {
        let state = Rc::clone(state);
        clear_cache_btn.connect_clicked(move |_| clear_active_profile_cache(&state));
    }
    {
        let state = Rc::clone(state);
        unload_inactive_btn.connect_clicked(move |_| unload_inactive_profiles(&state));
    }
    {
        let state = Rc::clone(state);
        remove_btn.connect_clicked(move |_| show_remove_profile_dialog(&state));
    }
    {
        let state = Rc::clone(state);
        let syncing = Rc::clone(&syncing);
        auto_updates_switch.connect_active_notify(move |sw| {
            if syncing.get() {
                return;
            }
            let current = state.borrow().config.borrow().auto_check_updates;
            if sw.is_active() != current {
                toggle_auto_check_updates(&state);
            }
        });
    }
    {
        let state = Rc::clone(state);
        check_updates_btn.connect_clicked(move |_| trigger_update_check(&state, false));
    }
    author_link_btn.connect_clicked(|_| open_external_url(AUTHOR_GITHUB_URL));
    repo_btn.connect_clicked(|_| open_external_url(REPO_GITHUB_URL));
    issues_btn.connect_clicked(|_| open_external_url(ISSUES_GITHUB_URL));

    {
        let win = settings_win.clone();
        close_btn.connect_clicked(move |_| win.close());
    }
    settings_win.connect_key_press_event(|win, event| {
        if event.keyval() == gdk::keys::constants::Escape {
            win.close();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    {
        let state = Rc::clone(state);
        settings_win.connect_destroy(move |_| {
            let mut st = state.borrow_mut();
            st.settings_window = None;
            st.settings_refresher = None;
        });
    }

    settings_win.show_all();
    settings_win.present();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_theme_css_contains_headerbar_and_distinct_palettes() {
        let dark = theme_css(ThemeMode::Dark);
        let light = theme_css(ThemeMode::Light);

        assert!(dark.contains("headerbar"));
        assert!(dark.contains("background-image: none;"));
        assert!(dark.contains("#202c33"));
        assert!(dark.contains("placessidebar"));
        assert!(dark.contains("treeview.view"));
        assert!(dark.contains("filechooser"));
        assert!(dark.contains("notebook"));
        assert!(dark.contains("switch"));

        assert!(light.contains("headerbar"));
        assert!(light.contains("background-image: none;"));
        assert!(light.contains("#f0f2f5"));
        assert!(light.contains("placessidebar"));
        assert!(light.contains("treeview.view"));
        assert!(light.contains("filechooser"));
        assert!(light.contains("notebook"));
        assert!(light.contains("switch"));

        assert_ne!(dark, light);
    }
}
