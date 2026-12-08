use crate::i18n::Language;
use crate::web_common::render_app_icon_rgba;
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
    icon_normal: ksni::Icon,
    icon_unread: ksni::Icon,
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
        let icon = if self.total_unread > 0 {
            &self.icon_unread
        } else {
            &self.icon_normal
        };
        vec![icon.clone()]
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
            icon_normal: render_tray_icon(false),
            icon_unread: render_tray_icon(true),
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
    let mut data = render_app_icon_rgba(TRAY_ICON_SIZE as u32, has_unread);
    let (chunks, _) = data.as_chunks_mut::<4>();
    for pixel in chunks {
        pixel.rotate_right(1); // RGBA -> ARGB
    }

    ksni::Icon {
        width: TRAY_ICON_SIZE,
        height: TRAY_ICON_SIZE,
        data,
    }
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
        assert_eq!(
            normal.data.len(),
            (TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4) as usize
        );

        assert_eq!(unread.width, TRAY_ICON_SIZE);
        assert_eq!(unread.height, TRAY_ICON_SIZE);
        assert_eq!(unread.data.len(), normal.data.len());
        assert_ne!(normal.data, unread.data);
    }
}
