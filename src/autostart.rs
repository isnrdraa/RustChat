use std::path::Path;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::path::PathBuf;

/// Builds the XDG `.desktop` entry contents for `~/.config/autostart/rustchat.desktop`.
#[allow(dead_code)]
pub fn build_linux_desktop_entry(exe_path: &Path) -> String {
    format!(
        "[Desktop Entry]
Type=Application
Name=RustChat
Comment=WhatsApp Web desktop client
Exec=\"{}\" --start-minimized
Icon=rustchat
Terminal=false
Categories=Network;InstantMessaging;Chat;
X-GNOME-Autostart-enabled=true
",
        exe_path.display()
    )
}

/// Builds the Windows Registry `Run` command value launching minimized to the system tray.
#[allow(dead_code)]
pub fn build_windows_run_value(exe_path: &Path) -> String {
    format!("\"{}\" --start-minimized", exe_path.display())
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Builds the macOS LaunchAgent `.plist` contents for `~/Library/LaunchAgents/id.rustchat.app.plist`.
#[allow(dead_code)]
pub fn build_macos_launch_agent_plist(exe_path: &Path) -> String {
    let escaped_exe = xml_escape(&exe_path.display().to_string());
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>id.rustchat.app</string>
  <key>ProgramArguments</key>
  <array>
    <string>{escaped_exe}</string>
    <string>--start-minimized</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
</dict>
</plist>
"#
    )
}

#[cfg(target_os = "macos")]
fn autostart_plist_path() -> PathBuf {
    let fallback_home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    fallback_home
        .join("Library")
        .join("LaunchAgents")
        .join("id.rustchat.app.plist")
}

#[cfg(target_os = "linux")]
fn autostart_desktop_path() -> PathBuf {
    let fallback_home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    dirs::config_dir()
        .unwrap_or_else(|| fallback_home.join(".config"))
        .join("autostart")
        .join("rustchat.desktop")
}

/// Returns whether autostart on login is currently enabled for the active user.
pub fn is_enabled() -> bool {
    #[cfg(target_os = "linux")]
    {
        autostart_desktop_path().exists()
    }

    #[cfg(target_os = "windows")]
    {
        windows_impl::is_enabled()
    }

    #[cfg(target_os = "macos")]
    {
        autostart_plist_path().exists()
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        false
    }
}

/// Enables or disables starting RustChat automatically at user login (minimized to tray).
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let path = autostart_desktop_path();
        if enabled {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create autostart directory: {e}"))?;
            }
            let exe = std::env::current_exe()
                .unwrap_or_else(|_| PathBuf::from("/usr/bin/rustchat"));
            std::fs::write(&path, build_linux_desktop_entry(&exe))
                .map_err(|e| format!("Failed to write autostart file: {e}"))?;
        } else if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|e| format!("Failed to remove autostart file: {e}"))?;
        }
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        windows_impl::set_enabled(enabled)
    }

    #[cfg(target_os = "macos")]
    {
        let path = autostart_plist_path();
        if enabled {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create LaunchAgents directory: {e}"))?;
            }
            let exe = std::env::current_exe()
                .unwrap_or_else(|_| PathBuf::from("/Applications/RustChat.app/Contents/MacOS/rustchat"));
            std::fs::write(&path, build_macos_launch_agent_plist(&exe))
                .map_err(|e| format!("Failed to write LaunchAgent plist: {e}"))?;
        } else if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|e| format!("Failed to remove LaunchAgent plist: {e}"))?;
        }
        Ok(())
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = enabled;
        Err("Autostart is not supported on this platform.".to_string())
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::build_windows_run_value;
    use std::path::PathBuf;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
    };

    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const VALUE_NAME: &str = "RustChat";

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn is_enabled() -> bool {
        let subkey = to_wide_null(RUN_SUBKEY);
        let value_name = to_wide_null(VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();

        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_READ,
                &mut hkey,
            )
        };
        if status != ERROR_SUCCESS {
            return false;
        }

        let query_status = unsafe {
            RegQueryValueExW(
                hkey,
                value_name.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        unsafe {
            RegCloseKey(hkey);
        }
        query_status == ERROR_SUCCESS
    }

    pub fn set_enabled(enabled: bool) -> Result<(), String> {
        let subkey = to_wide_null(RUN_SUBKEY);
        let value_name = to_wide_null(VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();

        let open_status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if open_status != ERROR_SUCCESS {
            return Err(format!(
                "Failed to open Windows Run registry key (code {open_status})."
            ));
        }

        let op_result = if enabled {
            let exe = std::env::current_exe()
                .unwrap_or_else(|_| PathBuf::from("rustchat.exe"));
            let wide_val = to_wide_null(&build_windows_run_value(&exe));
            let status = unsafe {
                RegSetValueExW(
                    hkey,
                    value_name.as_ptr(),
                    0,
                    REG_SZ,
                    wide_val.as_ptr() as *const u8,
                    (wide_val.len() * 2) as u32,
                )
            };
            if status == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(format!("Failed to write autostart registry value (code {status})."))
            }
        } else {
            let status = unsafe { RegDeleteValueW(hkey, value_name.as_ptr()) };
            if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!("Failed to remove autostart registry value (code {status})."))
            }
        };

        unsafe {
            RegCloseKey(hkey);
        }
        op_result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_linux_desktop_entry() {
        let entry = build_linux_desktop_entry(Path::new("/usr/bin/rustchat"));
        assert!(entry.contains("Exec=\"/usr/bin/rustchat\" --start-minimized"));
        assert!(entry.contains("Icon=rustchat"));
        assert!(entry.contains("X-GNOME-Autostart-enabled=true"));
    }

    #[test]
    fn test_build_windows_run_value() {
        let val = build_windows_run_value(Path::new(r"C:\Users\User\AppData\Local\Programs\RustChat\rustchat.exe"));
        assert!(val.starts_with('"'));
        assert!(val.ends_with("--start-minimized"));
    }

    #[test]
    fn test_build_macos_launch_agent_plist() {
        let plist = build_macos_launch_agent_plist(Path::new(
            "/Applications/RustChat & Test.app/Contents/MacOS/rustchat",
        ));
        assert!(plist.contains("<string>id.rustchat.app</string>"));
        assert!(plist.contains("RustChat &amp; Test.app/Contents/MacOS/rustchat"));
        assert!(plist.contains("<string>--start-minimized</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>"));
    }
}
