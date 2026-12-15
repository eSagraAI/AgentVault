//! System tray integration for background mode.
//!
//! The tray icon is created on the main thread (required by Windows and
//! macOS), kept hidden while the window is visible, and shown when closing
//! AgentVault with "keep in background" enabled. Its menu offers Open and
//! Quit; left-click/double-click also restores the window.

use image::imageops::FilterType;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

use crate::i18n::t;

const MENU_SHOW_ID: &str = "agentvault-tray-show";
const MENU_QUIT_ID: &str = "agentvault-tray-quit";
const TRAY_ICON_SIZE: u32 = 32;

/// Action requested from the tray icon or its context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrayAction {
    /// Restore and focus the main window.
    Show,
    /// Exit the application completely.
    Quit,
}

/// Owns the native tray icon and its menu items.
pub(crate) struct TrayController {
    tray: TrayIcon,
    show_item: MenuItem,
    quit_item: MenuItem,
}

impl TrayController {
    /// Creates the tray icon hidden, ready to be shown when backgrounding.
    pub(crate) fn new() -> Result<Self, String> {
        let show_item = MenuItem::with_id(
            MENU_SHOW_ID,
            t("Abrir AgentVault", "Open AgentVault"),
            true,
            None,
        );
        let quit_item = MenuItem::with_id(
            MENU_QUIT_ID,
            t("Salir de AgentVault", "Quit AgentVault"),
            true,
            None,
        );
        let menu = Menu::new();
        menu.append_items(&[&show_item, &PredefinedMenuItem::separator(), &quit_item])
            .map_err(|err| format!("no se pudo construir el menú de bandeja: {err}"))?;

        let icon = load_icon()?;
        let tray = TrayIconBuilder::new()
            .with_tooltip("AgentVault")
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_menu_on_right_click(true)
            .build()
            .map_err(|err| format!("no se pudo crear el icono de bandeja: {err}"))?;
        tray.set_visible(false)
            .map_err(|err| format!("no se pudo ocultar el icono de bandeja: {err}"))?;

        Ok(Self {
            tray,
            show_item,
            quit_item,
        })
    }

    /// Shows or hides the icon and updates its tooltip.
    pub(crate) fn set_visible(&self, visible: bool, tooltip: &str) -> Result<(), String> {
        self.tray
            .set_tooltip(Some(tooltip))
            .map_err(|err| format!("no se pudo actualizar el tooltip de bandeja: {err}"))?;
        self.tray
            .set_visible(visible)
            .map_err(|err| format!("no se pudo cambiar la visibilidad de bandeja: {err}"))
    }

    /// Refreshes menu labels after the UI language changes.
    pub(crate) fn refresh_labels(&self) {
        self.show_item
            .set_text(t("Abrir AgentVault", "Open AgentVault"));
        self.quit_item
            .set_text(t("Salir de AgentVault", "Quit AgentVault"));
    }
}

fn load_icon() -> Result<Icon, String> {
    let bytes = include_bytes!("../../../assets/branding/agentvault-mark.png");
    let image = image::load_from_memory(bytes)
        .map_err(|err| format!("no se pudo cargar el icono de bandeja: {err}"))?;
    let resized = image
        .resize_exact(TRAY_ICON_SIZE, TRAY_ICON_SIZE, FilterType::Lanczos3)
        .to_rgba8();
    let (width, height) = resized.dimensions();
    Icon::from_rgba(resized.into_raw(), width, height)
        .map_err(|err| format!("icono de bandeja inválido: {err}"))
}

/// Maps a menu event id to an action (separated for unit tests).
pub(crate) fn action_for_menu_id(id: &str) -> Option<TrayAction> {
    match id {
        MENU_SHOW_ID => Some(TrayAction::Show),
        MENU_QUIT_ID => Some(TrayAction::Quit),
        _ => None,
    }
}

/// Drains pending tray clicks and menu events on the UI thread.
pub(crate) fn poll_events() -> Vec<TrayAction> {
    let mut actions = Vec::new();
    while let Ok(event) = TrayIconEvent::receiver().try_recv() {
        match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => actions.push(TrayAction::Show),
            _ => {}
        }
    }
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        if let Some(action) = action_for_menu_id(event.id().as_ref()) {
            actions.push(action);
        }
    }
    actions
}

/// Hides the main window from the taskbar while keeping the process alive.
pub(crate) fn hide_window(window: &gpui::Window) {
    #[cfg(target_os = "windows")]
    {
        if let Some(hwnd) = windows_hwnd(window) {
            // SAFETY: valid HWND owned by the running GPUI window.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::ShowWindowAsync(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE,
                );
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        window.minimize_window();
    }
}

/// Restores the hidden/minimized window and brings it to the foreground.
pub(crate) fn show_window(window: &gpui::Window) {
    #[cfg(target_os = "windows")]
    {
        if let Some(hwnd) = windows_hwnd(window) {
            // SAFETY: valid HWND owned by the running GPUI window.
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    SW_RESTORE, SW_SHOW, ShowWindowAsync,
                };
                ShowWindowAsync(hwnd, SW_SHOW);
                ShowWindowAsync(hwnd, SW_RESTORE);
            }
        }
    }
    window.activate_window();
}

#[cfg(target_os = "windows")]
fn windows_hwnd(window: &gpui::Window) -> Option<windows_sys::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => {
            Some(handle.hwnd.get() as windows_sys::Win32::Foundation::HWND)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_tray_menu_actions() {
        assert_eq!(action_for_menu_id(MENU_SHOW_ID), Some(TrayAction::Show));
        assert_eq!(action_for_menu_id(MENU_QUIT_ID), Some(TrayAction::Quit));
        assert_eq!(action_for_menu_id("unknown"), None);
    }

    #[test]
    fn icon_asset_decodes_to_rgba() {
        let icon = load_icon().expect("branding mark must decode");
        // Icon has no direct pixel access; successful construction is enough.
        drop(icon);
    }
}
