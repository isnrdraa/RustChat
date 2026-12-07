use crate::i18n::Language;
use ksni::blocking::TrayMethods;

const TRAY_ICON_SIZE: i32 = 32;

/// Commands emitted from the system tray icon/menu to the GTK main loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ToggleWindow,
    ShowWindow,
    HideWindow,
    Quit,
}

#[derive(Debug)]
struct RustChatTray {
    lang: Language,
    window_visible: bool,
    total_unread: u32,
    tx: async_channel::Sender<TrayCommand>,
}

impl ksni::Tray for RustChatTray {
    fn id(&self) -> String {
        "rustchat".to_string()
    }

    fn title(&self) -> String {
        if self.total_unread > 0 {
            format!("RustChat ({})", self.total_unread)
        } else {
            "RustChat".to_string()
        }
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.lang.tray_tooltip(self.total_unread),
            ..Default::default()
        }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![render_tray_icon(self.total_unread > 0)]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send_blocking(TrayCommand::ToggleWindow);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;

        let (toggle_label, toggle_cmd) = if self.window_visible {
            (self.lang.tray_hide(), TrayCommand::HideWindow)
        } else {
            (self.lang.tray_show(), TrayCommand::ShowWindow)
        };

        vec![
            StandardItem {
                label: toggle_label.to_string(),
                activate: Box::new(move |this: &mut Self| {
                    let _ = this.tx.send_blocking(toggle_cmd);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: self.lang.tray_quit().to_string(),
                icon_name: "application-exit".to_string(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send_blocking(TrayCommand::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Thread-safe handle for updating the StatusNotifierItem tray state from the GTK UI.
#[derive(Clone)]
pub struct TrayHandle {
    handle: ksni::blocking::Handle<RustChatTray>,
}

impl TrayHandle {
    /// Spawns the background StatusNotifierItem D-Bus service and returns its handle and command receiver.
    pub fn spawn(lang: Language) -> Result<(Self, async_channel::Receiver<TrayCommand>), String> {
        let (tx, rx) = async_channel::unbounded();
        let tray = RustChatTray {
            lang,
            window_visible: true,
            total_unread: 0,
            tx,
        };
        let handle = tray
            .spawn()
            .map_err(|err| format!("Failed to start system tray: {err}"))?;
        Ok((Self { handle }, rx))
    }

    pub fn set_language(&self, lang: Language) {
        self.handle.update(move |tray| {
            tray.lang = lang;
        });
    }

    pub fn set_window_visible(&self, visible: bool) {
        self.handle.update(move |tray| {
            tray.window_visible = visible;
        });
    }

    pub fn set_total_unread(&self, unread: u32) {
        self.handle.update(move |tray| {
            tray.total_unread = unread;
        });
    }

    pub fn shutdown(&self) {
        self.handle.shutdown();
    }
}

/// Renders a 32x32 ARGB32 geometric tray icon matching `assets/icons/rustchat.svg`.
pub fn render_tray_icon(has_unread: bool) -> ksni::Icon {
    let size = TRAY_ICON_SIZE as usize;
    let mut data = vec![0u8; size * size * 4];

    for y in 0..size {
        for x in 0..size {
            let argb = sample_tray_pixel(x as f32 + 0.5, y as f32 + 0.5, has_unread);
            let offset = (y * size + x) * 4;
            data[offset..offset + 4].copy_from_slice(&argb);
        }
    }

    ksni::Icon {
        width: TRAY_ICON_SIZE,
        height: TRAY_ICON_SIZE,
        data,
    }
}

fn sample_tray_pixel(x: f32, y: f32, has_unread: bool) -> [u8; 4] {
    if has_unread {
        let dx = x - 25.0;
        let dy = y - 7.0;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= 4.2 * 4.2 {
            return [255, 0xEF, 0x44, 0x44];
        }
        if dist_sq <= 5.5 * 5.5 {
            return [255, 0xFF, 0xFF, 0xFF];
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
            return [255, 0x00, 0xA8, 0x84];
        }
        return [255, 0xFF, 0xFF, 0xFF];
    }

    [255, 0x00, 0xA8, 0x84]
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
    fn test_render_tray_icon_dimensions_and_badge() {
        let normal = render_tray_icon(false);
        let unread = render_tray_icon(true);

        assert_eq!(normal.width, TRAY_ICON_SIZE);
        assert_eq!(normal.height, TRAY_ICON_SIZE);
        assert_eq!(normal.data.len(), (TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4) as usize);

        assert_eq!(unread.width, TRAY_ICON_SIZE);
        assert_eq!(unread.height, TRAY_ICON_SIZE);
        assert_eq!(unread.data.len(), normal.data.len());
        assert_ne!(normal.data, unread.data);
    }
}
