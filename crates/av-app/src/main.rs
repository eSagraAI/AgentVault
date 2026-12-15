#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod assets;
mod autofill;
mod i18n;
mod mcp_remote;
mod site_icons;
mod tailscale;
mod theme;
mod tray;
mod typing;
mod update;

use std::borrow::Cow;

use app::AppView;
use assets::Assets;
use gpui::{
    App, AppContext, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use gpui_platform::application;

fn load_bundled_fonts(cx: &App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/geist/Geist-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/geist/Geist-Medium.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/geist/Geist-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/geist/Geist-Bold.ttf")),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/geist/GeistMono-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/geist/GeistMono-Medium.ttf"
        )),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("agentvault: no se pudieron cargar las fuentes incluidas: {error:#}");
    }
}

fn main() {
    i18n::init();
    application().with_assets(Assets).run(|cx: &mut App| {
        load_bundled_fonts(cx);
        let bounds = Bounds::centered(None, size(px(1240.0), px(800.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(760.0), px(680.0))),
            titlebar: Some(TitlebarOptions {
                title: Some("AgentVault".into()),
                appears_transparent: cfg!(target_os = "windows"),
                ..Default::default()
            }),
            app_id: Some("agentvault".to_string()),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let view = cx.new(AppView::new);
            let focus_handle = view.read(cx).focus_handle.clone();
            window.focus(&focus_handle, cx);
            view.update(cx, |view, cx| view.observe_bounds(window, cx));
            view
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
