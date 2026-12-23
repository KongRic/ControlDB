mod i18n;
mod runtime;
mod services;
mod state;
mod ui;

use gpui_kit::*;

use crate::ui::DbmApp;

fn main() {
    application()
        .with_assets(assets::Assets)
        .run(|cx| {
            set_macos_dock_icon();
            init(cx);
            cx.activate(true);
            cx.on_action(|_: &crate::ui::menu_bar::Quit, cx| cx.quit());
            crate::ui::menu_bar::register_native_keybindings(cx);
            open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                        None,
                        size(px(1280.), px(800.)),
                        cx,
                    ))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("ControlDB".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| DbmApp::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}

#[cfg(target_os = "macos")]
fn set_macos_dock_icon() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    const LOGO_PNG: &[u8] = include_bytes!("../assets/logo.png");

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let data = NSData::with_bytes(LOGO_PNG);
    if let Some(image) = NSImage::initWithData(mtm.alloc::<NSImage>(), &data) {
        let app = NSApplication::sharedApplication(mtm);
        unsafe {
            app.setApplicationIconImage(Some(&image));
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn set_macos_dock_icon() {}
