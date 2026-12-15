//! Direct text insertion for approved `use_secret` requests.
//!
//! The app captures the previously focused external window. After explicit
//! user approval it re-focuses that exact window (or PID on macOS), verifies
//! focus, and injects the secret without placing it on the clipboard.
#[cfg(unix)]
use std::hash::{Hash, Hasher};

/// A captured external window that can receive inserted text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowTarget {
    pub(crate) hwnd: isize,
    pub(crate) title: String,
    pub(crate) native_id: String,
    pub(crate) process_id: u64,
}

impl WindowTarget {
    pub(crate) fn key(&self) -> isize {
        self.hwnd
    }
}

#[cfg(unix)]
fn stable_key(native_id: &str) -> isize {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    native_id.hash(&mut hasher);
    hasher.finish() as isize
}

#[cfg(windows)]
mod platform {
    use std::{mem::size_of, thread, time::Duration};

    use crate::i18n::t;

    use windows_sys::Win32::{
        Foundation::HWND,
        UI::{
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
                SendInput, VK_RETURN,
            },
            WindowsAndMessaging::{
                GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
                GetWindowThreadProcessId, IsWindow, SW_RESTORE, SetForegroundWindow, ShowWindow,
            },
        },
    };

    use super::WindowTarget;

    pub(super) fn foreground_target() -> Option<WindowTarget> {
        // SAFETY: Win32 calls with valid handles/buffers; no pointers escape.
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        // SAFETY: `pid` is a valid out-pointer; function returns thread id.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if pid == std::process::id() {
            return None;
        }
        // SAFETY: window handle obtained from GetForegroundWindow.
        let length = unsafe { GetWindowTextLengthW(hwnd) };
        if length <= 0 {
            return None;
        }
        let mut buffer = vec![0u16; length as usize + 1];
        // SAFETY: buffer has capacity length+1 and is valid for writes.
        let written = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
        if written <= 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&buffer[..written as usize])
            .trim()
            .to_string();
        if title.is_empty() {
            return None;
        }
        Some(WindowTarget {
            hwnd: hwnd as isize,
            title,
            native_id: String::new(),
            process_id: u64::from(pid),
        })
    }

    pub(super) fn type_text(target: &WindowTarget, text: &str) -> Result<(), String> {
        let hwnd = target.hwnd as HWND;
        // SAFETY: basic validity check on the captured handle.
        if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
            return Err(
                t(
                    "La ventana destino ya no está disponible. Enfoca la aplicación de destino y vuelve a intentarlo.",
                    "The target window is no longer available. Focus the target application and try again.",
                )
                .to_string(),
            );
        }

        // SAFETY: Win32 focus calls with a valid handle.
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
        thread::sleep(Duration::from_millis(120));
        // SAFETY: querying current foreground window.
        let current = unsafe { GetForegroundWindow() };
        if current != hwnd {
            return Err(
                t(
                    "No se pudo enfocar la ventana destino. Trae la aplicación de destino al frente e inténtalo de nuevo.",
                    "Could not focus the target window. Bring the target application to the front and try again.",
                )
                .to_string(),
            );
        }

        let inputs = build_unicode_inputs(text);
        if inputs.is_empty() {
            return Ok(());
        }
        // SAFETY: `inputs` is a valid slice of INPUT structs; size matches.
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        if sent as usize != inputs.len() {
            return Err(
                t(
                    "El sistema bloqueó la inserción de texto. Comprueba que la ventana destino admite teclado.",
                    "The system blocked text insertion. Check that the target window accepts keyboard input.",
                )
                .to_string(),
            );
        }
        Ok(())
    }

    fn key_input(vk: u16, scan: u16, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn build_unicode_inputs(text: &str) -> Vec<INPUT> {
        let mut inputs = Vec::new();
        for ch in text.chars() {
            if ch == '\n' || ch == '\r' {
                inputs.push(key_input(VK_RETURN, 0, 0));
                inputs.push(key_input(VK_RETURN, 0, KEYEVENTF_KEYUP));
                continue;
            }
            let mut units = [0u16; 2];
            for unit in ch.encode_utf16(&mut units) {
                inputs.push(key_input(0, *unit, KEYEVENTF_UNICODE));
                inputs.push(key_input(0, *unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
            }
        }
        inputs
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::{process::Command, thread, time::Duration};

    use active_win_pos_rs::get_active_window;
    use enigo::{Enigo, Keyboard, Settings};

    use super::{WindowTarget, stable_key};
    use crate::i18n::t;

    pub(super) fn foreground_target() -> Option<WindowTarget> {
        let active = get_active_window().ok()?;
        if active.process_id == u64::from(std::process::id()) {
            return None;
        }
        let title = if active.title.trim().is_empty() {
            active.app_name.trim().to_string()
        } else {
            active.title.trim().to_string()
        };
        if title.is_empty() {
            return None;
        }
        let native_id = active.window_id.clone();
        Some(WindowTarget {
            hwnd: stable_key(&native_id),
            title,
            native_id,
            process_id: active.process_id,
        })
    }

    pub(super) fn type_text(target: &WindowTarget, text: &str) -> Result<(), String> {
        // Bring the captured process back to the front without putting the
        // secret in any command line. Only the numeric PID is in the script.
        let script = format!(
            "tell application \"System Events\" to set frontmost of (first process whose unix id is {}) to true",
            target.process_id
        );
        let status = Command::new("osascript")
            .arg("-e")
            .arg(&script)
            .status()
            .map_err(|err| format!("osascript: {err}"))?;
        if !status.success() {
            return Err(
                t(
                    "No se pudo enfocar la ventana destino. Concede permiso de Accesibilidad a AgentVault y vuelve a intentarlo.",
                    "Could not focus the target window. Grant Accessibility permission to AgentVault and try again.",
                )
                .to_string(),
            );
        }
        thread::sleep(Duration::from_millis(150));
        if let Ok(active) = get_active_window()
            && active.process_id != target.process_id
        {
            return Err(
                t(
                    "La ventana destino no quedó en primer plano. Enfoca la aplicación de destino y vuelve a intentarlo.",
                    "The target window did not come to the front. Focus the target application and try again.",
                )
                .to_string(),
            );
        }
        let settings = Settings {
            open_prompt_to_get_permissions: true,
            ..Settings::default()
        };
        let mut enigo = Enigo::new(&settings).map_err(|err| format!("macOS input error: {err}"))?;
        enigo.text(text).map_err(|err| {
            format!(
                "{}: {err}",
                t(
                    "No se pudo insertar el texto (revisa el permiso de Accesibilidad).",
                    "Could not insert text (check Accessibility permission).",
                )
            )
        })
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use std::{thread, time::Duration};

    use enigo::{Enigo, Keyboard, Settings};
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, Window},
    };

    use super::{WindowTarget, stable_key};
    use crate::i18n::t;

    fn intern(conn: &impl ConnectionExt, name: &[u8]) -> Option<u32> {
        conn.intern_atom(false, name)
            .ok()?
            .reply()
            .ok()
            .map(|reply| reply.atom)
    }

    fn active_window(conn: &impl ConnectionExt, root: Window) -> Option<Window> {
        let atom = intern(conn, b"_NET_ACTIVE_WINDOW")?;
        let reply = conn
            .get_property(false, root, atom, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        reply.value32()?.next()
    }

    fn window_title(conn: &impl ConnectionExt, window: Window) -> Option<String> {
        if let Some(utf8) = intern(conn, b"UTF8_STRING")
            && let Some(name) = intern(conn, b"_NET_WM_NAME")
            && let Ok(reply) = conn
                .get_property(false, window, name, utf8, 0, 256)
                .ok()?
                .reply()
            && !reply.value.is_empty()
            && let Ok(title) = String::from_utf8(reply.value)
        {
            let title = title.trim().to_string();
            if !title.is_empty() {
                return Some(title);
            }
        }
        let reply = conn
            .get_property(false, window, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 256)
            .ok()?
            .reply()
            .ok()?;
        let title = String::from_utf8_lossy(&reply.value).trim().to_string();
        (!title.is_empty()).then_some(title)
    }

    fn window_pid(conn: &impl ConnectionExt, window: Window) -> u64 {
        let Some(atom) = intern(conn, b"_NET_WM_PID") else {
            return 0;
        };
        conn.get_property(false, window, atom, AtomEnum::CARDINAL, 0, 1)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .and_then(|reply| reply.value32().and_then(|mut values| values.next()))
            .map(u64::from)
            .unwrap_or(0)
    }

    pub(super) fn foreground_target() -> Option<WindowTarget> {
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen_num)?.root;
        let window = active_window(&conn, root)?;
        if window == 0 || window == root {
            return None;
        }
        let pid = window_pid(&conn, window);
        if pid != 0 && pid == u64::from(std::process::id()) {
            return None;
        }
        let title = window_title(&conn, window).unwrap_or_else(|| "X11 window".to_string());
        let native_id = window.to_string();
        Some(WindowTarget {
            hwnd: stable_key(&native_id),
            title,
            native_id,
            process_id: pid,
        })
    }

    pub(super) fn type_text(target: &WindowTarget, text: &str) -> Result<(), String> {
        let window: Window = target.native_id.parse().map_err(|_| {
            t(
                "La ventana destino ya no está disponible.",
                "The target window is no longer available.",
            )
            .to_string()
        })?;
        let (conn, screen_num) = x11rb::connect(None).map_err(|err| {
            format!(
                "{}: {err}",
                t(
                    "No se pudo conectar con el servidor X11 (en Wayland usa action=clipboard).",
                    "Could not connect to the X11 server (on Wayland use action=clipboard).",
                )
            )
        })?;
        let root = conn
            .setup()
            .roots
            .get(screen_num)
            .ok_or_else(|| "no X11 screen".to_string())?
            .root;
        let active_atom = intern(&conn, b"_NET_ACTIVE_WINDOW").ok_or_else(|| {
            t(
                "El gestor de ventanas no soporta _NET_ACTIVE_WINDOW.",
                "The window manager does not support _NET_ACTIVE_WINDOW.",
            )
            .to_string()
        })?;
        let event = ClientMessageEvent::new(32, window, active_atom, [1u32, 0, 0, 0, 0]);
        conn.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        )
        .map_err(|err| format!("focus event: {err}"))?;
        conn.flush().map_err(|err| format!("focus flush: {err}"))?;
        thread::sleep(Duration::from_millis(140));
        if let Some(current) = active_window(&conn, root)
            && current != window
        {
            return Err(
                t(
                    "No se pudo enfocar la ventana destino. Trae la aplicación de destino al frente e inténtalo de nuevo.",
                    "Could not focus the target window. Bring the target application to the front and try again.",
                )
                .to_string(),
            );
        }
        let settings = Settings {
            linux_delay: 8,
            ..Settings::default()
        };
        let mut enigo = Enigo::new(&settings).map_err(|err| format!("X11 input error: {err}"))?;
        enigo.text(text).map_err(|err| {
            format!(
                "{}: {err}",
                t(
                    "No se pudo insertar el texto en la ventana X11.",
                    "Could not insert text into the X11 window.",
                )
            )
        })
    }
}

/// Captures the currently focused window when it does not belong to AgentVault.
pub(crate) fn foreground_target() -> Option<WindowTarget> {
    platform::foreground_target()
}

/// Inserts `text` into the captured external window using Unicode key events.
pub(crate) fn type_text(target: &WindowTarget, text: &str) -> Result<(), String> {
    platform::type_text(target, text)
}
