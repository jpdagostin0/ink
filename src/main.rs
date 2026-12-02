mod ancs;
mod app;
mod assets;
mod ble;
mod demo;
mod model;
mod pairing;
mod stream;
mod style;

use gpui_kit::{
    component::{Theme, ThemeMode},
    *,
};

use crate::{app::Ink, model::Command};

const APP_ID: &str = "dev.jbisfun.ink";

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ink=info".into()),
        )
        .init();

    let (events, receiver) = futures::channel::mpsc::unbounded();
    let commands = if std::env::args().any(|arg| arg == "--demo") {
        demo::send(&events);
        tokio::sync::mpsc::unbounded_channel().0
    } else {
        ble::spawn(events)
    };

    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            assets::load_fonts(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            Theme::global_mut(cx).font_family = assets::FONT_FAMILY.into();

            let options = WindowOptions {
                app_id: Some(APP_ID.into()),
                titlebar: Some(TitlebarOptions {
                    title: Some("ink".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::centered(size(px(420.), px(700.)), cx)),
                window_min_size: Some(size(px(340.), px(480.))),
                ..Default::default()
            };
            let shutdown = commands.clone();
            if let Err(error) = gpui_kit::open_window(options, cx, move |_, cx| {
                cx.new(|cx| Ink::new(commands, receiver, cx))
            }) {
                tracing::error!("could not open window: {error:#}");
                cx.quit();
            }
            cx.on_window_closed(move |cx, _| {
                let (done, finished) = std::sync::mpsc::channel();
                if shutdown.send(Command::Shutdown(done)).is_ok() {
                    let _ = finished.recv_timeout(std::time::Duration::from_secs(2));
                }
                cx.quit();
            })
            .detach();
        });
}
