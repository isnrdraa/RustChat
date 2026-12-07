use crate::config::{
    profile_cache_dir, profile_data_dir, unique_download_path, AppConfig, ThemeMode,
};
use gio::prelude::*;
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use url::Url;
use webkit2gtk::{
    CookieAcceptPolicy, CookieManagerExt, CookiePersistentStorage, DeviceInfoPermissionRequest,
    DownloadExt, LoadEvent, NavigationPolicyDecision, NavigationPolicyDecisionExt, NavigationType,
    NotificationExt, NotificationPermissionRequest, PermissionRequestExt, PolicyDecisionExt,
    PolicyDecisionType, ResponsePolicyDecision, ResponsePolicyDecisionExt, SettingsExt,
    URIRequestExt, UserMediaPermissionRequest, WebContext, WebContextExt, WebView, WebViewExt,
    WebsiteDataManager, WebsiteDataManagerExt,
};

pub const WHATSAPP_URL: &str = "https://web.whatsapp.com";

const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Returns `true` if `url_str` belongs inside the WhatsApp Web WebView rather than an external browser.
pub fn is_whatsapp_internal_url(url_str: &str) -> bool {
    let trimmed = url_str.trim();
    if trimmed.starts_with("about:")
        || trimmed.starts_with("blob:")
        || trimmed.starts_with("data:")
    {
        return true;
    }

    let Ok(parsed) = Url::parse(trimmed) else {
        return false;
    };

    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }

    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_lower = host.to_ascii_lowercase();

    host_lower == "whatsapp.com"
        || host_lower.ends_with(".whatsapp.com")
        || host_lower == "whatsapp.net"
        || host_lower.ends_with(".whatsapp.net")
}

/// Extracts unread message count from WhatsApp Web's page title (e.g. `"(5) WhatsApp"` -> `Some(5)`).
pub fn parse_unread_count(title: &str) -> Option<u32> {
    let trimmed = title.trim_start();
    let after_open = trimmed.strip_prefix('(')?;
    let close_idx = after_open.find(')')?;
    let number_str = after_open[..close_idx].trim();
    if number_str.is_empty() || !number_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    number_str.parse::<u32>().ok().filter(|&n| n > 0)
}

/// Opens an external HTTP(S)/URI link in the user's default Linux desktop browser.
pub fn open_external_url(url: &str) {
    if let Err(err) = gio::AppInfo::launch_default_for_uri(url, gio::AppLaunchContext::NONE) {
        eprintln!("gio launch_default_for_uri gagal ({url}): {err}; mencoba xdg-open");
        if let Err(spawn_err) = Command::new("xdg-open").arg(url).spawn() {
            eprintln!("Gagal menjalankan xdg-open untuk {url}: {spawn_err}");
        }
    }
}

/// Ensures `path` exists and opens it in the user's default file manager.
pub fn open_directory(path: &Path) {
    if let Err(err) = fs::create_dir_all(path) {
        eprintln!(
            "Gagal membuat direktori download {}: {err}",
            path.display()
        );
        return;
    }

    match glib::filename_to_uri(path, None) {
        Ok(uri) => open_external_url(&uri),
        Err(err) => {
            eprintln!("Gagal konversi path ke URI ({}): {err}", path.display());
            if let Err(spawn_err) = Command::new("xdg-open").arg(path).spawn() {
                eprintln!(
                    "Gagal menjalankan xdg-open untuk {}: {spawn_err}",
                    path.display()
                );
            }
        }
    }
}

/// Sends a desktop notification on a background thread and notifies `on_click_tx`
/// with `profile_id` when the user clicks the notification.
pub fn send_desktop_notification(
    profile_id: String,
    profile_name: &str,
    title: &str,
    body: &str,
    open_label: &str,
    on_click_tx: async_channel::Sender<String>,
) {
    let summary = format!("[{profile_name}] {title}");
    let body_owned = body.to_string();
    let open_label_owned = open_label.to_string();

    std::thread::spawn(move || {
        match notify_rust::Notification::new()
            .summary(&summary)
            .body(&body_owned)
            .appname("RustChat")
            .action("default", &open_label_owned)
            .show()
        {
            Ok(handle) => {
                handle.wait_for_action(|action| {
                    if action == "default" {
                        let _ = on_click_tx.send_blocking(profile_id);
                    }
                });
            }
            Err(err) => {
                eprintln!("Gagal menampilkan notifikasi desktop: {err}");
            }
        }
    });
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
        eprintln!("Gagal membuat data dir {}: {err}", data_dir.display());
    }
    if let Err(err) = fs::create_dir_all(&cache_dir) {
        eprintln!("Gagal membuat cache dir {}: {err}", cache_dir.display());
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

    let web_context = WebContext::with_website_data_manager(&data_manager);
    let on_download_status = Rc::new(on_download_status);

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
                            "Gagal membuat folder download {}: {err}",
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
                            eprintln!("Gagal membuat URI tujuan download: {err}");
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
        settings.set_user_agent(Some(USER_AGENT));
        settings.set_enable_javascript(true);
        settings.set_enable_mediasource(true);
        settings.set_enable_media_stream(true);
        settings.set_enable_webrtc(true);
        settings.set_javascript_can_access_clipboard(true);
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
    webview
}

fn webview_background_rgba(theme: ThemeMode) -> gdk::RGBA {
    match theme {
        ThemeMode::Dark => gdk::RGBA::new(0.067, 0.106, 0.129, 1.0),
        ThemeMode::Light => gdk::RGBA::new(1.0, 1.0, 1.0, 1.0),
    }
}

/// Builds a JS snippet that synchronizes dark/light mode with WhatsApp Web,
/// optionally reloading the page if WhatsApp Web's computed surface did not update live.
pub fn theme_sync_script(theme: ThemeMode, allow_reload_fallback: bool) -> String {
    let (mode, is_dark) = match theme {
        ThemeMode::Dark => ("dark", true),
        ThemeMode::Light => ("light", false),
    };
    let reload_block = if allow_reload_fallback {
        format!(
            r#"
    setTimeout(function() {{
      try {{
        var candidates = [
          document.querySelector('#app > div'),
          document.getElementById('initial_startup'),
          document.body
        ];
        for (var i = 0; i < candidates.length; i++) {{
          var el = candidates[i];
          if (!el) continue;
          var bg = window.getComputedStyle(el).backgroundColor;
          var m = bg && bg.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\)/);
          if (!m) continue;
          var alpha = m[4] !== undefined ? parseFloat(m[4]) : 1;
          if (alpha === 0) continue;
          var lum = 0.299 * parseInt(m[1], 10) + 0.587 * parseInt(m[2], 10) + 0.114 * parseInt(m[3], 10);
          if ((lum < 128) !== {is_dark}) {{
            window.location.reload();
          }}
          break;
        }}
      }} catch (_) {{}}
    }}, 180);"#
        )
    } else {
        String::new()
    };

    format!(
        r#"(function() {{
  try {{
    var mode = '{mode}';
    var isDark = {is_dark};
    var serialized = JSON.stringify(mode);
    document.documentElement.style.colorScheme = mode;
    document.documentElement.classList.toggle('dark', isDark);
    if (document.body) {{
      document.body.classList.toggle('dark', isDark);
    }}
    window.localStorage.setItem('theme', serialized);
    window.dispatchEvent(new StorageEvent('storage', {{
      key: 'theme',
      newValue: serialized,
      storageArea: window.localStorage
    }}));{reload_block}
  }} catch (_) {{}}
}})();"#
    )
}

/// Applies the configured theme background and JS theme state to a loaded WebView.
pub fn apply_webview_theme(webview: &WebView, theme: ThemeMode, allow_reload_fallback: bool) {
    webview.set_background_color(&webview_background_rgba(theme));
    let script = theme_sync_script(theme, allow_reload_fallback);
    webview.run_javascript(&script, gio::Cancellable::NONE, |_| {});
}

/// Builds a JS snippet that toggles privacy blur across sensitive WhatsApp Web elements
/// with hover-to-reveal on individual items.
pub fn privacy_blur_script(enabled: bool) -> String {
    if enabled {
        r#"(function() {
  try {
    var id = 'rustchat-privacy-blur';
    var css = [
      '#pane-side [role="listitem"],',
      '#pane-side [role="row"],',
      '#main header,',
      '#main [role="row"],',
      '#main footer [contenteditable="true"],',
      '[data-animate-media-viewer="true"] img,',
      '[data-animate-media-viewer="true"] video {',
      '  filter: blur(7px) !important;',
      '  transition: filter 120ms ease !important;',
      '}',
      '#pane-side [role="listitem"]:hover,',
      '#pane-side [role="row"]:hover,',
      '#main header:hover,',
      '#main [role="row"]:hover,',
      '#main footer [contenteditable="true"]:hover,',
      '[data-animate-media-viewer="true"] img:hover,',
      '[data-animate-media-viewer="true"] video:hover {',
      '  filter: none !important;',
      '}'
    ].join('\n');
    var style = document.getElementById(id);
    if (!style) {
      style = document.createElement('style');
      style.id = id;
      (document.head || document.documentElement).appendChild(style);
    }
    style.textContent = css;
  } catch (_) {}
})();"#
            .to_string()
    } else {
        r#"(function() {
  try {
    var existing = document.getElementById('rustchat-privacy-blur');
    if (existing) {
      existing.remove();
    }
  } catch (_) {}
})();"#
            .to_string()
    }
}

/// Applies or removes the privacy blur CSS overlay in a loaded WebView.
pub fn apply_webview_privacy_blur(webview: &WebView, enabled: bool) {
    let script = privacy_blur_script(enabled);
    webview.run_javascript(&script, gio::Cancellable::NONE, |_| {});
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_whatsapp_internal_url() {
        assert!(is_whatsapp_internal_url("https://web.whatsapp.com/"));
        assert!(is_whatsapp_internal_url("https://whatsapp.com/dl"));
        assert!(is_whatsapp_internal_url("https://media.whatsapp.net/file"));
        assert!(is_whatsapp_internal_url("blob:https://web.whatsapp.com/123"));
        assert!(is_whatsapp_internal_url("about:blank"));
        assert!(is_whatsapp_internal_url("data:text/plain,hello"));

        assert!(!is_whatsapp_internal_url("https://google.com"));
        assert!(!is_whatsapp_internal_url("https://evilwhatsapp.com"));
        assert!(!is_whatsapp_internal_url("https://whatsapp.com.evil.org"));
        assert!(!is_whatsapp_internal_url("not-a-url"));
    }

    #[test]
    fn test_parse_unread_count() {
        assert_eq!(parse_unread_count("(5) WhatsApp"), Some(5));
        assert_eq!(parse_unread_count(" (123) WhatsApp "), Some(123));
        assert_eq!(parse_unread_count("(0) WhatsApp"), None);
        assert_eq!(parse_unread_count("WhatsApp"), None);
        assert_eq!(parse_unread_count("(abc) WhatsApp"), None);
        assert_eq!(parse_unread_count("() WhatsApp"), None);
    }

    #[test]
    fn test_theme_sync_script() {
        let dark_no_reload = theme_sync_script(ThemeMode::Dark, false);
        assert!(dark_no_reload.contains("'dark'"));
        assert!(dark_no_reload.contains("true"));
        assert!(!dark_no_reload.contains("location.reload"));

        let light_with_reload = theme_sync_script(ThemeMode::Light, true);
        assert!(light_with_reload.contains("'light'"));
        assert!(light_with_reload.contains("false"));
        assert!(light_with_reload.contains("location.reload"));
    }

    #[test]
    fn test_privacy_blur_script() {
        let on_js = privacy_blur_script(true);
        assert!(on_js.contains("rustchat-privacy-blur"));
        assert!(on_js.contains("blur(7px)"));
        assert!(on_js.contains(":hover"));
        assert!(on_js.contains("#pane-side"));
        assert!(on_js.contains("#main [role=\"row\"]"));
        assert!(!on_js.contains("#app"));
        assert!(!on_js.contains("body > div"));

        let off_js = privacy_blur_script(false);
        assert!(off_js.contains("rustchat-privacy-blur"));
        assert!(!off_js.contains("blur(7px)"));
    }
}
