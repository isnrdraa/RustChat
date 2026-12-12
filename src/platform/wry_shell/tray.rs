use super::app::AppEvent;
use crate::i18n::Language;
use crate::web_common::render_app_icon_rgba;
use tao::event_loop::EventLoopProxy;
use tray_icon::menu::{Menu, MenuId, MenuItem, PredefinedMenuItem};
#[cfg(target_os = "windows")]
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
#[cfg(not(target_os = "windows"))]
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub const TRAY_TOGGLE_ID: &str = "tray.toggle";
pub const TRAY_QUIT_ID: &str = "tray.quit";

pub struct DesktopTray {
    tray_icon: TrayIcon,
    toggle_item: MenuItem,
    quit_item: MenuItem,
    icon_normal: Icon,
    icon_unread: Icon,
    lang: Language,
    window_visible: bool,
    total_unread: u32,
}

impl DesktopTray {
    pub fn spawn(lang: Language, proxy: EventLoopProxy<AppEvent>) -> Result<Self, String> {
        let toggle_item =
            MenuItem::with_id(MenuId::new(TRAY_TOGGLE_ID), lang.tray_hide(), true, None);
        let sep = PredefinedMenuItem::separator();
        let quit_item = MenuItem::with_id(MenuId::new(TRAY_QUIT_ID), lang.tray_quit(), true, None);

        let menu = Menu::with_items(&[&toggle_item, &sep, &quit_item])
            .map_err(|e| format!("Failed to create tray menu: {e}"))?;

        let icon_normal = Icon::from_rgba(render_app_icon_rgba(32, false), 32, 32)
            .map_err(|e| format!("Invalid tray icon RGBA: {e}"))?;
        let icon_unread = Icon::from_rgba(render_app_icon_rgba(32, true), 32, 32)
            .map_err(|e| format!("Invalid tray icon RGBA: {e}"))?;

        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(lang.tray_tooltip(0))
            .with_icon(icon_normal.clone())
            .with_menu_on_left_click(cfg!(target_os = "macos"))
            .build()
            .map_err(|e| format!("Failed to build system tray icon: {e}"))?;

        #[cfg(target_os = "windows")]
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = proxy.send_event(AppEvent::TrayToggle);
            }
        }));
        #[cfg(not(target_os = "windows"))]
        let _ = proxy;

        Ok(Self {
            tray_icon,
            toggle_item,
            quit_item,
            icon_normal,
            icon_unread,
            lang,
            window_visible: true,
            total_unread: 0,
        })
    }

    pub fn set_language(&mut self, lang: Language) {
        self.lang = lang;
        self.refresh_labels();
    }

    pub fn set_window_visible(&mut self, visible: bool) {
        self.window_visible = visible;
        self.refresh_labels();
    }

    pub fn set_total_unread(&mut self, unread: u32) {
        if self.total_unread == unread {
            return;
        }
        let had_unread = self.total_unread > 0;
        let has_unread = unread > 0;
        self.total_unread = unread;
        let _ = self.tray_icon.set_tooltip(Some(self.lang.tray_tooltip(unread)));
        if had_unread != has_unread {
            let icon = if has_unread {
                self.icon_unread.clone()
            } else {
                self.icon_normal.clone()
            };
            let _ = self.tray_icon.set_icon(Some(icon));
        }
    }

    fn refresh_labels(&self) {
        let toggle_text = if self.window_visible {
            self.lang.tray_hide()
        } else {
            self.lang.tray_show()
        };
        self.toggle_item.set_text(toggle_text);
        self.quit_item.set_text(self.lang.tray_quit());
        let _ = self
            .tray_icon
            .set_tooltip(Some(self.lang.tray_tooltip(self.total_unread)));
    }
}
