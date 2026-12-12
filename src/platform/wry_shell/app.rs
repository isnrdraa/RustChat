use super::topbar::{topbar_html, TOPBAR_LOGICAL_HEIGHT};
use super::tray::{DesktopTray, TRAY_QUIT_ID, TRAY_TOGGLE_ID};
#[cfg(target_os = "windows")]
use crate::config::profile_data_dir;
use crate::config::{unique_download_path, AppConfig, ThemeMode};
use crate::i18n::Language;
use crate::updater::{self, UpdateCheckOutcome, UpdateInfo, UpdateInstallOutcome};
#[cfg(target_os = "macos")]
use crate::web_common::MACOS_USER_AGENT;
#[cfg(target_os = "windows")]
use crate::web_common::WINDOWS_USER_AGENT;
use crate::web_common::{
    background_throttle_script, is_whatsapp_internal_url, parse_unread_count, privacy_blur_script,
    render_app_icon_rgba, send_desktop_notification, theme_sync_script, WHATSAPP_URL,
};
use crate::CliOptions;
use serde::Deserialize;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
#[cfg(target_os = "macos")]
use std::io::Write;
#[cfg(target_os = "macos")]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::rc::Rc;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
#[cfg(target_os = "windows")]
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::{Icon, Theme, Window, WindowBuilder};
use tray_icon::menu::MenuEvent;
#[cfg(target_os = "macos")]
use tray_icon::menu::{Menu, PredefinedMenuItem, Submenu};
#[cfg(target_os = "windows")]
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::Threading::CreateMutexW;
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
};
#[cfg(target_os = "macos")]
use wry::{WebViewBuilderExtDarwin, WebViewExtDarwin};
#[cfg(target_os = "windows")]
use wry::{MemoryUsageLevel, WebViewExtWindows};
use wry::{NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "windows")]
const WINDOW_CLASS_NAME: &str = "id.rustchat.App";
#[cfg(target_os = "windows")]
const SINGLE_INSTANCE_MUTEX: &str = "Local\\id.rustchat.App";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug)]
pub enum AppEvent {
    TopbarIpc(String),
    WhatsAppIpc {
        profile_id: String,
        body: String,
    },
    TitleChanged {
        profile_id: String,
        title: String,
    },
    DownloadFinished {
        path: Option<PathBuf>,
        dir: PathBuf,
        success: bool,
    },
    TrayToggle,
    TrayQuit,
    #[cfg(target_os = "macos")]
    ActivateWindow,
    NotificationClicked(String),
    UpdateCheckFinished {
        outcome: UpdateCheckOutcome,
        silent: bool,
    },
    UpdateInstallFinished(UpdateInstallOutcome),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum TopbarMessage {
    SelectProfile { id: String },
    OpenAddModal,
    AddProfile { name: String },
    RenameProfile { name: String },
    RemoveProfile,
    Reload,
    ToggleBlur,
    ToggleTheme,
    OpenDownloads,
    OpenLastDownload,
    InstallUpdate,
    OpenSettings,
    SetLanguage { code: String },
    ChangeDownloads,
    ResetDownloads,
    ToggleAutostart,
    ToggleAutoUpdates,
    CheckUpdates,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    OpenRenameModal,
    OpenRemoveModal,
    MoveProfile { delta: isize },
    ClearCache,
    UnloadInactive,
    OpenExternalUrl { url: String },
    ModalExpand { open: bool },
    TopbarReady,
    Shortcut { action: String, index: Option<usize> },
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WhatsAppMessage {
    Notification { title: String, body: String },
    Shortcut { action: String, index: Option<usize> },
}

struct ProfileWebView {
    _context: WebContext,
    webview: WebView,
    zoom: f64,
}

struct AppState {
    window: Window,
    config: Rc<RefCell<AppConfig>>,
    topbar_webview: WebView,
    _topbar_context: WebContext,
    profile_views: HashMap<String, ProfileWebView>,
    unread_counts: HashMap<String, u32>,
    privacy_blur: bool,
    window_hidden: bool,
    modal_open: bool,
    settings_open: bool,
    last_download_dir: Option<PathBuf>,
    pending_update: Option<UpdateInfo>,
    update_in_progress: bool,
    tray: Option<DesktopTray>,
    #[cfg(target_os = "macos")]
    _app_menu: Option<Menu>,
    proxy: EventLoopProxy<AppEvent>,
    enable_devtools: bool,
}

pub fn run(opts: CliOptions) -> ExitCode {
    let _ = opts.disable_dmabuf;
    if activate_existing_instance() {
        return ExitCode::SUCCESS;
    }

    let mut cfg = AppConfig::load();
    if let Some(lang) = opts.initial_language {
        cfg.language = Some(lang);
    }
    let startup_lang = cfg.resolved_language();

    if let Some(ref query) = opts.initial_profile {
        if let Some(profile) = cfg.find_profile(query) {
            cfg.active_profile_id = profile.id.clone();
        } else {
            eprintln!("{}", startup_lang.warn_profile_not_found(query));
        }
    }

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    #[cfg(target_os = "macos")]
    spawn_macos_instance_listener(proxy.clone());

    #[cfg(target_os = "macos")]
    let app_menu = init_macos_app_menu();

    {
        let menu_proxy = proxy.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            let id = event.id.0;
            if id == TRAY_TOGGLE_ID {
                let _ = menu_proxy.send_event(AppEvent::TrayToggle);
            } else if id == TRAY_QUIT_ID {
                let _ = menu_proxy.send_event(AppEvent::TrayQuit);
            }
        })));
    }

    let window_icon = Icon::from_rgba(render_app_icon_rgba(64, false), 64, 64).ok();
    let window_builder = WindowBuilder::new()
        .with_title("RustChat")
        .with_inner_size(LogicalSize::new(cfg.window_width, cfg.window_height))
        .with_window_icon(window_icon)
        .with_theme(Some(to_tao_theme(cfg.theme)))
        .with_visible(!opts.start_minimized);
    #[cfg(target_os = "windows")]
    let window_builder = window_builder.with_window_classname(WINDOW_CLASS_NAME);
    let window = window_builder
        .build(&event_loop)
        .expect("Failed to create application window");

    let mut tray = if opts.enable_tray {
        match DesktopTray::spawn(startup_lang, proxy.clone()) {
            Ok(t) => Some(t),
            Err(err) => {
                eprintln!("{err}");
                None
            }
        }
    } else {
        None
    };

    if opts.start_minimized {
        if let Some(ref mut t) = tray {
            t.set_window_visible(false);
        } else {
            window.set_visible(true);
        }
    }

    let started_hidden = opts.start_minimized && tray.is_some();

    #[cfg(target_os = "windows")]
    let mut topbar_context = {
        let ui_shell_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("rustchat")
            .join("ui-shell");
        let _ = fs::create_dir_all(&ui_shell_dir);
        WebContext::new(Some(ui_shell_dir))
    };
    #[cfg(not(target_os = "windows"))]
    let mut topbar_context = WebContext::new(None);

    let topbar_proxy = proxy.clone();
    let topbar_rect = compute_topbar_rect(&window, false);
    let topbar_webview = WebViewBuilder::new_with_web_context(&mut topbar_context)
        .with_html(topbar_html())
        .with_bounds(topbar_rect)
        .with_background_color(theme_bg_rgba(cfg.theme))
        .with_ipc_handler(move |req| {
            let _ = topbar_proxy.send_event(AppEvent::TopbarIpc(req.body().clone()));
        })
        .build_as_child(&window)
        .expect("Failed to build topbar WebView");

    let active_id = cfg.active_profile_id.clone();
    let mut state = AppState {
        window,
        config: Rc::new(RefCell::new(cfg)),
        topbar_webview,
        _topbar_context: topbar_context,
        profile_views: HashMap::new(),
        unread_counts: HashMap::new(),
        privacy_blur: false,
        window_hidden: started_hidden,
        modal_open: false,
        settings_open: false,
        last_download_dir: None,
        pending_update: None,
        update_in_progress: false,
        tray,
        #[cfg(target_os = "macos")]
        _app_menu: app_menu,
        proxy: proxy.clone(),
        enable_devtools: opts.enable_devtools,
    };

    select_profile(&mut state, &active_id);
    push_topbar_state(&state, None, false);

    if state.config.borrow().auto_check_updates {
        let upd_proxy = proxy;
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let outcome = updater::check_for_update();
            let _ = upd_proxy.send_event(AppEvent::UpdateCheckFinished {
                outcome,
                silent: true,
            });
        });
    }

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                save_window_size(&state);
                if state.tray.is_some() {
                    set_background_throttled(&mut state, true);
                    state.window.set_visible(false);
                    if let Some(ref mut tray) = state.tray {
                        tray.set_window_visible(false);
                    }
                } else {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                relayout_webviews(&state);
            }
            Event::UserEvent(app_event) => match app_event {
                AppEvent::TopbarIpc(raw) => handle_topbar_ipc(&mut state, &raw),
                AppEvent::WhatsAppIpc { profile_id, body } => {
                    handle_whatsapp_ipc(&mut state, &profile_id, &body);
                }
                AppEvent::TitleChanged { profile_id, title } => {
                    let next = parse_unread_count(&title).filter(|&n| n > 0);
                    let prev = state.unread_counts.get(&profile_id).copied();
                    if prev != next {
                        match next {
                            Some(n) => {
                                state.unread_counts.insert(profile_id, n);
                            }
                            None => {
                                state.unread_counts.remove(&profile_id);
                            }
                        }
                        sync_window_title_and_tray(&mut state);
                        push_topbar_state(&state, None, false);
                    }
                }
                AppEvent::DownloadFinished { path, dir, success } => {
                    let lang = state.config.borrow().resolved_language();
                    let engine = if cfg!(target_os = "macos") {
                        "WKWebView"
                    } else {
                        "WebView2"
                    };
                    let msg = if success {
                        match path {
                            Some(ref p) => lang.download_saved(p),
                            None => lang.download_finished_in(&dir),
                        }
                    } else {
                        lang.download_failed(engine)
                    };
                    if success {
                        state.last_download_dir = Some(dir);
                    }
                    push_topbar_state(&state, Some(&msg), success);
                }
                AppEvent::TrayToggle => {
                    let visible = state.window.is_visible();
                    if visible {
                        set_background_throttled(&mut state, true);
                        state.window.set_visible(false);
                        if let Some(ref mut tray) = state.tray {
                            tray.set_window_visible(false);
                        }
                    } else {
                        show_and_focus_window(&mut state);
                    }
                }
                AppEvent::TrayQuit => {
                    save_window_size(&state);
                    *control_flow = ControlFlow::Exit;
                }
                #[cfg(target_os = "macos")]
                AppEvent::ActivateWindow => show_and_focus_window(&mut state),
                AppEvent::NotificationClicked(profile_id) => {
                    show_and_focus_window(&mut state);
                    let exists = state
                        .config
                        .borrow()
                        .profiles
                        .iter()
                        .any(|p| p.id == profile_id);
                    if exists {
                        select_profile(&mut state, &profile_id);
                        push_topbar_state(&state, None, false);
                    }
                }
                AppEvent::UpdateCheckFinished { outcome, silent } => {
                    handle_update_check_finished(&mut state, outcome, silent);
                }
                AppEvent::UpdateInstallFinished(outcome) => {
                    state.update_in_progress = false;
                    match outcome {
                        #[cfg(target_os = "windows")]
                        UpdateInstallOutcome::WindowsInstallerLaunched => {
                            save_window_size(&state);
                            *control_flow = ControlFlow::Exit;
                        }
                        #[cfg(target_os = "macos")]
                        UpdateInstallOutcome::MacOsDmgOpened { file_path } => {
                            let msg = state
                                .config
                                .borrow()
                                .resolved_language()
                                .banner_update_dmg_opened(&file_path);
                            push_topbar_state(&state, Some(&msg), false);
                        }
                        UpdateInstallOutcome::OpenReleasePage(url) => {
                            open_external_url(&url);
                            push_topbar_state(&state, None, false);
                        }
                        UpdateInstallOutcome::Failed(err) => {
                            let msg = state
                                .config
                                .borrow()
                                .resolved_language()
                                .banner_update_failed(&err);
                            push_topbar_state(&state, Some(&msg), false);
                        }
                    }
                }
            },
            #[cfg(target_os = "macos")]
            Event::Reopen {
                has_visible_windows,
                ..
            } => {
                if !has_visible_windows {
                    show_and_focus_window(&mut state);
                }
            }
            _ => {}
        }
    });
}

#[cfg(target_os = "windows")]
fn activate_existing_instance() -> bool {
    let mutex_name = to_wide_null(SINGLE_INSTANCE_MUTEX);
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
    if handle.is_null() {
        return false;
    }

    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let class_name = to_wide_null(WINDOW_CLASS_NAME);
        let hwnd = unsafe { FindWindowW(class_name.as_ptr(), std::ptr::null()) };
        if !hwnd.is_null() {
            unsafe {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
        return true;
    }

    // Keep the mutex handle alive for the lifetime of the process.
    let _ = Box::leak(Box::new(handle as usize));
    false
}

#[cfg(target_os = "windows")]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "macos")]
fn macos_instance_socket_path() -> PathBuf {
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
    let sanitized: String = user
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    std::env::temp_dir().join(format!("id.rustchat.App.{sanitized}.sock"))
}

#[cfg(target_os = "macos")]
fn activate_existing_instance() -> bool {
    let sock_path = macos_instance_socket_path();
    if let Ok(mut stream) = UnixStream::connect(&sock_path) {
        let _ = stream.write_all(b"activate\n");
        return true;
    }
    false
}

#[cfg(target_os = "macos")]
fn spawn_macos_instance_listener(proxy: EventLoopProxy<AppEvent>) {
    let sock_path = macos_instance_socket_path();
    let _ = fs::remove_file(&sock_path);
    match UnixListener::bind(&sock_path) {
        Ok(listener) => {
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    if stream.is_ok() {
                        let _ = proxy.send_event(AppEvent::ActivateWindow);
                    }
                }
            });
        }
        Err(err) => {
            eprintln!("Failed to bind single-instance socket: {err}");
        }
    }
}

#[cfg(target_os = "macos")]
fn init_macos_app_menu() -> Option<Menu> {
    let app_menu = Submenu::with_items(
        "RustChat",
        true,
        &[
            &PredefinedMenuItem::about(None, None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::services(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(None),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::quit(None),
        ],
    )
    .ok()?;

    let edit_menu = Submenu::with_items(
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(None),
            &PredefinedMenuItem::redo(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::select_all(None),
        ],
    )
    .ok()?;

    let window_menu = Submenu::with_items(
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(None),
            &PredefinedMenuItem::maximize(None),
            &PredefinedMenuItem::fullscreen(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::close_window(None),
        ],
    )
    .ok()?;

    let menu = Menu::with_items(&[&app_menu, &edit_menu, &window_menu]).ok()?;
    menu.init_for_nsapp();
    Some(menu)
}

fn show_and_focus_window(state: &mut AppState) {
    set_background_throttled(state, false);
    state.window.set_visible(true);
    state.window.set_focus();
    if let Some(ref mut tray) = state.tray {
        tray.set_window_visible(true);
    }
}

fn set_background_throttled(state: &mut AppState, paused: bool) {
    state.window_hidden = paused;
    let script = background_throttle_script(paused);
    for pv in state.profile_views.values() {
        let _ = pv.webview.evaluate_script(&script);
    }
    sync_profile_memory_levels(state);
}

#[cfg(target_os = "windows")]
fn sync_profile_memory_levels(state: &AppState) {
    let active_id = state.config.borrow().active_profile_id.clone();
    for (id, pv) in &state.profile_views {
        let level = if !state.window_hidden && id == &active_id {
            MemoryUsageLevel::Normal
        } else {
            MemoryUsageLevel::Low
        };
        let _ = pv.webview.set_memory_usage_level(level);
    }
    let topbar_level = if state.window_hidden {
        MemoryUsageLevel::Low
    } else {
        MemoryUsageLevel::Normal
    };
    let _ = state.topbar_webview.set_memory_usage_level(topbar_level);
}

#[cfg(not(target_os = "windows"))]
fn sync_profile_memory_levels(state: &AppState) {
    let _ = (state, state.window_hidden);
}

fn to_tao_theme(theme: ThemeMode) -> Theme {
    match theme {
        ThemeMode::Dark => Theme::Dark,
        ThemeMode::Light => Theme::Light,
    }
}

fn theme_bg_rgba(theme: ThemeMode) -> wry::RGBA {
    match theme {
        ThemeMode::Dark => (17, 27, 33, 255),
        ThemeMode::Light => (255, 255, 255, 255),
    }
}

fn topbar_physical_height(window: &Window) -> i32 {
    (TOPBAR_LOGICAL_HEIGHT * window.scale_factor()).round() as i32
}

fn compute_topbar_rect(window: &Window, modal_open: bool) -> Rect {
    let size = window.inner_size();
    let height = if modal_open {
        size.height
    } else {
        topbar_physical_height(window).max(1) as u32
    };
    Rect {
        position: wry::dpi::PhysicalPosition::new(0, 0).into(),
        size: wry::dpi::PhysicalSize::new(size.width.max(1), height.max(1)).into(),
    }
}

fn compute_content_rect(window: &Window) -> Rect {
    let size = window.inner_size();
    let bar_h = topbar_physical_height(window).max(1);
    let content_h = (size.height as i32 - bar_h).max(1) as u32;
    Rect {
        position: wry::dpi::PhysicalPosition::new(0, bar_h).into(),
        size: wry::dpi::PhysicalSize::new(size.width.max(1), content_h).into(),
    }
}

fn relayout_webviews(state: &AppState) {
    let _ = state
        .topbar_webview
        .set_bounds(compute_topbar_rect(&state.window, state.modal_open));
    let content_rect = compute_content_rect(&state.window);
    let active_id = state.config.borrow().active_profile_id.clone();
    for (id, pv) in &state.profile_views {
        let _ = pv.webview.set_bounds(content_rect);
        let _ = pv.webview.set_visible(!state.modal_open && id == &active_id);
    }
}

fn select_profile(state: &mut AppState, profile_id: &str) {
    if !state.profile_views.contains_key(profile_id) {
        let created = create_profile_webview(state, profile_id);
        state.profile_views.insert(profile_id.to_string(), created);
    }

    for (id, pv) in &state.profile_views {
        let _ = pv.webview.set_visible(!state.modal_open && id == profile_id);
    }

    {
        let mut cfg = state.config.borrow_mut();
        if cfg.active_profile_id != profile_id {
            cfg.active_profile_id = profile_id.to_string();
            let lang = cfg.resolved_language();
            if let Err(err) = cfg.save() {
                eprintln!("{}", err.localized(lang));
            }
        }
    }

    sync_window_title_and_tray(state);
    sync_profile_memory_levels(state);
}

fn create_profile_webview(state: &AppState, profile_id: &str) -> ProfileWebView {
    #[cfg(target_os = "windows")]
    let mut context = {
        let data_dir = profile_data_dir(profile_id);
        let _ = fs::create_dir_all(&data_dir);
        WebContext::new(Some(data_dir))
    };
    #[cfg(not(target_os = "windows"))]
    let mut context = WebContext::new(None);

    let (theme, blur) = (state.config.borrow().theme, state.privacy_blur);
    let init_js = build_whatsapp_init_script(theme, blur);

    let pid_ipc = profile_id.to_string();
    let proxy_ipc = state.proxy.clone();

    let pid_title = profile_id.to_string();
    let proxy_title = state.proxy.clone();

    let pid_dl = profile_id.to_string();
    let cfg_dl = Rc::clone(&state.config);
    let proxy_dl = state.proxy.clone();
    let last_dl_dir = Rc::new(RefCell::new(None::<PathBuf>));
    let last_dl_dir_done = Rc::clone(&last_dl_dir);

    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(WHATSAPP_URL)
        .with_devtools(state.enable_devtools)
        .with_back_forward_navigation_gestures(false)
        .with_background_color(theme_bg_rgba(theme))
        .with_bounds(compute_content_rect(&state.window))
        .with_initialization_script(init_js);

    #[cfg(target_os = "windows")]
    let builder = builder.with_user_agent(WINDOWS_USER_AGENT);
    #[cfg(target_os = "macos")]
    let builder = builder
        .with_user_agent(MACOS_USER_AGENT)
        .with_data_store_identifier(crate::config::profile_data_store_uuid(profile_id));

    let webview = builder
        .with_navigation_handler(|url| {
            if is_whatsapp_internal_url(&url) {
                true
            } else {
                open_external_url(&url);
                false
            }
        })
        .with_new_window_req_handler(|url, _| {
            if !url.is_empty() {
                open_external_url(&url);
            }
            NewWindowResponse::Deny
        })
        .with_download_started_handler(move |_uri, dest_path| {
            let dl_dir = cfg_dl.borrow().profile_download_dir(&pid_dl);
            if let Err(err) = fs::create_dir_all(&dl_dir) {
                eprintln!(
                    "Failed to create download folder {}: {err}",
                    dl_dir.display()
                );
                return false;
            }
            let suggested = dest_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("download");
            let target = unique_download_path(&dl_dir, suggested);
            *dest_path = target;
            *last_dl_dir.borrow_mut() = Some(dl_dir);
            true
        })
        .with_download_completed_handler(move |_uri, path, success| {
            let dir = last_dl_dir_done
                .borrow()
                .clone()
                .unwrap_or_else(crate::config::default_download_base_dir);
            let _ = proxy_dl.send_event(AppEvent::DownloadFinished { path, dir, success });
        })
        .with_document_title_changed_handler(move |title| {
            let _ = proxy_title.send_event(AppEvent::TitleChanged {
                profile_id: pid_title.clone(),
                title,
            });
        })
        .with_ipc_handler(move |req| {
            let _ = proxy_ipc.send_event(AppEvent::WhatsAppIpc {
                profile_id: pid_ipc.clone(),
                body: req.body().clone(),
            });
        })
        .build_as_child(&state.window)
        .expect("Failed to create profile WebView2");

    ProfileWebView {
        _context: context,
        webview,
        zoom: 1.0,
    }
}

fn build_whatsapp_init_script(theme: ThemeMode, privacy_blur: bool) -> String {
    let theme_js = theme_sync_script(theme, false);
    let blur_js = if privacy_blur {
        privacy_blur_script(true)
    } else {
        String::new()
    };

    format!(
        r#"(function() {{
  if (window.__rustchatInit) return;
  window.__rustchatInit = true;

  var NativeNotification = window.Notification;
  if (NativeNotification) {{
    var WrappedNotification = function(title, options) {{
      var body = (options && options.body) ? String(options.body) : '';
      try {{
        window.ipc.postMessage(JSON.stringify({{
          type: 'notification',
          title: String(title || ''),
          body: body
        }}));
      }} catch (_) {{}}
      return {{ close: function() {{}} }};
    }};
    WrappedNotification.permission = 'granted';
    WrappedNotification.requestPermission = function(cb) {{
      if (typeof cb === 'function') cb('granted');
      return Promise.resolve('granted');
    }};
    window.Notification = WrappedNotification;
  }}

  window.addEventListener('keydown', function(e) {{
    if (e.key === 'F5') {{
      e.preventDefault();
      window.ipc.postMessage(JSON.stringify({{ type: 'shortcut', action: 'reload' }}));
      return;
    }}
    var isMac = /Mac|iPhone|iPad|iPod/i.test(navigator.platform || '');
    var modKey = isMac ? e.metaKey : e.ctrlKey;
    if (!modKey) return;
    if (e.shiftKey && (e.key === 'b' || e.key === 'B')) {{
      e.preventDefault();
      window.ipc.postMessage(JSON.stringify({{ type: 'shortcut', action: 'toggle_blur' }}));
    }} else if (e.key >= '1' && e.key <= '9') {{
      e.preventDefault();
      window.ipc.postMessage(JSON.stringify({{
        type: 'shortcut',
        action: 'profile_index',
        index: parseInt(e.key, 10) - 1
      }}));
    }} else if (e.key === 'r' || e.key === 'R') {{
      e.preventDefault();
      window.ipc.postMessage(JSON.stringify({{ type: 'shortcut', action: 'reload' }}));
    }} else if (e.key === '+' || e.key === '=') {{
      e.preventDefault();
      window.ipc.postMessage(JSON.stringify({{ type: 'shortcut', action: 'zoom_in' }}));
    }} else if (e.key === '-') {{
      e.preventDefault();
      window.ipc.postMessage(JSON.stringify({{ type: 'shortcut', action: 'zoom_out' }}));
    }} else if (e.key === '0') {{
      e.preventDefault();
      window.ipc.postMessage(JSON.stringify({{ type: 'shortcut', action: 'zoom_reset' }}));
    }} else if (e.key === 'q' || e.key === 'Q') {{
      e.preventDefault();
      window.ipc.postMessage(JSON.stringify({{ type: 'shortcut', action: 'quit' }}));
    }}
  }}, true);
}})();
{theme_js}
{blur_js}"#
    )
}

fn handle_topbar_ipc(state: &mut AppState, raw: &str) {
    let Ok(msg) = serde_json::from_str::<TopbarMessage>(raw) else {
        return;
    };

    match msg {
        TopbarMessage::SelectProfile { id } => {
            select_profile(state, &id);
            push_topbar_state(state, None, false);
        }
        TopbarMessage::OpenAddModal => {
            let lang = state.config.borrow().resolved_language();
            open_modal(
                state,
                json!({
                    "kind": "add",
                    "title": lang.dialog_add_title(),
                    "body": lang.dialog_add_prompt(),
                    "showInput": true,
                    "initialValue": "",
                    "showCancel": true,
                    "cancelLabel": lang.dialog_cancel(),
                    "confirmLabel": lang.dialog_add_confirm(),
                    "danger": false
                }),
            );
        }
        TopbarMessage::AddProfile { name } => {
            let lang = state.config.borrow().resolved_language();
            let res = state.config.borrow_mut().add_profile(&name);
            match res {
                Ok(profile) => {
                    select_profile(state, &profile.id);
                    push_topbar_state(state, None, false);
                }
                Err(err) => show_error_modal(state, &err.localized(lang)),
            }
        }
        TopbarMessage::RenameProfile { name } => {
            let (active_id, lang) = {
                let cfg = state.config.borrow();
                (cfg.active_profile_id.clone(), cfg.resolved_language())
            };
            let res = state
                .config
                .borrow_mut()
                .rename_profile(&active_id, &name);
            match res {
                Ok(()) => {
                    sync_window_title_and_tray(state);
                    push_topbar_state(state, None, false);
                }
                Err(err) => show_error_modal(state, &err.localized(lang)),
            }
        }
        TopbarMessage::RemoveProfile => {
            let (active_id, lang) = {
                let cfg = state.config.borrow();
                (cfg.active_profile_id.clone(), cfg.resolved_language())
            };
            let res = state.config.borrow_mut().remove_profile(&active_id);
            match res {
                Ok(_) => {
                    state.profile_views.remove(&active_id);
                    state.unread_counts.remove(&active_id);
                    AppConfig::delete_profile_storage(&active_id);
                    #[cfg(target_os = "macos")]
                    WebView::remove_data_store(
                        &crate::config::profile_data_store_uuid(&active_id),
                        |_| {},
                    );
                    let next_id = state.config.borrow().active_profile_id.clone();
                    select_profile(state, &next_id);
                    push_topbar_state(state, None, false);
                }
                Err(err) => show_error_modal(state, &err.localized(lang)),
            }
        }
        TopbarMessage::Reload => reload_active(state),
        TopbarMessage::ToggleBlur => toggle_blur(state),
        TopbarMessage::ToggleTheme => toggle_theme(state),
        TopbarMessage::OpenDownloads => {
            let dir = {
                let cfg = state.config.borrow();
                cfg.profile_download_dir(&cfg.active_profile_id)
            };
            open_directory(&dir);
        }
        TopbarMessage::OpenLastDownload => {
            if let Some(ref dir) = state.last_download_dir {
                open_directory(dir);
            }
        }
        TopbarMessage::InstallUpdate => start_update_install(state),
        TopbarMessage::OpenSettings => open_settings(state),
        TopbarMessage::SetLanguage { code } => {
            let Some(next) = Language::from_str_code(&code) else {
                return;
            };
            let save_res = {
                let mut cfg = state.config.borrow_mut();
                if cfg.language == Some(next) {
                    return;
                }
                cfg.language = Some(next);
                cfg.save()
            };
            if let Err(err) = save_res {
                show_error_modal(state, &err.localized(next));
                return;
            }
            if let Some(ref mut tray) = state.tray {
                tray.set_language(next);
            }
            push_topbar_state(state, Some(next.banner_language_switched()), false);
            refresh_settings_if_open(state);
        }
        TopbarMessage::ChangeDownloads => choose_downloads_folder(state),
        TopbarMessage::ResetDownloads => reset_downloads_folder(state),
        TopbarMessage::ToggleAutostart => toggle_autostart(state),
        TopbarMessage::ToggleAutoUpdates => toggle_auto_check_updates(state),
        TopbarMessage::CheckUpdates => trigger_update_check(state, false),
        TopbarMessage::ZoomIn => adjust_zoom(state, 0.1),
        TopbarMessage::ZoomOut => adjust_zoom(state, -0.1),
        TopbarMessage::ZoomReset => reset_zoom(state),
        TopbarMessage::OpenRenameModal => show_rename_modal(state),
        TopbarMessage::OpenRemoveModal => show_remove_modal(state),
        TopbarMessage::MoveProfile { delta } => move_active_profile(state, delta),
        TopbarMessage::ClearCache => clear_active_profile_cache(state),
        TopbarMessage::UnloadInactive => unload_inactive_profiles(state),
        TopbarMessage::OpenExternalUrl { url } => {
            if matches!(
                url.as_str(),
                "https://github.com/isnrdraa"
                    | "https://github.com/isnrdraa/RustChat"
                    | "https://github.com/isnrdraa/RustChat/issues"
            ) {
                open_external_url(&url);
            }
        }
        TopbarMessage::ModalExpand { open } => {
            state.modal_open = open;
            if !open {
                state.settings_open = false;
            }
            relayout_webviews(state);
            if !open {
                let active_id = state.config.borrow().active_profile_id.clone();
                if let Some(pv) = state.profile_views.get(&active_id) {
                    let _ = pv.webview.focus();
                }
            }
        }
        TopbarMessage::TopbarReady => push_topbar_state(state, None, false),
        TopbarMessage::Shortcut { action, index } => handle_shortcut(state, &action, index),
    }
}

fn handle_whatsapp_ipc(state: &mut AppState, profile_id: &str, raw: &str) {
    let Ok(msg) = serde_json::from_str::<WhatsAppMessage>(raw) else {
        return;
    };

    match msg {
        WhatsAppMessage::Notification { title, body } => {
            let (profile_name, lang) = {
                let cfg = state.config.borrow();
                let name = cfg
                    .profiles
                    .iter()
                    .find(|p| p.id == profile_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| profile_id.to_string());
                (name, cfg.resolved_language())
            };
            let resolved_title = if title.trim().is_empty() {
                lang.notif_new_message().to_string()
            } else {
                title
            };
            let (tx, rx) = async_channel::unbounded::<String>();
            send_desktop_notification(
                profile_id.to_string(),
                &profile_name,
                &resolved_title,
                &body,
                lang.notif_open_action(),
                tx,
            );
            let proxy = state.proxy.clone();
            std::thread::spawn(move || {
                if let Ok(clicked_pid) = rx.recv_blocking() {
                    let _ = proxy.send_event(AppEvent::NotificationClicked(clicked_pid));
                }
            });
        }
        WhatsAppMessage::Shortcut { action, index } => handle_shortcut(state, &action, index),
    }
}

fn handle_shortcut(state: &mut AppState, action: &str, index: Option<usize>) {
    match action {
        "profile_index" => {
            if let Some(idx) = index {
                let target = state
                    .config
                    .borrow()
                    .profiles
                    .get(idx)
                    .map(|p| p.id.clone());
                if let Some(id) = target {
                    select_profile(state, &id);
                    push_topbar_state(state, None, false);
                }
            }
        }
        "reload" => reload_active(state),
        "toggle_blur" => toggle_blur(state),
        "zoom_in" => adjust_zoom(state, 0.1),
        "zoom_out" => adjust_zoom(state, -0.1),
        "zoom_reset" => reset_zoom(state),
        "quit" => {
            let _ = state.proxy.send_event(AppEvent::TrayQuit);
        }
        _ => {}
    }
}

fn show_rename_modal(state: &mut AppState) {
    let (lang, current_name) = {
        let cfg = state.config.borrow();
        let name = cfg
            .profiles
            .iter()
            .find(|p| p.id == cfg.active_profile_id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        (cfg.resolved_language(), name)
    };
    open_modal(
        state,
        json!({
            "kind": "rename",
            "title": lang.dialog_rename_title(),
            "body": lang.dialog_rename_prompt(),
            "showInput": true,
            "initialValue": current_name,
            "showCancel": true,
            "cancelLabel": lang.dialog_cancel(),
            "confirmLabel": lang.dialog_rename_confirm(),
            "danger": false
        }),
    );
}

fn show_remove_modal(state: &mut AppState) {
    let (lang, count, name, dl_dir) = {
        let cfg = state.config.borrow();
        let id = &cfg.active_profile_id;
        let name = cfg
            .profiles
            .iter()
            .find(|p| p.id == *id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| id.clone());
        (
            cfg.resolved_language(),
            cfg.profiles.len(),
            name,
            cfg.profile_download_dir(id),
        )
    };
    if count <= 1 {
        show_error_modal(state, lang.err_min_one_profile());
        return;
    }
    open_modal(
        state,
        json!({
            "kind": "remove",
            "title": lang.dialog_remove_title(&name),
            "body": lang.dialog_remove_body(&dl_dir),
            "showInput": false,
            "initialValue": "",
            "showCancel": true,
            "cancelLabel": lang.dialog_cancel(),
            "confirmLabel": lang.dialog_remove_confirm(),
            "danger": true
        }),
    );
}

fn move_active_profile(state: &mut AppState, delta: isize) {
    let (lang, res) = {
        let mut cfg = state.config.borrow_mut();
        let active_id = cfg.active_profile_id.clone();
        let lang = cfg.resolved_language();
        (lang, cfg.move_profile(&active_id, delta))
    };
    match res {
        Ok(true) => {
            push_topbar_state(state, None, false);
            refresh_settings_if_open(state);
        }
        Ok(false) => {}
        Err(err) => show_error_modal(state, &err.localized(lang)),
    }
}

fn clear_active_profile_cache(state: &mut AppState) {
    let (active_id, profile_name, lang) = {
        let cfg = state.config.borrow();
        let id = cfg.active_profile_id.clone();
        let name = cfg
            .profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| id.clone());
        (id, name, cfg.resolved_language())
    };

    AppConfig::clear_profile_cache_files(&active_id);
    reload_active(state);
    let msg = lang.banner_cache_cleared(&profile_name);
    push_topbar_state(state, Some(&msg), false);
}

fn unload_inactive_profiles(state: &mut AppState) {
    let (active_id, lang) = {
        let cfg = state.config.borrow();
        (cfg.active_profile_id.clone(), cfg.resolved_language())
    };
    let unloaded_count = state
        .profile_views
        .keys()
        .filter(|id| *id != &active_id)
        .count();
    state.profile_views.retain(|id, _| id == &active_id);
    state.unread_counts.retain(|id, _| id == &active_id);
    sync_window_title_and_tray(state);

    if unloaded_count > 0 {
        let msg = lang.banner_unloaded_inactive_profiles(unloaded_count);
        push_topbar_state(state, Some(&msg), false);
    } else {
        push_topbar_state(state, Some(lang.banner_no_inactive_profiles()), false);
    }
    refresh_settings_if_open(state);
}

fn choose_downloads_folder(state: &mut AppState) {
    let (lang, current_base) = {
        let cfg = state.config.borrow();
        (cfg.resolved_language(), cfg.resolved_download_base_dir())
    };

    let mut dialog = rfd::FileDialog::new()
        .set_title(lang.dialog_select_downloads_title())
        .set_parent(&state.window);
    if current_base.exists() {
        dialog = dialog.set_directory(&current_base);
    }

    let Some(picked) = dialog.pick_folder() else {
        return;
    };

    let res = state
        .config
        .borrow_mut()
        .set_download_base_dir(Some(picked.clone()));
    match res {
        Ok(()) => {
            state.last_download_dir = Some(picked.clone());
            let msg = lang.banner_downloads_updated(&picked);
            push_topbar_state(state, Some(&msg), true);
            refresh_settings_if_open(state);
        }
        Err(err) => show_error_modal(state, &err.localized(lang)),
    }
}

fn reset_downloads_folder(state: &mut AppState) {
    let lang = state.config.borrow().resolved_language();
    let res = state.config.borrow_mut().set_download_base_dir(None);
    match res {
        Ok(()) => {
            let resolved = state.config.borrow().resolved_download_base_dir();
            state.last_download_dir = Some(resolved.clone());
            let msg = lang.banner_downloads_updated(&resolved);
            push_topbar_state(state, Some(&msg), true);
            refresh_settings_if_open(state);
        }
        Err(err) => show_error_modal(state, &err.localized(lang)),
    }
}

fn toggle_autostart(state: &mut AppState) {
    let lang = state.config.borrow().resolved_language();
    let next = !crate::autostart::is_enabled();
    match crate::autostart::set_enabled(next) {
        Ok(()) => {
            let msg = if next {
                lang.banner_autostart_enabled()
            } else {
                lang.banner_autostart_disabled()
            };
            push_topbar_state(state, Some(msg), false);
            refresh_settings_if_open(state);
        }
        Err(err) => show_error_modal(state, &err),
    }
}

fn adjust_zoom(state: &mut AppState, delta: f64) {
    let active_id = state.config.borrow().active_profile_id.clone();
    if let Some(pv) = state.profile_views.get_mut(&active_id) {
        pv.zoom = (pv.zoom + delta).clamp(0.5, 2.5);
        let _ = pv.webview.zoom(pv.zoom);
    }
    refresh_settings_if_open(state);
}

fn reset_zoom(state: &mut AppState) {
    let active_id = state.config.borrow().active_profile_id.clone();
    if let Some(pv) = state.profile_views.get_mut(&active_id) {
        pv.zoom = 1.0;
        let _ = pv.webview.zoom(1.0);
    }
    refresh_settings_if_open(state);
}

fn toggle_blur(state: &mut AppState) {
    state.privacy_blur = !state.privacy_blur;
    let script = privacy_blur_script(state.privacy_blur);
    for pv in state.profile_views.values() {
        let _ = pv.webview.evaluate_script(&script);
    }
    push_topbar_state(state, None, false);
}

fn toggle_theme(state: &mut AppState) {
    let next_theme = {
        let mut cfg = state.config.borrow_mut();
        cfg.theme = cfg.theme.toggle();
        let lang = cfg.resolved_language();
        if let Err(err) = cfg.save() {
            eprintln!("{}", err.localized(lang));
        }
        cfg.theme
    };

    state.window.set_theme(Some(to_tao_theme(next_theme)));
    let bg = theme_bg_rgba(next_theme);
    let _ = state.topbar_webview.set_background_color(bg);
    let script = theme_sync_script(next_theme, true);
    for pv in state.profile_views.values() {
        let _ = pv.webview.set_background_color(bg);
        let _ = pv.webview.evaluate_script(&script);
    }
    push_topbar_state(state, None, false);
}

fn reload_active(state: &AppState) {
    let active_id = state.config.borrow().active_profile_id.clone();
    if let Some(pv) = state.profile_views.get(&active_id) {
        let _ = pv.webview.reload();
    }
}

fn open_modal(state: &mut AppState, modal_json: serde_json::Value) {
    state.settings_open = false;
    state.modal_open = true;
    relayout_webviews(state);
    let _ = state.topbar_webview.focus();
    let js = format!("window.rustchatOpenModal({modal_json});");
    let _ = state.topbar_webview.evaluate_script(&js);
}

fn build_settings_json(state: &AppState) -> serde_json::Value {
    let cfg = state.config.borrow();
    let lang = cfg.resolved_language();
    let active_id = &cfg.active_profile_id;
    let active_name = cfg
        .profiles
        .iter()
        .find(|p| p.id == *active_id)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "Default".to_string());
    let zoom = state
        .profile_views
        .get(active_id)
        .map(|pv| pv.zoom)
        .unwrap_or(1.0);
    let lang_code = match lang {
        Language::En => "en",
        Language::Id => "id",
    };

    json!({
        "version": APP_VERSION,
        "title": lang.settings_title(),
        "closeLabel": lang.settings_close(),
        "tabGeneral": lang.settings_tab_general(),
        "tabProfile": lang.settings_tab_profile(),
        "tabUpdates": lang.settings_tab_updates(),
        "tabAbout": lang.settings_tab_about(),
        "langCode": lang_code,
        "langLabel": lang.settings_language_label(),
        "downloadsLabel": lang.settings_downloads_label(),
        "downloadsDir": cfg.resolved_download_base_dir().display().to_string(),
        "downloadsChange": lang.menu_change_downloads(),
        "downloadsReset": lang.dialog_reset_default(),
        "autostartLabel": lang.settings_autostart_label(),
        "autostart": crate::autostart::is_enabled(),
        "zoomLabel": lang.settings_zoom_label(),
        "zoomPercent": (zoom * 100.0).round() as i32,
        "zoomReset": lang.settings_zoom_reset(),
        "activeProfileLabel": lang.settings_active_profile_label(&active_name),
        "renameLabel": lang.menu_rename_profile(),
        "moveLeftLabel": lang.menu_move_profile_left(),
        "moveRightLabel": lang.menu_move_profile_right(),
        "clearCacheLabel": lang.menu_clear_cache(),
        "unloadInactiveLabel": lang.menu_unload_inactive_profiles(),
        "removeLabel": lang.menu_remove_profile(),
        "canRemoveProfile": cfg.profiles.len() > 1,
        "versionLabel": lang.settings_version_label(APP_VERSION),
        "autoUpdatesLabel": lang.settings_auto_updates_label(),
        "autoCheckUpdates": cfg.auto_check_updates,
        "checkUpdatesLabel": lang.menu_check_updates(),
        "aboutTagline": lang.about_tagline(),
        "aboutCreatedBy": lang.about_created_by(),
        "aboutLicense": lang.about_license_label(),
        "aboutRepoBtn": lang.about_repo_btn(),
        "aboutIssuesBtn": lang.about_issues_btn(),
    })
}

fn open_settings(state: &mut AppState) {
    state.settings_open = true;
    state.modal_open = true;
    relayout_webviews(state);
    let _ = state.topbar_webview.focus();
    let payload = build_settings_json(state);
    let js = format!("window.rustchatOpenSettings({payload});");
    let _ = state.topbar_webview.evaluate_script(&js);
}

fn refresh_settings_if_open(state: &AppState) {
    if !state.settings_open {
        return;
    }
    let payload = build_settings_json(state);
    let js = format!("window.rustchatRefreshSettings({payload});");
    let _ = state.topbar_webview.evaluate_script(&js);
}

fn show_error_modal(state: &mut AppState, message: &str) {
    let lang = state.config.borrow().resolved_language();
    open_modal(
        state,
        json!({
            "kind": "error",
            "title": "RustChat",
            "body": message,
            "showInput": false,
            "initialValue": "",
            "showCancel": false,
            "cancelLabel": lang.dialog_cancel(),
            "confirmLabel": "OK",
            "danger": false
        }),
    );
}

struct TopbarStatus<'a> {
    message: &'a str,
    action: Option<&'a str>,
    action_label: Option<&'a str>,
    sticky: bool,
}

fn push_topbar_state(state: &AppState, status_msg: Option<&str>, has_download_dir: bool) {
    let status = status_msg.map(|msg| TopbarStatus {
        message: msg,
        action: if has_download_dir {
            Some("open_folder")
        } else {
            None
        },
        action_label: None,
        sticky: false,
    });
    push_topbar_status(state, status);
}

fn push_topbar_status(state: &AppState, status: Option<TopbarStatus<'_>>) {
    let cfg = state.config.borrow();
    let lang = cfg.resolved_language();
    let profiles: Vec<_> = cfg
        .profiles
        .iter()
        .map(|p| {
            let unread = state.unread_counts.get(&p.id).copied().unwrap_or(0);
            json!({
                "id": p.id,
                "name": p.name,
                "unread": unread,
            })
        })
        .collect();

    let (status_msg, status_action, status_action_label, status_sticky, has_download_dir) =
        match status {
            Some(s) => (
                Some(s.message),
                s.action,
                s.action_label,
                s.sticky,
                s.action == Some("open_folder"),
            ),
            None => (None, None, None, false, false),
        };

    let payload = json!({
        "dark": cfg.theme.is_dark(),
        "privacyBlur": state.privacy_blur,
        "activeId": cfg.active_profile_id,
        "profiles": profiles,
        "statusMessage": status_msg,
        "statusAction": status_action,
        "statusActionLabel": status_action_label,
        "statusSticky": status_sticky,
        "hasDownloadDir": has_download_dir,
        "openFolderLabel": lang.btn_open_folder(),
        "tooltips": {
            "add": lang.tooltip_add_profile(),
            "reload": lang.tooltip_reload(),
            "downloads": lang.tooltip_open_downloads(),
            "settings": lang.tooltip_settings(),
            "blur": if state.privacy_blur {
                lang.tooltip_disable_privacy_blur()
            } else {
                lang.tooltip_enable_privacy_blur()
            },
            "theme": if cfg.theme.is_dark() {
                lang.tooltip_switch_to_light()
            } else {
                lang.tooltip_switch_to_dark()
            },
        }
    });

    let js = format!("window.rustchatUpdate({payload});");
    let _ = state.topbar_webview.evaluate_script(&js);
}

fn trigger_update_check(state: &mut AppState, silent: bool) {
    if state.update_in_progress {
        return;
    }
    state.update_in_progress = true;
    if !silent {
        let lang = state.config.borrow().resolved_language();
        push_topbar_status(
            state,
            Some(TopbarStatus {
                message: lang.banner_checking_updates(),
                action: None,
                action_label: None,
                sticky: true,
            }),
        );
    }
    let proxy = state.proxy.clone();
    std::thread::spawn(move || {
        let outcome = updater::check_for_update();
        let _ = proxy.send_event(AppEvent::UpdateCheckFinished { outcome, silent });
    });
}

fn handle_update_check_finished(
    state: &mut AppState,
    outcome: UpdateCheckOutcome,
    silent: bool,
) {
    state.update_in_progress = false;
    let lang = state.config.borrow().resolved_language();
    match outcome {
        UpdateCheckOutcome::Available(info) => {
            let msg = lang.banner_update_available(&info.version);
            state.pending_update = Some(info);
            push_topbar_status(
                state,
                Some(TopbarStatus {
                    message: &msg,
                    action: Some("install_update"),
                    action_label: Some(lang.btn_update_now()),
                    sticky: true,
                }),
            );
        }
        UpdateCheckOutcome::UpToDate { current } => {
            state.pending_update = None;
            if !silent {
                let msg = lang.banner_up_to_date(&current);
                push_topbar_state(state, Some(&msg), false);
            }
        }
        UpdateCheckOutcome::Failed(err) => {
            if !silent {
                let msg = lang.banner_update_failed(&err);
                push_topbar_state(state, Some(&msg), false);
            }
        }
    }
}

fn start_update_install(state: &mut AppState) {
    if state.update_in_progress {
        return;
    }
    let Some(info) = state.pending_update.clone() else {
        return;
    };
    state.update_in_progress = true;
    let lang = state.config.borrow().resolved_language();
    let msg = lang.banner_downloading_update(&info.version);
    push_topbar_status(
        state,
        Some(TopbarStatus {
            message: &msg,
            action: None,
            action_label: None,
            sticky: true,
        }),
    );

    let proxy = state.proxy.clone();
    std::thread::spawn(move || {
        let outcome = updater::download_and_install_update(&info);
        let _ = proxy.send_event(AppEvent::UpdateInstallFinished(outcome));
    });
}

fn toggle_auto_check_updates(state: &mut AppState) {
    let (lang, next, save_res) = {
        let mut cfg = state.config.borrow_mut();
        cfg.auto_check_updates = !cfg.auto_check_updates;
        let next = cfg.auto_check_updates;
        let lang = cfg.resolved_language();
        (lang, next, cfg.save())
    };
    if let Err(err) = save_res {
        show_error_modal(state, &err.localized(lang));
        return;
    }
    let msg = if next {
        lang.banner_auto_check_updates_enabled()
    } else {
        lang.banner_auto_check_updates_disabled()
    };
    push_topbar_state(state, Some(msg), false);
    refresh_settings_if_open(state);
}

fn sync_window_title_and_tray(state: &mut AppState) {
    let (active_name, active_unread) = {
        let cfg = state.config.borrow();
        let name = cfg
            .profiles
            .iter()
            .find(|p| p.id == cfg.active_profile_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Default".to_string());
        let unread = state.unread_counts.get(&cfg.active_profile_id).copied();
        (name, unread)
    };

    let title = match active_unread {
        Some(n) if n > 0 => format!("({n}) RustChat — {active_name}"),
        _ => format!("RustChat — {active_name}"),
    };
    state.window.set_title(&title);

    let total_unread: u32 = state.unread_counts.values().copied().sum();
    if let Some(ref mut tray) = state.tray {
        tray.set_total_unread(total_unread);
    }
}

fn save_window_size(state: &AppState) {
    let scale = state.window.scale_factor();
    let phys = state.window.inner_size();
    let width = (phys.width as f64 / scale).round() as i32;
    let height = (phys.height as f64 / scale).round() as i32;

    let mut cfg = state.config.borrow_mut();
    cfg.window_width = width.max(400);
    cfg.window_height = height.max(300);
    let lang = cfg.resolved_language();
    if let Err(err) = cfg.save() {
        eprintln!("{}", err.localized(lang));
    }
}

fn open_external_url(url: &str) {
    #[cfg(target_os = "windows")]
    let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(url).spawn();
}

fn open_directory(path: &Path) {
    if let Err(err) = fs::create_dir_all(path) {
        eprintln!(
            "Failed to create download directory {}: {err}",
            path.display()
        );
        return;
    }
    #[cfg(target_os = "windows")]
    let _ = Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(path).spawn();
}
