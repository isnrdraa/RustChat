use crate::config::ThemeMode;
use url::Url;

pub const WHATSAPP_URL: &str = "https://web.whatsapp.com";

#[allow(dead_code)]
pub const LINUX_USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
#[allow(dead_code)]
pub const WINDOWS_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
#[allow(dead_code)]
pub const MACOS_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.2 Safari/605.1.15";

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
      '#main [role="row"] {',
      '  filter: blur(5px) !important;',
      '  contain: layout style paint;',
      '  transform: translateZ(0);',
      '  backface-visibility: hidden;',
      '}',
      '#main footer [contenteditable="true"],',
      '[data-animate-media-viewer="true"] img,',
      '[data-animate-media-viewer="true"] video {',
      '  filter: blur(5px) !important;',
      '  transform: translateZ(0);',
      '}',
      '#pane-side [role="listitem"] [role="row"],',
      '#pane-side [role="row"] [role="listitem"] {',
      '  filter: none !important;',
      '  contain: none !important;',
      '  transform: none !important;',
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

/// Pauses or resumes CSS animations, transitions, and muted/looping inline videos
/// while the window is hidden in the system tray to lower background CPU usage.
pub fn background_throttle_script(paused: bool) -> String {
    if paused {
        r#"(function() {
  try {
    var id = 'rustchat-bg-pause';
    var style = document.getElementById(id);
    if (!style) {
      style = document.createElement('style');
      style.id = id;
      style.textContent = '*, *::before, *::after { animation-play-state: paused !important; transition: none !important; }';
      (document.head || document.documentElement).appendChild(style);
    }
    var videos = document.querySelectorAll('video');
    for (var i = 0; i < videos.length; i++) {
      var v = videos[i];
      if (!v.paused && (v.muted || v.loop)) {
        v.setAttribute('data-rustchat-paused', '1');
        v.pause();
      }
    }
  } catch (_) {}
})();"#
            .to_string()
    } else {
        r#"(function() {
  try {
    var existing = document.getElementById('rustchat-bg-pause');
    if (existing) {
      existing.remove();
    }
    var videos = document.querySelectorAll('video[data-rustchat-paused="1"]');
    for (var i = 0; i < videos.length; i++) {
      var v = videos[i];
      v.removeAttribute('data-rustchat-paused');
      var p = v.play();
      if (p && typeof p.catch === 'function') p.catch(function() {});
    }
  } catch (_) {}
})();"#
            .to_string()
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
                eprintln!("Failed to display desktop notification: {err}");
            }
        }
    });
}

/// Renders a square RGBA8888 geometric RustChat icon matching `assets/icons/rustchat.svg`.
pub fn render_app_icon_rgba(size: u32, has_unread: bool) -> Vec<u8> {
    let dim = size as usize;
    let mut data = vec![0u8; dim * dim * 4];
    let scale = 32.0 / (size as f32);

    for y in 0..dim {
        for x in 0..dim {
            let sx = (x as f32 + 0.5) * scale;
            let sy = (y as f32 + 0.5) * scale;
            let rgba = sample_icon_pixel(sx, sy, has_unread);
            let offset = (y * dim + x) * 4;
            data[offset..offset + 4].copy_from_slice(&rgba);
        }
    }

    data
}

fn sample_icon_pixel(x: f32, y: f32, has_unread: bool) -> [u8; 4] {
    if has_unread {
        let dx = x - 25.0;
        let dy = y - 7.0;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= 4.2 * 4.2 {
            return [0xEF, 0x44, 0x44, 255];
        }
        if dist_sq <= 5.5 * 5.5 {
            return [0xFF, 0xFF, 0xFF, 255];
        }
    }

    if !inside_rounded_rect(x, y, 2.0, 2.0, 30.0, 30.0, 7.0) {
        return [0, 0, 0, 0];
    }

    let in_bubble_body = inside_rounded_rect(x, y, 8.5, 9.0, 23.5, 21.5, 2.5);
    let in_bubble_tail = (9.5..=14.5).contains(&x)
        && (21.0..=24.5).contains(&y)
        && (y - 21.0) <= (14.5 - x) * 0.9;

    if in_bubble_body || in_bubble_tail {
        let in_bar_1 = (11.5..=20.5).contains(&x) && (12.5..=14.3).contains(&y);
        let in_bar_2 = (11.5..=17.5).contains(&x) && (16.0..=17.8).contains(&y);
        if in_bar_1 || in_bar_2 {
            return [0x00, 0xA8, 0x84, 255];
        }
        return [0xFF, 0xFF, 0xFF, 255];
    }

    [0x00, 0xA8, 0x84, 255]
}

fn inside_rounded_rect(
    x: f32,
    y: f32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    radius: f32,
) -> bool {
    if x < left || x > right || y < top || y > bottom {
        return false;
    }
    let cx = if x < left + radius {
        left + radius
    } else if x > right - radius {
        right - radius
    } else {
        return true;
    };
    let cy = if y < top + radius {
        top + radius
    } else if y > bottom - radius {
        bottom - radius
    } else {
        return true;
    };
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= radius * radius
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
        assert!(on_js.contains("blur(5px)"));
        assert!(on_js.contains("contain: layout style paint"));
        assert!(on_js.contains("translateZ(0)"));
        assert!(!on_js.contains("transition: filter"));
        assert!(on_js.contains("#pane-side [role=\"listitem\"] [role=\"row\"]"));
        assert!(on_js.contains(":hover"));
        assert!(on_js.contains("#pane-side"));
        assert!(on_js.contains("#main [role=\"row\"]"));
        assert!(!on_js.contains("#app"));
        assert!(!on_js.contains("body > div"));

        let off_js = privacy_blur_script(false);
        assert!(off_js.contains("rustchat-privacy-blur"));
        assert!(!off_js.contains("blur(5px)"));
    }

    #[test]
    fn test_render_app_icon_rgba() {
        let normal = render_app_icon_rgba(32, false);
        let unread = render_app_icon_rgba(32, true);
        let hi_res = render_app_icon_rgba(64, false);

        assert_eq!(normal.len(), 32 * 32 * 4);
        assert_eq!(unread.len(), 32 * 32 * 4);
        assert_eq!(hi_res.len(), 64 * 64 * 4);
        assert_ne!(normal, unread);
    }

    #[test]
    fn test_background_throttle_script() {
        let pause_js = background_throttle_script(true);
        assert!(pause_js.contains("rustchat-bg-pause"));
        assert!(pause_js.contains("animation-play-state: paused"));
        assert!(pause_js.contains("data-rustchat-paused"));

        let resume_js = background_throttle_script(false);
        assert!(resume_js.contains("rustchat-bg-pause"));
        assert!(resume_js.contains("removeAttribute('data-rustchat-paused')"));
    }
}
