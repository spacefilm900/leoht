//! The Tauri application: the window, the menu, the `leoht://` thumbnail protocol, and the
//! messages from the [`Bridge`] delivered to the web view as events.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::http::{Response, StatusCode, header};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::bridge::{Bridge, Sink};
use crate::dto::UiEvent;
use crate::start::StartOptions;
use crate::thumbs::{Reply, parse};

/// What every command can reach.
pub struct AppState {
    /// The backend, view and thumbnail requests.
    pub bridge: Bridge,
    /// Where messages for the web view go (also used directly for dialog failures).
    pub sink: Arc<dyn Sink>,
    /// What the app was asked to do at start.
    pub start: StartOptions,
    /// True once the web view has said it is ready (a reload must not open the folder again).
    pub started: std::sync::atomic::AtomicBool,
}

/// Delivers messages to the web view as Tauri events.
struct WebView(AppHandle);

impl Sink for WebView {
    fn emit(&self, event: UiEvent) {
        let name = event.name();
        // An event can only fail to send while the window is closing; nothing to do then.
        let _ = match event {
            UiEvent::Opened(name_shown) => self.0.emit(name, name_shown),
            UiEvent::Tree(rows) => self.0.emit(name, rows),
            UiEvent::Scan(scan) => self.0.emit(name, scan),
            UiEvent::Folder(folder) => self.0.emit(name, folder),
            UiEvent::Rows(rows) => self.0.emit(name, rows),
            UiEvent::Failure(failure) => self.0.emit(name, failure),
            UiEvent::Placeholder(news) => self.0.emit(name, news),
        };
    }
}

/// The HTTP answer to a thumbnail request.
fn response(reply: Reply) -> Response<Vec<u8>> {
    let (status, mime, body) = match reply {
        Reply::Image { bytes, mime } => (StatusCode::OK, mime, bytes),
        Reply::Placeholder(words) => (StatusCode::NOT_FOUND, "text/plain", words.into_bytes()),
        Reply::Gone => (StatusCode::GONE, "text/plain", Vec::new()),
        Reply::Bad => (StatusCode::BAD_REQUEST, "text/plain", Vec::new()),
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        // Same URL, same picture within one view: let the web engine keep it while scrolling.
        .header(header::CACHE_CONTROL, "max-age=600")
        // Lets the colour check read pixels back from a canvas.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(body)
        .unwrap_or_default()
}

/// The menu bar: the Mac's usual menus plus File > Choose a folder… (Command-O).
fn menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let open = MenuItem::with_id(
        app,
        "open",
        leoht_ui_model::Str::OpenFolderLabel.text(),
        true,
        Some("CmdOrCtrl+O"),
    )?;
    let app_menu = Submenu::with_items(
        app,
        "Leoht",
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let file = Submenu::with_items(app, "File", true, &[&open])?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::fullscreen(app, None)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &file, &edit, &window])
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Runs the app until its window is closed.
///
/// # Errors
/// Returns Tauri's error if the window or the web view cannot be created.
pub fn run() -> tauri::Result<()> {
    let start = StartOptions::from(
        std::env::args().skip(1),
        |n| std::env::var(n).ok(),
        now_ms(),
    );
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("leoht", |ctx, request, responder| {
            let uri = request.uri();
            let state = ctx.app_handle().state::<AppState>();
            if let (Some(name), Some(dir)) = (
                uri.path().strip_prefix(crate::colour::PREFIX),
                state.start.colour_dir.as_deref(),
            ) {
                let name = percent_encoding::percent_decode_str(name).decode_utf8_lossy();
                responder.respond(response(crate::colour::serve(dir, &name)));
                return;
            }
            match parse(uri.path(), uri.query()) {
                Some(asked) => state.bridge.thumbnail(
                    asked,
                    Box::new(move |reply| responder.respond(response(reply))),
                ),
                None => responder.respond(response(Reply::Bad)),
            }
        })
        .menu(menu)
        .on_menu_event(|app, event| {
            if event.id() == "open" {
                crate::commands::pick_and_open(app);
            }
        })
        .setup(move |app| {
            let sink: Arc<dyn Sink> = Arc::new(WebView(app.handle().clone()));
            app.manage(AppState {
                bridge: Bridge::start(Arc::clone(&sink)),
                sink,
                start,
                started: std::sync::atomic::AtomicBool::new(false),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            crate::commands::ready,
            crate::commands::choose_folder,
            crate::commands::select_folder,
            crate::commands::toggle_folder,
            crate::commands::folder_key,
            crate::commands::request_rows,
            crate::commands::grid_layout,
            crate::commands::bench_report,
            crate::commands::colour_report,
        ])
        .run(tauri::generate_context!())
}
