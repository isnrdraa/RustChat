use crate::config::{
    profile_cache_dir, profile_data_dir, unique_download_path, AppConfig, ThemeMode,
};
use crate::web_common::{
    background_throttle_script, is_whatsapp_internal_url, parse_unread_count, privacy_blur_script,
    send_desktop_notification, theme_sync_script, LINUX_USER_AGENT, WHATSAPP_URL,
};
use gio::prelude::*;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, UNIX_EPOCH};
use webkit2gtk::{
    CacheModel, CookieAcceptPolicy, CookieManagerExt, CookiePersistentStorage,
    DeviceInfoPermissionRequest, DownloadExt, HardwareAccelerationPolicy, LoadEvent,
    MemoryPressureSettings, NavigationPolicyDecision, NavigationPolicyDecisionExt,
    NavigationType, NotificationExt, NotificationPermissionRequest, PermissionRequestExt,
    PolicyDecisionExt, PolicyDecisionType, ResponsePolicyDecision, ResponsePolicyDecisionExt,
    SettingsExt, URIRequestExt, UserMediaPermissionRequest, WebContext, WebContextExt, WebView,
    WebViewExt, WebsiteDataManager, WebsiteDataManagerExt, WebsiteDataManagerExtManual,
    WebsiteDataTypes,
};

/// Opens an external HTTP(S)/URI link in the user's default Linux desktop browser.
pub fn open_external_url(url: &str) {
    if let Err(err) = gio::AppInfo::launch_default_for_uri(url, gio::AppLaunchContext::NONE) {
        eprintln!("gio launch_default_for_uri failed ({url}): {err}; trying xdg-open");
        if let Err(spawn_err) = Command::new("xdg-open").arg(url).spawn() {
            eprintln!("Failed to run xdg-open for {url}: {spawn_err}");
        }
    }
}

/// Ensures `path` exists and opens it in the user's default file manager.
pub fn open_directory(path: &Path) {
    if let Err(err) = fs::create_dir_all(path) {
        eprintln!(
            "Failed to create download directory {}: {err}",
            path.display()
        );
        return;
    }

    match glib::filename_to_uri(path, None) {
        Ok(uri) => open_external_url(&uri),
        Err(err) => {
            eprintln!("Failed to convert path to URI ({}): {err}", path.display());
            if let Err(spawn_err) = Command::new("xdg-open").arg(path).spawn() {
                eprintln!(
                    "Failed to run xdg-open for {}: {spawn_err}",
                    path.display()
                );
            }
        }
    }
}

/// Builds an isolated `WebView` with persistent cookies/storage and per-profile download handling.
pub fn create_profile_webview(
    profile_id: String,
    config: Rc<RefCell<AppConfig>>,
    privacy_blur: Rc<Cell<bool>>,
    enable_devtools: bool,
    notif_click_tx: async_channel::Sender<String>,
    on_title_change: Box<dyn Fn(Option<u32>)>,
    on_download_status: Box<dyn Fn(String, Option<PathBuf>)>,
) -> WebView {
    let data_dir = profile_data_dir(&profile_id);
    let cache_dir = profile_cache_dir(&profile_id);
    if let Err(err) = fs::create_dir_all(&data_dir) {
        eprintln!("Failed to create data dir {}: {err}", data_dir.display());
    }
    if let Err(err) = fs::create_dir_all(&cache_dir) {
        eprintln!("Failed to create cache dir {}: {err}", cache_dir.display());
    }

    let data_manager = WebsiteDataManager::builder()
        .base_data_directory(data_dir.to_string_lossy().as_ref())
        .base_cache_directory(cache_dir.to_string_lossy().as_ref())
        .build();

    if let Some(cookie_manager) = data_manager.cookie_manager() {
        let cookie_file = data_dir.join("cookies.sqlite");
        cookie_manager.set_persistent_storage(
            &cookie_file.to_string_lossy(),
            CookiePersistentStorage::Sqlite,
        );
        cookie_manager.set_accept_policy(CookieAcceptPolicy::Always);
    }

    let mut mem_settings = MemoryPressureSettings::new();
    mem_settings.set_memory_limit(512);
    mem_settings.set_conservative_threshold(0.5);
    mem_settings.set_strict_threshold(0.75);
    mem_settings.set_kill_threshold(0.0);
    mem_settings.set_poll_interval(30.0);

    let web_context = WebContext::builder()
        .website_data_manager(&data_manager)
        .memory_pressure_settings(&mem_settings)
        .build();
    web_context.set_cache_model(CacheModel::DocumentViewer);
    let on_download_status: StatusCallback = Rc::from(on_download_status);

    {
        let config = Rc::clone(&config);
        let profile_id = profile_id.clone();
        let on_download_status = Rc::clone(&on_download_status);

        web_context.connect_download_started(move |_, download| {
            let dl_dir = config.borrow().profile_download_dir(&profile_id);
            let saved_path: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));

            {
                let dl_dir = dl_dir.clone();
                let saved_path = Rc::clone(&saved_path);
                download.connect_decide_destination(move |dl, suggested_filename| {
                    if let Err(err) = fs::create_dir_all(&dl_dir) {
                        eprintln!(
                            "Failed to create download folder {}: {err}",
                            dl_dir.display()
                        );
                        return false;
                    }

                    let dest = unique_download_path(&dl_dir, suggested_filename);
                    match glib::filename_to_uri(&dest, None) {
                        Ok(uri) => {
                            dl.set_destination(&uri);
                            *saved_path.borrow_mut() = Some(dest);
                            true
                        }
                        Err(err) => {
                            eprintln!("Failed to create destination URI for download: {err}");
                            false
                        }
                    }
                });
            }

            {
                let config = Rc::clone(&config);
                let dl_dir = dl_dir.clone();
                let saved_path = Rc::clone(&saved_path);
                let on_download_status = Rc::clone(&on_download_status);
                download.connect_finished(move |_| {
                    let lang = config.borrow().resolved_language();
                    let msg = match saved_path.borrow().as_ref() {
                        Some(path) => lang.download_saved(path),
                        None => lang.download_finished_in(&dl_dir),
                    };
                    on_download_status(msg, Some(dl_dir.clone()));
                });
            }

            {
                let config = Rc::clone(&config);
                let on_download_status = Rc::clone(&on_download_status);
                download.connect_failed(move |_, err| {
                    let lang = config.borrow().resolved_language();
                    on_download_status(lang.download_failed(&err.to_string()), None);
                });
            }
        });
    }

    let webview = WebView::with_context(&web_context);
    webview.set_background_color(&webview_background_rgba(config.borrow().theme));

    if let Some(settings) = WebViewExt::settings(&webview) {
        settings.set_user_agent(Some(LINUX_USER_AGENT));
        settings.set_enable_javascript(true);
        settings.set_enable_mediasource(true);
        settings.set_enable_media_stream(true);
        settings.set_enable_webrtc(true);
        settings.set_javascript_can_access_clipboard(true);
        settings.set_enable_smooth_scrolling(true);
        settings.set_enable_page_cache(false);
        settings.set_enable_back_forward_navigation_gestures(false);
        settings.set_enable_webgl(false);
        settings.set_enable_hyperlink_auditing(false);
        settings.set_enable_dns_prefetching(true);
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            settings.set_hardware_acceleration_policy(HardwareAccelerationPolicy::Always);
        }
        settings.set_enable_developer_extras(enable_devtools);
    }

    webview.connect_decide_policy(|_, decision, decision_type| match decision_type {
        PolicyDecisionType::NewWindowAction => {
            if let Some(nav_decision) = decision.downcast_ref::<NavigationPolicyDecision>() {
                if let Some(uri) = nav_decision
                    .navigation_action()
                    .and_then(|action| action.request())
                    .and_then(|req| req.uri())
                {
                    if !uri.is_empty() {
                        open_external_url(&uri);
                    }
                }
            }
            decision.ignore();
            true
        }
        PolicyDecisionType::NavigationAction => {
            if let Some(nav_decision) = decision.downcast_ref::<NavigationPolicyDecision>() {
                if let Some(action) = nav_decision.navigation_action() {
                    if action.navigation_type() == NavigationType::LinkClicked {
                        if let Some(uri) = action.request().and_then(|req| req.uri()) {
                            if !is_whatsapp_internal_url(&uri) {
                                open_external_url(&uri);
                                decision.ignore();
                                return true;
                            }
                        }
                    }
                }
            }
            false
        }
        PolicyDecisionType::Response => {
            if let Some(resp_decision) = decision.downcast_ref::<ResponsePolicyDecision>() {
                if !resp_decision.is_mime_type_supported() {
                    decision.download();
                    return true;
                }
            }
            false
        }
        _ => false,
    });

    webview.connect_create(|_, nav_action| {
        if let Some(uri) = nav_action.request().and_then(|req| req.uri()) {
            if !uri.is_empty() {
                open_external_url(&uri);
            }
        }
        None
    });

    webview.connect_permission_request(|_, request| {
        if request.is::<NotificationPermissionRequest>()
            || request.is::<UserMediaPermissionRequest>()
            || request.is::<DeviceInfoPermissionRequest>()
        {
            request.allow();
            return true;
        }
        false
    });

    {
        let config = Rc::clone(&config);
        let profile_id = profile_id.clone();
        let notif_click_tx = notif_click_tx.clone();
        webview.connect_show_notification(move |_, notification| {
            let (profile_name, lang) = {
                let cfg = config.borrow();
                let name = cfg
                    .profiles
                    .iter()
                    .find(|p| p.id == profile_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| profile_id.clone());
                (name, cfg.resolved_language())
            };
            let title = notification
                .title()
                .map(|s| s.to_string())
                .unwrap_or_else(|| lang.notif_new_message().to_string());
            let body = notification
                .body()
                .map(|s| s.to_string())
                .unwrap_or_default();
            send_desktop_notification(
                profile_id.clone(),
                &profile_name,
                &title,
                &body,
                lang.notif_open_action(),
                notif_click_tx.clone(),
            );
            true
        });
    }

    webview.connect_title_notify(move |wv| {
        let unread = wv.title().and_then(|t| parse_unread_count(&t));
        on_title_change(unread);
    });

    {
        let config = Rc::clone(&config);
        let privacy_blur = Rc::clone(&privacy_blur);
        webview.connect_load_changed(move |wv, event| {
            if matches!(event, LoadEvent::Committed | LoadEvent::Finished) {
                let theme = config.borrow().theme;
                apply_webview_theme(wv, theme, false);
                if privacy_blur.get() {
                    apply_webview_privacy_blur(wv, true);
                }
            }
        });
    }

    webview.load_uri(WHATSAPP_URL);
    attach_file_drop_handler(&webview, Rc::clone(&config), Rc::clone(&on_download_status));
    webview
}

const MAX_DROP_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_DROP_TOTAL_MB: usize = 64;

type StatusCallback = Rc<dyn Fn(String, Option<PathBuf>)>;

struct DroppedFilePayload {
    name: String,
    mime: String,
    last_modified_ms: u64,
    base64_data: String,
}

enum DropReadError {
    TooLarge,
    ReadFailed,
}

fn find_uri_list_target(context: &gdk::DragContext) -> Option<gdk::Atom> {
    context
        .list_targets()
        .into_iter()
        .find(|atom| atom.name().as_str() == "text/uri-list")
}

fn is_external_file_drag(context: &gdk::DragContext) -> Option<gdk::Atom> {
    // Reject in-process/web-initiated drags to keep internal dragging intact and preserve CVE-2025-13947 boundary.
    if context.drag_get_source_widget().is_some() {
        return None;
    }
    find_uri_list_target(context)
}

fn attach_file_drop_handler(
    webview: &WebView,
    config: Rc<RefCell<AppConfig>>,
    on_status: StatusCallback,
) {
    if webview.drag_dest_get_target_list().is_none() {
        webview.drag_dest_set(gtk::DestDefaults::empty(), &[], gdk::DragAction::COPY);
    }
    webview.drag_dest_add_uri_targets();

    let drop_coords = Rc::new(Cell::new((0i32, 0i32)));
    let drag_active = Rc::new(Cell::new(false));
    let drop_pending = Rc::new(Cell::new(false));
    let drag_gen = Rc::new(Cell::new(0u64));

    {
        let drag_active = Rc::clone(&drag_active);
        let drop_pending = Rc::clone(&drop_pending);
        let drag_gen = Rc::clone(&drag_gen);
        webview.connect_drag_motion(move |wv, context, x, y, time| {
            if is_external_file_drag(context).is_some() {
                context.drag_status(gdk::DragAction::COPY, time);
                wv.stop_signal_emission_by_name("drag-motion");
                drag_gen.set(drag_gen.get().wrapping_add(1));
                if !drag_active.get() {
                    drag_active.set(true);
                    drop_pending.set(false);
                    wv.run_javascript(&drag_hover_script(true, x, y), gio::Cancellable::NONE, |_| {});
                }
                true
            } else {
                false
            }
        });
    }

    {
        let drag_active = Rc::clone(&drag_active);
        let drop_pending = Rc::clone(&drop_pending);
        let drag_gen = Rc::clone(&drag_gen);
        webview.connect_drag_leave(move |wv, context, _time| {
            if context.drag_get_source_widget().is_none() && drag_active.get() {
                drag_active.set(false);
                let gen = drag_gen.get().wrapping_add(1);
                drag_gen.set(gen);
                wv.stop_signal_emission_by_name("drag-leave");
                let wv = wv.clone();
                let drag_active = Rc::clone(&drag_active);
                let drop_pending = Rc::clone(&drop_pending);
                let drag_gen = Rc::clone(&drag_gen);
                // GTK3 emits drag-leave right before drag-drop; delay cleanup so drops aren't disrupted.
                glib::timeout_add_local_once(Duration::from_millis(200), move || {
                    if drag_gen.get() == gen && !drag_active.get() && !drop_pending.get() {
                        wv.run_javascript(
                            &drag_hover_script(false, 0, 0),
                            gio::Cancellable::NONE,
                            |_| {},
                        );
                    }
                });
            }
        });
    }

    {
        let drop_coords = Rc::clone(&drop_coords);
        let drag_active = Rc::clone(&drag_active);
        let drop_pending = Rc::clone(&drop_pending);
        let drag_gen = Rc::clone(&drag_gen);
        webview.connect_drag_drop(move |wv, context, x, y, time| {
            if let Some(uri_target) = is_external_file_drag(context) {
                drop_pending.set(true);
                drag_active.set(false);
                drag_gen.set(drag_gen.get().wrapping_add(1));
                drop_coords.set((x, y));
                wv.drag_get_data(context, &uri_target, time);
                wv.stop_signal_emission_by_name("drag-drop");
                true
            } else {
                false
            }
        });
    }

    {
        let drop_coords = Rc::clone(&drop_coords);
        let drop_pending = Rc::clone(&drop_pending);
        webview.connect_drag_data_received(move |wv, context, x, y, selection_data, _info, time| {
            if context.drag_get_source_widget().is_some() {
                return;
            }
            let is_uri_data = selection_data.data_type().name().as_str() == "text/uri-list"
                || !selection_data.uris().is_empty();
            if !is_uri_data {
                return;
            }

            wv.stop_signal_emission_by_name("drag-data-received");

            let uris: Vec<String> = {
                let g_uris = selection_data.uris();
                if !g_uris.is_empty() {
                    g_uris.into_iter().map(|u| u.to_string()).collect()
                } else {
                    let raw = String::from_utf8_lossy(&selection_data.data()).into_owned();
                    parse_uri_list(&raw)
                }
            };

            let paths: Vec<PathBuf> = uris
                .into_iter()
                .filter_map(|uri| glib::filename_from_uri(&uri).ok().map(|(p, _)| p))
                .filter(|p| p.is_file())
                .collect();

            context.drag_finish(!paths.is_empty(), false, time);
            if paths.is_empty() {
                drop_pending.set(false);
                wv.run_javascript(&drag_hover_script(false, 0, 0), gio::Cancellable::NONE, |_| {});
                return;
            }

            let (drop_x, drop_y) = if x != 0 || y != 0 {
                (x, y)
            } else {
                drop_coords.get()
            };

            let (tx, rx) =
                async_channel::bounded::<Result<Vec<DroppedFilePayload>, DropReadError>>(1);
            std::thread::spawn(move || {
                let res = read_dropped_files(&paths);
                let _ = tx.send_blocking(res);
            });

            let wv = wv.clone();
            let config = Rc::clone(&config);
            let on_status = Rc::clone(&on_status);
            let drop_pending = Rc::clone(&drop_pending);
            glib::MainContext::default().spawn_local(async move {
                let res = rx.recv().await;
                drop_pending.set(false);
                let Ok(res) = res else {
                    wv.run_javascript(
                        &drag_hover_script(false, 0, 0),
                        gio::Cancellable::NONE,
                        |_| {},
                    );
                    return;
                };
                match res {
                    Ok(payloads) => {
                        if !payloads.is_empty() {
                            let script = file_drop_script(&payloads, drop_x, drop_y);
                            wv.run_javascript(&script, gio::Cancellable::NONE, |_| {});
                        } else {
                            wv.run_javascript(
                                &drag_hover_script(false, 0, 0),
                                gio::Cancellable::NONE,
                                |_| {},
                            );
                        }
                    }
                    Err(DropReadError::TooLarge) => {
                        wv.run_javascript(
                            &drag_hover_script(false, 0, 0),
                            gio::Cancellable::NONE,
                            |_| {},
                        );
                        let lang = config.borrow().resolved_language();
                        on_status(lang.banner_drop_too_large(MAX_DROP_TOTAL_MB), None);
                    }
                    Err(DropReadError::ReadFailed) => {
                        wv.run_javascript(
                            &drag_hover_script(false, 0, 0),
                            gio::Cancellable::NONE,
                            |_| {},
                        );
                        let lang = config.borrow().resolved_language();
                        on_status(lang.banner_drop_read_failed().to_string(), None);
                    }
                }
            });
        });
    }
}

fn read_dropped_files(paths: &[PathBuf]) -> Result<Vec<DroppedFilePayload>, DropReadError> {
    let mut total_bytes: u64 = 0;
    for path in paths {
        let meta = fs::metadata(path).map_err(|_| DropReadError::ReadFailed)?;
        total_bytes = total_bytes
            .checked_add(meta.len())
            .ok_or(DropReadError::TooLarge)?;
        if total_bytes > MAX_DROP_TOTAL_BYTES {
            return Err(DropReadError::TooLarge);
        }
    }

    let mut payloads = Vec::with_capacity(paths.len());
    for path in paths {
        let meta = fs::metadata(path).map_err(|_| DropReadError::ReadFailed)?;
        let bytes = fs::read(path).map_err(|_| DropReadError::ReadFailed)?;
        let (ct, _) = gio::content_type_guess(Some(path), Some(bytes.as_slice()));
        let mime = gio::content_type_get_mime_type(ct.as_str())
            .map(|m| m.to_string())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "application/octet-stream".to_string());
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string();
        let last_modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| u64::try_from(d.as_millis()).unwrap_or(0))
            .unwrap_or(0);

        payloads.push(DroppedFilePayload {
            name,
            mime,
            last_modified_ms,
            base64_data: base64_encode(&bytes),
        });
    }

    Ok(payloads)
}

fn parse_uri_list(raw: &str) -> Vec<String> {
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(ToString::to_string)
        .collect()
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn escape_js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn drag_hover_script(entering: bool, x: i32, y: i32) -> String {
    if entering {
        format!(
            r#"(function() {{
  try {{
    if (typeof DataTransfer === 'undefined') return;
    if (window.__rustchatDragOverTimer) {{
      clearInterval(window.__rustchatDragOverTimer);
      window.__rustchatDragOverTimer = null;
    }}
    var vw = window.innerWidth || 800;
    var vh = window.innerHeight || 600;
    var dropX = Math.max(0, Math.min(vw - 1, {x}));
    var dropY = Math.max(0, Math.min(vh - 1, {y}));
    var mainEl = document.querySelector('#main');
    if (mainEl) {{
      var mr = mainEl.getBoundingClientRect();
      if (mr.width > 0 && mr.height > 0 && (dropX < mr.left || dropX > mr.right || dropY < mr.top || dropY > mr.bottom)) {{
        dropX = Math.round(mr.left + mr.width / 2);
        dropY = Math.round(mr.top + mr.height / 2);
      }}
    }}
    function resolveTarget() {{
      var el = document.elementFromPoint(dropX, dropY);
      if (el && el.closest && el.closest('#side') && mainEl) {{
        el = mainEl;
      }}
      return el || mainEl || document.querySelector('#app') || document.body;
    }}
    var target = resolveTarget();
    if (!target) return;
    if (!window.__rustchatBeforeOverlayEl) {{
      window.__rustchatBeforeOverlayEl = target;
    }}
    var dt = new DataTransfer();
    dt.items.add(new File([], 'drag', {{ type: 'application/octet-stream' }}));
    function makeDrag(type) {{
      var ev;
      try {{
        ev = new DragEvent(type, {{
          bubbles: true,
          cancelable: true,
          composed: true,
          clientX: dropX,
          clientY: dropY,
          dataTransfer: dt
        }});
      }} catch (_) {{
        ev = new Event(type, {{ bubbles: true, cancelable: true }});
      }}
      if (!ev.dataTransfer || !ev.dataTransfer.files || ev.dataTransfer.files.length === 0) {{
        try {{
          Object.defineProperty(ev, 'dataTransfer', {{ value: dt }});
        }} catch (_) {{}}
      }}
      return ev;
    }}
    target.dispatchEvent(makeDrag('dragenter'));
    target.dispatchEvent(makeDrag('dragover'));
    window.__rustchatDragOverTimer = setInterval(function() {{
      var el = resolveTarget();
      if (el) el.dispatchEvent(makeDrag('dragover'));
    }}, 80);
  }} catch (_) {{}}
}})();"#
        )
    } else {
        r#"(function() {
  try {
    if (window.__rustchatDragOverTimer) {
      clearInterval(window.__rustchatDragOverTimer);
      window.__rustchatDragOverTimer = null;
    }
    var prev = window.__rustchatBeforeOverlayEl;
    window.__rustchatBeforeOverlayEl = null;
    var mainEl = document.querySelector('#main');
    var topEl = null;
    if (mainEl) {
      var mr = mainEl.getBoundingClientRect();
      if (mr.width > 0 && mr.height > 0) {
        topEl = document.elementFromPoint(
          Math.round(mr.left + mr.width / 2),
          Math.round(mr.top + mr.height / 2)
        );
      }
    }
    var seen = [];
    [topEl, prev, mainEl, document.body, document].forEach(function(el) {
      if (!el || seen.indexOf(el) !== -1) return;
      seen.push(el);
      var ev;
      try {
        ev = new DragEvent('dragleave', { bubbles: true, cancelable: true, composed: true });
      } catch (_) {
        ev = new Event('dragleave', { bubbles: true, cancelable: true });
      }
      el.dispatchEvent(ev);
    });
  } catch (_) {}
})();"#
            .to_string()
    }
}

fn file_drop_script(files: &[DroppedFilePayload], x: i32, y: i32) -> String {
    let mut entries = String::new();
    for (idx, file) in files.iter().enumerate() {
        if idx > 0 {
            entries.push(',');
        }
        entries.push_str(&format!(
            "{{name:\"{}\",mime:\"{}\",lastModified:{},b64:\"{}\"}}",
            escape_js_string(&file.name),
            escape_js_string(&file.mime),
            file.last_modified_ms,
            escape_js_string(&file.base64_data)
        ));
    }

    format!(
        r#"(function() {{
  var specs = [{entries}];
  if (!specs.length || typeof DataTransfer === 'undefined') return;
  var dt = new DataTransfer();
  for (var i = 0; i < specs.length; i++) {{
    var spec = specs[i];
    var bin = atob(spec.b64);
    var bytes = new Uint8Array(bin.length);
    for (var j = 0; j < bin.length; j++) {{
      bytes[j] = bin.charCodeAt(j);
    }}
    var f = new File([bytes], spec.name, {{ type: spec.mime, lastModified: spec.lastModified }});
    dt.items.add(f);
  }}
  var vw = window.innerWidth || 800;
  var vh = window.innerHeight || 600;
  var dropX = Math.max(0, Math.min(vw - 1, {x}));
  var dropY = Math.max(0, Math.min(vh - 1, {y}));
  var mainEl = document.querySelector('#main');
  if (mainEl) {{
    var mr = mainEl.getBoundingClientRect();
    if (mr.width > 0 && mr.height > 0 && (dropX < mr.left || dropX > mr.right || dropY < mr.top || dropY > mr.bottom)) {{
      dropX = Math.round(mr.left + mr.width / 2);
      dropY = Math.round(mr.top + mr.height / 2);
    }}
  }}
  function resolveTarget() {{
    var el = document.elementFromPoint(dropX, dropY);
    if (el && el.closest && el.closest('#side') && mainEl) {{
      el = mainEl;
    }}
    return el || mainEl || document.querySelector('#app') || document.body;
  }}
  function makeDragEvent(type) {{
    var ev;
    try {{
      ev = new DragEvent(type, {{
        bubbles: true,
        cancelable: true,
        composed: true,
        clientX: dropX,
        clientY: dropY,
        dataTransfer: dt
      }});
    }} catch (_) {{
      ev = new Event(type, {{ bubbles: true, cancelable: true }});
    }}
    if (!ev.dataTransfer || !ev.dataTransfer.files || ev.dataTransfer.files.length === 0) {{
      try {{
        Object.defineProperty(ev, 'dataTransfer', {{ value: dt }});
      }} catch (_) {{}}
    }}
    return ev;
  }}
  function performDrop(target) {{
    if (window.__rustchatDragOverTimer) {{
      clearInterval(window.__rustchatDragOverTimer);
      window.__rustchatDragOverTimer = null;
    }}
    window.__rustchatBeforeOverlayEl = null;
    if (!target) return;
    target.dispatchEvent(makeDragEvent('dragenter'));
    target.dispatchEvent(makeDragEvent('dragover'));
    setTimeout(function() {{
      var finalTarget = resolveTarget() || target;
      finalTarget.dispatchEvent(makeDragEvent('dragover'));
      finalTarget.dispatchEvent(makeDragEvent('drop'));
    }}, 60);
  }}
  var beforeEl = window.__rustchatBeforeOverlayEl || null;
  var cur = resolveTarget();
  if (!cur) return;
  if (beforeEl && cur !== beforeEl) {{
    performDrop(cur);
    return;
  }}
  var baseline = beforeEl || cur;
  cur.dispatchEvent(makeDragEvent('dragenter'));
  cur.dispatchEvent(makeDragEvent('dragover'));
  var attempts = 0;
  function pollOverlay() {{
    attempts++;
    var next = resolveTarget();
    if (next && next !== baseline) {{
      performDrop(next);
      return;
    }}
    if (attempts >= 20) {{
      performDrop(next || cur);
      return;
    }}
    setTimeout(pollOverlay, 30);
  }}
  setTimeout(pollOverlay, 30);
}})();"#
    )
}

fn webview_background_rgba(theme: ThemeMode) -> gdk::RGBA {
    match theme {
        ThemeMode::Dark => gdk::RGBA::new(0.067, 0.106, 0.129, 1.0),
        ThemeMode::Light => gdk::RGBA::new(1.0, 1.0, 1.0, 1.0),
    }
}

/// Applies the configured theme background and JS theme state to a loaded WebView.
pub fn apply_webview_theme(webview: &WebView, theme: ThemeMode, allow_reload_fallback: bool) {
    webview.set_background_color(&webview_background_rgba(theme));
    let script = theme_sync_script(theme, allow_reload_fallback);
    webview.run_javascript(&script, gio::Cancellable::NONE, |_| {});
}

/// Applies or removes the privacy blur CSS overlay in a loaded WebView.
pub fn apply_webview_privacy_blur(webview: &WebView, enabled: bool) {
    let script = privacy_blur_script(enabled);
    webview.run_javascript(&script, gio::Cancellable::NONE, |_| {});
}

/// Pauses or resumes non-essential WebView animations and inline looping media while hidden in tray.
pub fn apply_webview_background_throttle(webview: &WebView, paused: bool) {
    let script = background_throttle_script(paused);
    webview.run_javascript(&script, gio::Cancellable::NONE, |_| {});
}

/// Clears cached WebKit HTTP/disk/DOM files for a profile without deleting login cookies
/// or IndexedDB, then reloads the WebView on the GTK main thread.
pub fn clear_webview_cache(webview: &WebView, profile_id: String, on_done: Box<dyn FnOnce()>) {
    AppConfig::clear_profile_cache_files(&profile_id);

    if let Some(dm) = webview.website_data_manager() {
        let (tx, rx) = async_channel::bounded::<()>(1);
        let types = WebsiteDataTypes::MEMORY_CACHE
            | WebsiteDataTypes::DISK_CACHE
            | WebsiteDataTypes::OFFLINE_APPLICATION_CACHE
            | WebsiteDataTypes::DOM_CACHE;
        dm.clear(types, glib::TimeSpan::from_seconds(0), gio::Cancellable::NONE, move |res| {
            if let Err(err) = res {
                eprintln!("Failed to clear WebKit website data cache: {err}");
            }
            let _ = tx.send_blocking(());
        });

        let wv = webview.clone();
        glib::MainContext::default().spawn_local(async move {
            let _ = rx.recv().await;
            wv.reload();
            on_done();
        });
    } else {
        webview.reload();
        on_done();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base64_encode() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"hello world"), "aGVsbG8gd29ybGQ=");
    }

    #[test]
    fn test_parse_uri_list() {
        let raw = "# comment\r\nfile:///home/user/photo.png\r\n\r\nfile:///home/user/audio%201.ogg\r\n";
        assert_eq!(
            parse_uri_list(raw),
            vec![
                "file:///home/user/photo.png".to_string(),
                "file:///home/user/audio%201.ogg".to_string()
            ]
        );
    }

    #[test]
    fn test_escape_js_string() {
        assert_eq!(
            escape_js_string("a\"b\\c\nd"),
            "a\\\"b\\\\c\\nd"
        );
    }

    #[test]
    fn test_file_drop_script_contains_payload_and_drag_events() {
        let files = vec![DroppedFilePayload {
            name: "voice \"note\".ogg".to_string(),
            mime: "audio/ogg".to_string(),
            last_modified_ms: 1_700_000_000_000,
            base64_data: base64_encode(b"OggS"),
        }];
        let js = file_drop_script(&files, 420, 310);
        assert!(js.contains("voice \\\"note\\\".ogg"));
        assert!(js.contains("audio/ogg"));
        assert!(js.contains("T2dnUw=="));
        assert!(js.contains("DataTransfer"));
        assert!(js.contains("dragenter"));
        assert!(js.contains("drop"));
        assert!(js.contains("__rustchatBeforeOverlayEl"));
        assert!(js.contains("pollOverlay"));
    }

    #[test]
    fn test_drag_hover_script() {
        let enter_js = drag_hover_script(true, 400, 300);
        assert!(enter_js.contains("__rustchatBeforeOverlayEl"));
        assert!(enter_js.contains("__rustchatDragOverTimer"));
        assert!(enter_js.contains("setInterval"));
        assert!(enter_js.contains("dragenter"));
        assert!(enter_js.contains("dragover"));
        assert!(enter_js.contains("DataTransfer"));

        let leave_js = drag_hover_script(false, 0, 0);
        assert!(leave_js.contains("clearInterval"));
        assert!(leave_js.contains("dragleave"));
        assert!(leave_js.contains("__rustchatBeforeOverlayEl = null"));
    }
}
