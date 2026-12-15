//! Direct text insertion for approved `use_secret` requests.
//!
//! On Windows the app captures the previously focused external window and,
//! after explicit user approval, focuses that window and injects the secret
//! with `SendInput` Unicode key events. The secret is never placed on the
//! clipboard. Other platforms currently return a clear error (clipboard action
//! remains available when explicitly requested by the user).

/// A captured external window that can receive inserted text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowTarget {
    pub(crate) hwnd: isize,
    pub(crate) title: String,
}

impl WindowTarget {
    pub(crate) fn key(&self) -> isize {
        self.hwnd
    }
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

#[cfg(not(windows))]
mod platform {
    use super::WindowTarget;

    use crate::i18n::t;

    pub(super) fn foreground_target() -> Option<WindowTarget> {
        None
    }

    pub(super) fn type_text(_target: &WindowTarget, _text: &str) -> Result<(), String> {
        Err(
            t(
                "La inserción directa está disponible por ahora en Windows. Solicita action=clipboard si el usuario lo autoriza.",
                "Direct insertion is currently available on Windows only. Request action=clipboard if the user allows it.",
            )
                .to_string(),
        )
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
