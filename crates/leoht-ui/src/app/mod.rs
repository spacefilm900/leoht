//! The application: the window's panels, the backend link and the current session, tied
//! together. Each frame takes in the backend's news, reads the keys, draws, then acts on what
//! the user did. All view decisions are in `Session` and `leoht-ui-model`.

use std::path::{Path, PathBuf};

use eframe::egui;
use leoht_ui_model::empty_states::EmptyState;
use leoht_ui_model::prefs::Preferences;
use leoht_ui_model::{Action, ErrorKind, Scope, Str};

mod grid;
mod trial;

use leoht_ui_model::grid::GridLayout;

use crate::grid_panel::Texture;
use crate::link::Link;
use crate::loader::Loader;
use crate::lru::ByteLru;
use crate::places::Places;
use crate::session::{Scan, Session, View};
use crate::tree_panel::TreeInput;
use crate::{central, input, menu, shortcuts, system, tree_panel};

/// How the app starts.
#[derive(Debug, Clone, Default)]
pub struct StartOptions {
    /// Where things are kept.
    pub places: Option<Places>,
    /// A folder to open straight away (from the command line), instead of the last one.
    pub folder: Option<PathBuf>,
    /// Do not reopen the last folder (tests and the walkthrough start from the welcome screen).
    pub fresh: bool,
}

/// The application state.
#[derive(Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent switches: a window open, a scroll asked for, a dialog asked for, the focus"
)]
pub struct LeohtApp {
    places: Option<Places>,
    prefs: Preferences,
    saved: Option<String>,
    link: Option<Link>,
    session: Option<Session>,
    show_shortcuts: bool,
    scroll_tree: bool,
    choose_folder: bool,
    start_with: Option<PathBuf>,
    grid_focused: bool,
    loader: Option<Loader>,
    textures: ByteLru<String, Texture>,
    grid_generation: u64,
    grid_selected: Option<usize>,
    grid_scroll: f32,
    grid_layout: Option<GridLayout>,
    reveal: Option<usize>,
    grid_pending: bool,
    details: trial::Details,
}

impl std::fmt::Debug for LeohtApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LeohtApp")
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
}

impl LeohtApp {
    /// A new app. `prefs` are the preferences read at start-up.
    #[must_use]
    pub fn new(options: StartOptions, prefs: Preferences) -> Self {
        let start_with = options.folder.clone().or_else(|| {
            (!options.fresh)
                .then(|| prefs.last_folder.clone().map(PathBuf::from))
                .flatten()
        });
        Self {
            places: options.places,
            saved: Some(prefs.to_json()),
            prefs,
            start_with,
            ..Self::default()
        }
    }

    /// The current session, for tests and the walkthrough.
    #[must_use]
    pub const fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// The preferences as they are now.
    #[must_use]
    pub const fn prefs(&self) -> &Preferences {
        &self.prefs
    }

    /// Opens `folder`: a new session (and the backend, the first time).
    pub fn open(&mut self, ctx: &egui::Context, folder: &Path) {
        self.trial_folder_opened(folder);
        let link = self.link.get_or_insert_with(|| Link::start(ctx));
        let root = folder.to_string_lossy().into_owned();
        let remembered = (self.prefs.last_folder.as_deref() == Some(root.as_str()))
            .then(|| self.prefs.selected_folder.clone())
            .flatten();
        let cache = self
            .places
            .as_ref()
            .and_then(|p| p.cache_dir.as_ref())
            .map(|d| d.to_string_lossy().into_owned());
        let (session, command) = Session::open(&root, cache, self.prefs.sort, remembered);
        link.send([command]);
        self.session = Some(session);
        self.prefs.last_folder = Some(root);
        self.remember();
    }

    /// True if `action` can be done right now (menus grey out the rest).
    #[must_use]
    pub fn can(&self, action: Action) -> bool {
        let tree = self.session.as_ref().and_then(Session::tree).is_some();
        match action {
            Action::OpenFolder => system::has_folder_dialog(),
            Action::OpenSamples => self.samples_dir().is_some(),
            Action::Quit | Action::ShowShortcuts => true,
            Action::RevealInFinder => {
                system::has_finder()
                    && self
                        .session
                        .as_ref()
                        .and_then(Session::selected_on_disk)
                        .is_some()
            }
            Action::TryAgain => self.session.is_some(),
            Action::ExpandFolder
            | Action::CollapseFolder
            | Action::PreviousFolder
            | Action::NextFolder => tree,
            Action::CloseViewer => self.show_shortcuts,
            other => self.can_in_grid(other),
        }
    }

    fn samples_dir(&self) -> Option<&Path> {
        self.places.as_ref()?.samples_dir.as_deref()
    }

    /// Which part of the window has the keyboard.
    fn focus(&self) -> Scope {
        if self.session.as_ref().and_then(Session::tree).is_none() {
            Scope::Everywhere
        } else if self.grid_focused {
            Scope::Grid
        } else {
            Scope::Folders
        }
    }

    /// Which part of the window has the keyboard, for tests and the walkthrough.
    #[must_use]
    pub fn focused(&self) -> Scope {
        self.focus()
    }

    /// The selected photo in the grid.
    #[must_use]
    pub const fn grid_selected(&self) -> Option<usize> {
        self.grid_selected
    }

    /// True once the screen has nothing left to fill in: the folder list is there and every
    /// tile on screen shows its picture or its reason (used by the walkthrough and the smoke
    /// run to know when to take the picture).
    #[must_use]
    pub fn is_settled(&self) -> bool {
        let Some(session) = &self.session else {
            return true;
        };
        match session.view() {
            View::Loading => false,
            View::Folder { .. } => {
                session
                    .photos()
                    .is_some_and(|p| p.generation() == self.grid_generation)
                    && !self.grid_pending
            }
            _ => true,
        }
    }

    /// Thumbnails on the GPU now, and their bytes.
    #[must_use]
    pub fn textures_held(&self) -> (usize, usize) {
        (self.textures.len(), self.textures.bytes())
    }

    /// Takes in the backend's news.
    fn pump(&mut self) {
        let (Some(link), Some(session)) = (&self.link, &mut self.session) else {
            return;
        };
        let before = session.tree().and_then(|t| t.selected()).map(str::to_owned);
        for event in link.drain() {
            link.send(session.on_event(event));
        }
        if session.tree().and_then(|t| t.selected()).map(str::to_owned) != before {
            self.scroll_tree = true;
            self.remember();
        }
    }

    /// Does what the user asked for.
    pub fn act(&mut self, ctx: &egui::Context, action: Action) {
        if !self.can(action) {
            return;
        }
        match action {
            Action::OpenFolder => self.choose_folder = true,
            Action::OpenSamples => {
                if let Some(dir) = self.samples_dir().map(Path::to_path_buf) {
                    self.open(ctx, &dir);
                }
            }
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Action::RevealInFinder => {
                if let Some(path) = self.session.as_ref().and_then(Session::selected_on_disk) {
                    system::show_in_finder(&path);
                }
            }
            Action::ShowShortcuts => self.show_shortcuts = !self.show_shortcuts,
            Action::CloseViewer => self.show_shortcuts = false,
            Action::TryAgain => self.try_again(ctx),
            Action::ExpandFolder
            | Action::CollapseFolder
            | Action::PreviousFolder
            | Action::NextFolder => {
                if let (Some(link), Some(session)) = (&self.link, &mut self.session) {
                    link.send(session.handle(action));
                    self.scroll_tree = true;
                    self.remember();
                }
            }
            other => self.grid_action(other),
        }
    }

    fn try_again(&mut self, ctx: &egui::Context) {
        let Some(session) = &self.session else { return };
        let reopen = matches!(
            session.error(),
            Some(
                ErrorKind::FolderMissing
                    | ErrorKind::FolderNotReadable
                    | ErrorKind::WorkspaceUnavailable
            )
        ) || session.tree().is_none();
        if reopen {
            let root = PathBuf::from(session.root());
            self.open(ctx, &root);
        } else if let Some(link) = &self.link {
            link.send([leoht_backend::Command::Rescan]);
        }
    }

    fn take_tree_input(&mut self, input: Vec<TreeInput>) {
        let (Some(link), Some(session)) = (&self.link, &mut self.session) else {
            return;
        };
        for item in input {
            match item {
                TreeInput::Select(path) => {
                    link.send(session.select(&path));
                    self.grid_focused = false;
                }
                TreeInput::Toggle(path) => link.send(session.toggle(&path)),
                TreeInput::Sort(sort) => {
                    link.send(session.set_sort(sort));
                    self.prefs.sort = sort;
                }
                TreeInput::Menu(path, Action::RevealInFinder) => {
                    link.send(session.select(&path));
                    if let Some(on_disk) = session.selected_on_disk() {
                        system::show_in_finder(&on_disk);
                    }
                }
                TreeInput::Menu(..) => {}
            }
        }
        self.remember();
    }

    /// Saves the preferences if they changed.
    fn remember(&mut self) {
        if let Some(session) = &self.session {
            self.prefs.selected_folder =
                session.tree().and_then(|t| t.selected()).map(str::to_owned);
        }
        let text = self.prefs.to_json();
        if self.saved.as_deref() == Some(text.as_str()) {
            return;
        }
        if let Some(file) = self.places.as_ref().and_then(Places::prefs_file) {
            let _ = system::save_in_background(file, text.clone());
        }
        self.saved = Some(text);
    }

    /// Draws one frame into `ui`, the root of the window.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if let Some(folder) = self.start_with.take() {
            self.open(&ctx, &folder);
        }
        self.pump();
        let mut actions = input::actions_this_frame(&ctx, self.focus());
        let used_keys = !actions.is_empty();
        let mut want_details = false;
        egui::Panel::top("menu").show(ui, |ui| {
            actions.extend(menu::bar(
                ui,
                |a| self.can(a),
                |menu, ui| want_details |= trial::menu_items(menu, ui),
            ));
        });
        let mut tree_input = Vec::new();
        if let Some(session) = &self.session {
            // A folder that cannot be read has no scan to report (UX-001).
            if !matches!(session.view(), View::Error(_)) {
                egui::Panel::bottom("status").show(ui, |ui| ui.label(status_line(session.scan())));
            }
            if let (Some(tree), true) = (session.tree(), self.prefs.sidebar_visible) {
                egui::Panel::left("folders")
                    .resizable(true)
                    .default_size(240.0)
                    .show(ui, |ui| {
                        let focused = !self.grid_focused;
                        tree_input =
                            tree_panel::draw(ui, tree, session.sort(), focused, self.scroll_tree);
                    });
            }
        }
        self.scroll_tree = false;
        let mut dismiss = false;
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(notice) = self.session.as_ref().and_then(Session::notice) {
                ui.horizontal(|ui| {
                    ui.label(notice.text());
                    dismiss = ui.button(Str::NoticeOkLabel.text()).clicked();
                });
                ui.separator();
            }
            let view = self.session.as_ref().map(Session::view);
            let pressed = match view {
                None => central::empty(ui, EmptyState::FIRST_SCREEN, |a| self.can(a)),
                Some(View::Folder { name, photos }) => {
                    self.draw_grid(ui, &name, photos);
                    None
                }
                Some(other) => central::view(ui, &other, |a| self.can(a)),
            };
            actions.extend(pressed);
        });
        if dismiss && let Some(session) = &mut self.session {
            session.dismiss_notice();
        }
        if self.show_shortcuts {
            shortcuts::window(&ctx, &mut self.show_shortcuts);
        }
        if want_details {
            self.start_details(&ctx);
        }
        self.trial_window(&ctx);
        self.take_tree_input(tree_input);
        for action in actions {
            self.act(&ctx, action);
        }
        if used_keys {
            input::drop_widget_focus(&ctx);
        }
        if std::mem::take(&mut self.choose_folder) {
            let start = self.session.as_ref().map(|s| PathBuf::from(s.root()));
            if let Some(folder) = system::choose_folder(start.as_deref()) {
                self.open(&ctx, &folder);
            }
        }
    }
}

/// The status bar text for a scan.
#[must_use]
pub fn status_line(scan: Scan) -> String {
    match scan {
        Scan::Running { found } => Str::ScanRunningStatus.with_count(found as u64),
        Scan::Done { photos, damaged: 0 } => Str::ScanDoneStatus.with_count(photos),
        Scan::Done { photos, .. } => format!(
            "{} {}",
            Str::ScanDoneStatus.with_count(photos),
            Str::ScanDamagedStatus.text()
        ),
    }
}

impl eframe::App for LeohtApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}
