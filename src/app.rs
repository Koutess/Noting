use eframe::egui;
use std::path::{Path, PathBuf};

use crate::config::{self, Config, Session, SessionTab};
use crate::fonts;
use crate::tab::Tab;
use crate::theme;

#[derive(PartialEq, Clone, Copy)]
enum Cmd {
    None,
    NewTab,
    Open,
    Save,
    SaveAs,
    Find,
    Settings,
    ToggleWrap,
    ToggleLines,
    ToggleTypewriter,
    ToggleWhitespace,
    ToggleAutoIndent,
    CloseTab,
    CloseAll,
    SaveAll,
    CaseUpper,
    CaseLower,
    CaseTitle,
    CaseSentence,
    SortAsc,
    SortDesc,
    Dedupe,
    TrimTrailing,
    InsertDate,
    ToggleBookmark,
    NextBookmark,
}

pub struct NotingApp {
    config: Config,
    tabs: Vec<Tab>,
    active: usize,
    next_id: usize,

    show_find: bool,
    find_query: String,
    replace_with: String,
    case_sensitive: bool,
    replace_mode: bool,
    find_current: usize,

    show_settings: bool,
    pending_close: Option<usize>,

    last_focus: bool,
    last_cursor: Option<egui::text::CursorRange>,
    status: Option<(String, f64)>,
}

impl NotingApp {
    pub fn new(cc: &eframe::CreationContext<'_>, startup: Vec<PathBuf>) -> Self {
        let config = config::load_config();
        fonts::setup(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, &config.theme);

        let mut app = Self {
            config,
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            show_find: false,
            find_query: String::new(),
            replace_with: String::new(),
            case_sensitive: false,
            replace_mode: false,
            find_current: 0,
            show_settings: false,
            pending_close: None,
            last_focus: true,
            last_cursor: None,
            status: None,
        };

        if startup.is_empty() {
            if let Some(session) = config::load_session() {
                app.restore_session(session);
            }
        } else {
            for path in startup {
                app.open_path(path);
            }
        }

        if app.tabs.is_empty() {
            app.new_tab();
        }

        app
    }

    fn restore_session(&mut self, session: Session) {
        for st in session.tabs {
            let mut tab = Tab::new(self.next_id);
            self.next_id += 1;
            tab.path = st.path;
            tab.content = st.content;
            tab.title = st.title;
            tab.dirty = st.dirty;
            tab.bookmarks = st.bookmarks;
            self.tabs.push(tab);
        }
        self.active = session.active.min(self.tabs.len().saturating_sub(1));
    }

    fn build_session(&self) -> Session {
        Session {
            tabs: self
                .tabs
                .iter()
                .map(|t| SessionTab {
                    path: t.path.clone(),
                    content: t.content.clone(),
                    title: t.title.clone(),
                    dirty: t.dirty,
                    bookmarks: t.bookmarks.clone(),
                })
                .collect(),
            active: self.active,
        }
    }

    fn new_tab(&mut self) {
        self.tabs.push(Tab::new(self.next_id));
        self.next_id += 1;
        self.active = self.tabs.len() - 1;
        self.last_cursor = None;
    }

    fn is_welcome(&self) -> bool {
        self.tabs.len() == 1
            && self.tabs[0].content.is_empty()
            && self.tabs[0].path.is_none()
            && !self.tabs[0].dirty
    }

    fn open_path(&mut self, path: PathBuf) {
        if let Some((i, _)) = self
            .tabs
            .iter()
            .enumerate()
            .find(|(_, t)| t.path.as_ref() == Some(&path))
        {
            self.active = i;
            return;
        }
        let content = read_text(&path).unwrap_or_default();
        let title = file_title(&path);
        let tab = Tab {
            id: self.next_id,
            title,
            content,
            path: Some(path.clone()),
            dirty: false,
            bookmarks: Vec::new(),
        };
        self.next_id += 1;
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
        self.last_cursor = None;
        config::add_recent(&mut self.config, &path);
    }

    fn open_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Text", &["txt", "md", "log", "json"])
            .pick_file()
        else {
            return;
        };
        self.open_path(path);
    }

    fn save(&mut self, save_as: bool) {
        let idx = self.active;
        let current = &self.tabs[idx];
        let path = if save_as || current.path.is_none() {
            rfd::FileDialog::new()
                .add_filter("Text", &["txt"])
                .set_file_name(format!("{}.txt", current.title))
                .save_file()
        } else {
            current.path.clone()
        };
        let Some(path) = path else { return };
        if std::fs::write(&path, &self.tabs[idx].content).is_err() {
            self.set_status("Could not save file");
            return;
        }
        let tab = &mut self.tabs[idx];
        tab.path = Some(path.clone());
        tab.title = file_title(&path);
        tab.dirty = false;
        config::add_recent(&mut self.config, &path);
        self.set_status("Saved");
    }

    fn save_all(&mut self) {
        for i in 0..self.tabs.len() {
            if self.tabs[i].dirty {
                if let Some(path) = self.tabs[i].path.clone() {
                    if std::fs::write(&path, &self.tabs[i].content).is_ok() {
                        self.tabs[i].dirty = false;
                    }
                }
            }
        }
        self.set_status("Saved all");
    }

    fn request_close(&mut self, idx: usize) {
        if self.tabs[idx].dirty {
            self.pending_close = Some(idx);
        } else {
            self.finish_close(idx);
        }
    }

    fn finish_close(&mut self, idx: usize) {
        self.tabs.remove(idx);
        self.pending_close = None;
        if self.tabs.is_empty() {
            self.new_tab();
        } else if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        } else if self.active > idx {
            self.active -= 1;
        }
        self.last_cursor = None;
    }

    fn close_all(&mut self) {
        if let Some(i) = self.tabs.iter().position(|t| t.dirty) {
            self.pending_close = Some(i);
            return;
        }
        self.tabs.clear();
        self.new_tab();
        self.last_cursor = None;
    }

    fn autosave(&mut self) {
        for tab in &mut self.tabs {
            if tab.dirty {
                if let Some(path) = &tab.path {
                    if std::fs::write(path, &tab.content).is_ok() {
                        tab.dirty = false;
                    }
                }
            }
        }
    }

    fn set_status(&mut self, msg: &str) {
        self.status = Some((msg.to_string(), unix_now() + 3.0));
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.pending_close.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.pending_close = None;
            }
            return;
        }

        let (new_tab, open, save, save_as, close, find, zoom_in, zoom_out, reset,
             next_tab, prev_tab, bookmark, next_bm, insert_date) =
            ctx.input(|i| {
                let cmd = i.modifiers.command;
                let ctrl = i.modifiers.ctrl;
                (
                    cmd && i.key_pressed(egui::Key::N),
                    cmd && i.key_pressed(egui::Key::O),
                    cmd && i.key_pressed(egui::Key::S) && !i.modifiers.shift,
                    cmd && i.modifiers.shift && i.key_pressed(egui::Key::S),
                    cmd && i.key_pressed(egui::Key::W),
                    cmd && i.key_pressed(egui::Key::F),
                    cmd && i.key_pressed(egui::Key::Equals),
                    cmd && i.key_pressed(egui::Key::Minus),
                    cmd && i.key_pressed(egui::Key::Num0),
                    ctrl && i.key_pressed(egui::Key::Tab) && !i.modifiers.shift,
                    ctrl && i.modifiers.shift && i.key_pressed(egui::Key::Tab),
                    cmd && !i.modifiers.shift && i.key_pressed(egui::Key::B),
                    cmd && i.modifiers.shift && i.key_pressed(egui::Key::B),
                    cmd && i.key_pressed(egui::Key::D),
                )
            });

        if new_tab { self.new_tab(); }
        if open { self.open_dialog(); }
        if save { self.save(false); }
        if save_as { self.save(true); }
        if close && !self.tabs.is_empty() { self.request_close(self.active); }
        if find { self.show_find = true; }
        if zoom_in { self.config.font_size = (self.config.font_size + 1.0).min(32.0); }
        if zoom_out { self.config.font_size = (self.config.font_size - 1.0).max(9.0); }
        if reset { self.config.font_size = 14.5; }
        if next_tab && self.tabs.len() > 1 {
            self.active = (self.active + 1) % self.tabs.len();
            self.last_cursor = None;
        }
        if prev_tab && self.tabs.len() > 1 {
            self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
            self.last_cursor = None;
        }
        if bookmark { self.toggle_bookmark(); }
        if next_bm { self.next_bookmark(); }
        if insert_date { self.insert_text(&format_now()); }
    }

    fn toggle_bookmark(&mut self) {
        let Some(cursor) = self.last_cursor else { return };
        // fixed: .primary.index → .primary.ccursor.index
        let line = self.line_of_char(self.active, cursor.primary.ccursor.index);
        let tab = &mut self.tabs[self.active];
        if let Some(pos) = tab.bookmarks.iter().position(|&b| b == line) {
            tab.bookmarks.remove(pos);
        } else {
            tab.bookmarks.push(line);
            tab.bookmarks.sort_unstable();
        }
    }

    fn next_bookmark(&mut self) {
        let Some(cursor) = self.last_cursor else { return };
        // fixed
        let current = self.line_of_char(self.active, cursor.primary.ccursor.index);
        let bookmarks = &self.tabs[self.active].bookmarks;
        let next = bookmarks
            .iter()
            .find(|&&b| b > current)
            .or_else(|| bookmarks.first())
            .copied();
        if let Some(line) = next {
            self.set_status(&format!("Bookmark line {}", line + 1));
        }
    }

    fn line_of_char(&self, tab_idx: usize, char_idx: usize) -> usize {
        self.tabs[tab_idx]
            .content
            .chars()
            .take(char_idx)
            .filter(|c| *c == '\n')
            .count()
    }

    fn insert_text(&mut self, text: &str) {
        if self.tabs.is_empty() {
            return;
        }
        let tab = &mut self.tabs[self.active];
        // fixed
        let pos = self
            .last_cursor
            .map(|c| c.primary.ccursor.index)
            .unwrap_or(tab.content.chars().count());
        let mut new_content: String = tab.content.chars().take(pos).collect();
        new_content.push_str(text);
        new_content.extend(tab.content.chars().skip(pos));
        tab.content = new_content;
        tab.dirty = true;
        tab.refresh_title();
    }

    fn handle_cmd(&mut self, cmd: Cmd, ctx: &egui::Context) {
        match cmd {
            Cmd::None => {}
            Cmd::NewTab => self.new_tab(),
            Cmd::Open => self.open_dialog(),
            Cmd::Save => self.save(false),
            Cmd::SaveAs => self.save(true),
            Cmd::Find => self.show_find = true,
            Cmd::Settings => self.show_settings = !self.show_settings,
            Cmd::ToggleWrap => self.config.word_wrap = !self.config.word_wrap,
            Cmd::ToggleLines => {
                self.config.show_line_numbers = !self.config.show_line_numbers
            }
            Cmd::ToggleTypewriter => {
                self.config.typewriter_mode = !self.config.typewriter_mode
            }
            Cmd::ToggleWhitespace => {
                self.config.show_whitespace = !self.config.show_whitespace
            }
            Cmd::ToggleAutoIndent => self.config.auto_indent = !self.config.auto_indent,
            Cmd::CloseTab => {
                if !self.tabs.is_empty() {
                    self.request_close(self.active);
                }
            }
            Cmd::CloseAll => self.close_all(),
            Cmd::SaveAll => self.save_all(),
            Cmd::CaseUpper => self.transform_selection(|s| s.to_uppercase()),
            Cmd::CaseLower => self.transform_selection(|s| s.to_lowercase()),
            Cmd::CaseTitle => self.transform_selection(title_case),
            Cmd::CaseSentence => self.transform_selection(sentence_case),
            Cmd::SortAsc => self.transform_lines(|lines| lines.sort_unstable()),
            Cmd::SortDesc => self.transform_lines(|lines| {
                lines.sort_unstable();
                lines.reverse();
            }),
            Cmd::Dedupe => self.transform_lines(|lines| {
                let mut seen = std::collections::HashSet::new();
                lines.retain(|l| seen.insert(l.clone()));
            }),
            Cmd::TrimTrailing => self.transform_lines(|lines| {
                for l in lines.iter_mut() {
                    while l.ends_with(' ') || l.ends_with('\t') {
                        l.pop();
                    }
                }
            }),
            Cmd::InsertDate => self.insert_text(&format_now()),
            Cmd::ToggleBookmark => self.toggle_bookmark(),
            Cmd::NextBookmark => self.next_bookmark(),
        }
        let _ = ctx;
    }

    fn selection_range(&self) -> Option<(usize, usize)> {
        let c = self.last_cursor?;
        // fixed: both .index → .ccursor.index
        let a = c
            .primary
            .ccursor
            .index
            .min(c.secondary.ccursor.index);
        let b = c
            .primary
            .ccursor
            .index
            .max(c.secondary.ccursor.index);
        if a == b { None } else { Some((a, b)) }
    }

    fn transform_selection(&mut self, f: impl Fn(&str) -> String) {
        let Some((a, b)) = self.selection_range() else { return };
        let tab = &mut self.tabs[self.active];
        let chars: Vec<char> = tab.content.chars().collect();
        let before: String = chars[..a].iter().collect();
        let selected: String = chars[a..b].iter().collect();
        let after: String = chars[b..].iter().collect();
        tab.content = format!("{}{}{}", before, f(&selected), after);
        tab.dirty = true;
    }

    fn transform_lines(&mut self, f: impl FnOnce(&mut Vec<String>)) {
        let (a, b) = match self.selection_range() {
            Some(r) => r,
            None => (0, self.tabs[self.active].content.chars().count()),
        };
        let tab = &mut self.tabs[self.active];
        let chars: Vec<char> = tab.content.chars().collect();
        let before: String = chars[..a].iter().collect();
        let mut region: Vec<String> = chars[a..b]
            .iter()
            .collect::<String>()
            .lines()
            .map(String::from)
            .collect();
        let after: String = chars[b..].iter().collect();
        f(&mut region);
        tab.content = format!("{}{}{}", before, region.join("\n"), after);
        tab.dirty = true;
    }

    // ── UI ─────────────────────────────────────────────────────────────

    fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        let mut cmd = Cmd::None;
        let mut switch_to: Option<usize> = None;
        let mut close_idx: Option<usize> = None;
        let accent = theme::accent_color(&self.config.theme);

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;

            ui.menu_button("File", |ui| {
                if ui.button("New tab    Ctrl+N").clicked() {
                    cmd = Cmd::NewTab;
                    ui.close_menu();
                }
                if ui.button("Open…      Ctrl+O").clicked() {
                    cmd = Cmd::Open;
                    ui.close_menu();
                }
                if ui.button("Save       Ctrl+S").clicked() {
                    cmd = Cmd::Save;
                    ui.close_menu();
                }
                if ui.button("Save as…   Ctrl+Shift+S").clicked() {
                    cmd = Cmd::SaveAs;
                    ui.close_menu();
                }
                if ui.button("Save all").clicked() {
                    cmd = Cmd::SaveAll;
                    ui.close_menu();
                }
                ui.separator();
                if !self.config.recent.is_empty() {
                    ui.menu_button("Recent", |ui| {
                        for p in self.config.recent.clone() {
                            if ui.button(p.display().to_string()).clicked() {
                                ui.close_menu();
                                self.open_path(p);
                            }
                        }
                    });
                }
                ui.separator();
                if ui.button("Close tab  Ctrl+W").clicked() {
                    cmd = Cmd::CloseTab;
                    ui.close_menu();
                }
                if ui.button("Close all").clicked() {
                    cmd = Cmd::CloseAll;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    ui.close_menu();
                }
            });

            ui.menu_button("Edit", |ui| {
                if ui.button("Find & replace  Ctrl+F").clicked() {
                    cmd = Cmd::Find;
                    ui.close_menu();
                }
                ui.separator();
                ui.menu_button("Case", |ui| {
                    if ui.button("UPPERCASE").clicked() { cmd = Cmd::CaseUpper; ui.close_menu(); }
                    if ui.button("lowercase").clicked() { cmd = Cmd::CaseLower; ui.close_menu(); }
                    if ui.button("Title Case").clicked() { cmd = Cmd::CaseTitle; ui.close_menu(); }
                    if ui.button("Sentence case").clicked() { cmd = Cmd::CaseSentence; ui.close_menu(); }
                });
                ui.menu_button("Lines", |ui| {
                    if ui.button("Sort A → Z").clicked() { cmd = Cmd::SortAsc; ui.close_menu(); }
                    if ui.button("Sort Z → A").clicked() { cmd = Cmd::SortDesc; ui.close_menu(); }
                    if ui.button("Remove duplicates").clicked() { cmd = Cmd::Dedupe; ui.close_menu(); }
                    if ui.button("Trim trailing whitespace").clicked() { cmd = Cmd::TrimTrailing; ui.close_menu(); }
                });
                ui.separator();
                if ui.button("Insert date  Ctrl+D").clicked() {
                    cmd = Cmd::InsertDate;
                    ui.close_menu();
                }
            });

            ui.menu_button("View", |ui| {
                let mut wrap = self.config.word_wrap;
                if ui.checkbox(&mut wrap, "Word wrap").clicked() { cmd = Cmd::ToggleWrap; ui.close_menu(); }
                let mut lines = self.config.show_line_numbers;
                if ui.checkbox(&mut lines, "Line numbers").clicked() { cmd = Cmd::ToggleLines; ui.close_menu(); }
                let mut tw = self.config.typewriter_mode;
                if ui.checkbox(&mut tw, "Typewriter mode").clicked() { cmd = Cmd::ToggleTypewriter; ui.close_menu(); }
                let mut ws = self.config.show_whitespace;
                if ui.checkbox(&mut ws, "Show whitespace").clicked() { cmd = Cmd::ToggleWhitespace; ui.close_menu(); }
                let mut ai = self.config.auto_indent;
                if ui.checkbox(&mut ai, "Auto-indent").clicked() { cmd = Cmd::ToggleAutoIndent; ui.close_menu(); }
                ui.separator();
                if ui.button("Settings").clicked() { cmd = Cmd::Settings; ui.close_menu(); }
            });

            ui.separator();

            for (i, tab) in self.tabs.iter().enumerate() {
                let is_active = i == self.active;
                let label = if tab.dirty {
                    format!("• {}", tab.title)
                } else {
                    tab.title.clone()
                };
                let text = egui::RichText::new(label)
                    .color(if is_active { accent } else { ui.visuals().text_color() });
                let resp = ui.selectable_label(is_active, text);
                if resp.clicked() {
                    switch_to = Some(i);
                }
                if resp.middle_clicked() {
                    close_idx = Some(i);
                }
                resp.context_menu(|ui| {
                    if ui.button("Close").clicked() { close_idx = Some(i); ui.close_menu(); }
                    if ui.button("Save").clicked() { self.active = i; cmd = Cmd::Save; ui.close_menu(); }
                });
            }

            if ui.button("+").clicked() {
                cmd = Cmd::NewTab;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("⚙").on_hover_text("Settings").clicked() {
                    cmd = Cmd::Settings;
                }
            });
        });
        ui.add_space(2.0);

        if let Some(i) = switch_to {
            if self.active != i {
                self.active = i;
                self.last_cursor = None;
            }
        }
        if let Some(i) = close_idx {
            self.request_close(i);
        }
        self.handle_cmd(cmd, ui.ctx());
    }

    fn draw_find_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Find");
            ui.add(egui::TextEdit::singleline(&mut self.find_query).hint_text("search").desired_width(160.0));
            if self.replace_mode {
                ui.label("Replace");
                ui.add(egui::TextEdit::singleline(&mut self.replace_with).hint_text("replacement").desired_width(160.0));
            }
            ui.checkbox(&mut self.case_sensitive, "Aa");
            let matches = self.current_matches();
            ui.label(egui::RichText::new(format!("{}", matches.len())).weak());
            if ui.button("Next").clicked() && !matches.is_empty() {
                self.find_current = (self.find_current + 1) % matches.len();
            }
            if ui.button("Prev").clicked() && !matches.is_empty() {
                self.find_current = (self.find_current + matches.len() - 1) % matches.len();
            }
            if self.replace_mode {
                if ui.button("Replace").clicked() && !matches.is_empty() {
                    let idx = self.find_current.min(matches.len() - 1);
                    let (s, e) = matches[idx];
                    let r = self.replace_with.clone();
                    let tab = &mut self.tabs[self.active];
                    tab.content.replace_range(s..e, &r);
                    tab.dirty = true;
                }
                if ui.button("Replace all").clicked() {
                    let q = self.find_query.clone();
                    let r = self.replace_with.clone();
                    let cs = self.case_sensitive;
                    let tab = &mut self.tabs[self.active];
                    let found = find_matches(&tab.content, &q, cs);
                    for (s, e) in found.into_iter().rev() {
                        tab.content.replace_range(s..e, &r);
                    }
                    tab.dirty = true;
                    self.set_status("Replaced all");
                }
            }
            if ui.button(if self.replace_mode { "▲" } else { "▼" }).clicked() {
                self.replace_mode = !self.replace_mode;
            }
            if ui.button("✕").clicked() {
                self.show_find = false;
            }
        });
    }

    fn current_matches(&self) -> Vec<(usize, usize)> {
        match self.tabs.get(self.active) {
            Some(t) => find_matches(&t.content, &self.find_query, self.case_sensitive),
            None => Vec::new(),
        }
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Settings").size(16.0).strong());
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);

        ui.label(egui::RichText::new("THEME").size(11.0).weak().strong());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let mut dark = self.config.theme.is_dark;
            ui.selectable_value(&mut dark, true, "Dark");
            ui.selectable_value(&mut dark, false, "Light");
            if dark != self.config.theme.is_dark {
                self.config.theme.is_dark = dark;
                theme::apply(ui.ctx(), &self.config.theme);
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (name, dark, accent) in theme::PRESETS {
                if ui.button(*name).clicked() {
                    self.config.theme.is_dark = *dark;
                    self.config.theme.accent = *accent;
                    theme::apply(ui.ctx(), &self.config.theme);
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Accent");
            let mut c = egui::Color32::from_rgb(
                self.config.theme.accent[0],
                self.config.theme.accent[1],
                self.config.theme.accent[2],
            );
            if ui.color_edit_button_srgba(&mut c).changed() {
                self.config.theme.accent = [c.r(), c.g(), c.b()];
                theme::apply(ui.ctx(), &self.config.theme);
            }
        });

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(egui::RichText::new("EDITOR").size(11.0).weak().strong());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("Font size");
            ui.add(egui::Slider::new(&mut self.config.font_size, 10.0..=28.0));
        });
        ui.checkbox(&mut self.config.word_wrap, "Word wrap");
        ui.checkbox(&mut self.config.show_line_numbers, "Line numbers");
        ui.checkbox(&mut self.config.auto_indent, "Auto-indent");
        ui.checkbox(&mut self.config.typewriter_mode, "Typewriter mode");
        ui.checkbox(&mut self.config.show_whitespace, "Show whitespace");

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).weak().small());
        ui.label(egui::RichText::new(config::data_dir().display().to_string()).weak().small());
    }

    fn draw_welcome(&mut self, ui: &mut egui::Ui) {
        let accent = theme::accent_color(&self.config.theme);
        let mut cmd = Cmd::None;
        let mut open_recent: Option<PathBuf> = None;

        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.16).max(24.0));

            let (rect, _) = ui.allocate_exact_size(egui::vec2(76.0, 76.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 18.0, accent);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "N",
                egui::FontId::proportional(46.0),
                egui::Color32::WHITE,
            );

            ui.add_space(18.0);
            ui.label(egui::RichText::new("Noting").size(30.0).strong());
            ui.add_space(2.0);
            ui.label(egui::RichText::new("A tiny offline notepad").size(13.5).weak());

            ui.add_space(22.0);

            ui.horizontal(|ui| {
                let total_w = 330.0;
                ui.add_space((ui.available_width() - total_w) * 0.5);
                let new_btn = egui::Button::new(egui::RichText::new("New file").size(13.5))
                    .fill(accent)
                    .min_size(egui::vec2(155.0, 34.0));
                if ui.add(new_btn).clicked() {
                    cmd = Cmd::NewTab;
                }
                let open_btn = egui::Button::new(egui::RichText::new("Open file…").size(13.5))
                    .min_size(egui::vec2(155.0, 34.0));
                if ui.add(open_btn).clicked() {
                    cmd = Cmd::Open;
                }
            });

            if !self.config.recent.is_empty() {
                ui.add_space(36.0);
                ui.label(egui::RichText::new("RECENT").size(11.0).weak().strong());
                ui.add_space(8.0);

                let recents: Vec<PathBuf> = self.config.recent.iter().take(5).cloned().collect();
                for path in recents {
                    let name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Unknown")
                        .to_string();
                    let parent = path
                        .parent()
                        .and_then(|p| p.to_str())
                        .unwrap_or("")
                        .to_string();
                    let size_text = path
                        .metadata()
                        .map(|m| format_size(m.len()))
                        .unwrap_or_default();

                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(360.0, 40.0),
                        egui::Sense::click(),
                    );

                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, 8.0, ui.visuals().widgets.hovered.weak_bg_fill);
                    }

                    let text_color = ui.visuals().text_color();
                    let weak = ui.visuals().weak_text_color();
                    let font = egui::FontId::proportional(13.5);
                    // fixed: clone this so it can be reused below
                    let small = egui::FontId::proportional(11.0);

                    ui.painter().text(
                        egui::pos2(rect.left() + 14.0, rect.center().y - 2.0),
                        egui::Align2::LEFT_BOTTOM,
                        &name,
                        font,
                        text_color,
                    );
                    ui.painter().text(
                        egui::pos2(rect.left() + 14.0, rect.center().y + 4.0),
                        egui::Align2::LEFT_TOP,
                        &parent,
                        small.clone(),
                        weak,
                    );
                    if !size_text.is_empty() {
                        ui.painter().text(
                            egui::pos2(rect.right() - 14.0, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            &size_text,
                            small,
                            weak,
                        );
                    }

                    if resp.clicked() {
                        open_recent = Some(path.clone());
                    }
                }
            }

            ui.add_space((ui.available_height() * 0.1).max(16.0));
        });

        if let Some(p) = open_recent {
            self.open_path(p);
        }
        self.handle_cmd(cmd, ui.ctx());
    }

    fn draw_status(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            if let Some(tab) = self.tabs.get(self.active) {
                let lines = tab.content.lines().count();
                let words = tab.content.split_whitespace().count();
                let chars = tab.content.chars().count();
                ui.label(egui::RichText::new(format!("{lines} lines")).weak().small());
                ui.label(egui::RichText::new("·").weak().small());
                ui.label(egui::RichText::new(format!("{words} words")).weak().small());
                ui.label(egui::RichText::new("·").weak().small());
                ui.label(egui::RichText::new(format!("{chars} chars")).weak().small());

                if let Some(cursor) = self.last_cursor {
                    // fixed
                    let line = self.line_of_char(self.active, cursor.primary.ccursor.index) + 1;
                    let mut col = 0;
                    for (i, c) in tab.content.chars().enumerate() {
                        if i == cursor.primary.ccursor.index { break; }
                        if c == '\n' { col = 0; } else { col += 1; }
                    }
                    ui.label(egui::RichText::new("·").weak().small());
                    ui.label(egui::RichText::new(format!("Ln {}, Col {}", line, col + 1)).weak().small());
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let now = unix_now();
                if let Some((msg, until)) = &self.status {
                    if *until > now {
                        ui.label(egui::RichText::new(msg).small().color(theme::accent_color(&self.config.theme)));
                    } else {
                        self.status = None;
                    }
                } else if let Some(tab) = self.tabs.get(self.active) {
                    let text = match &tab.path {
                        Some(p) => p.display().to_string(),
                        None => "not saved".to_string(),
                    };
                    ui.label(egui::RichText::new(text).weak().small());
                }
            });
        });
    }

    fn draw_editor(&mut self, ui: &mut egui::Ui, tab_idx: usize) {
        let wrap = self.config.word_wrap;
        let font = egui::FontId::monospace(self.config.font_size);
        let line_h = ui.fonts(|f| f.row_height(&font));
        let line_count = self.tabs[tab_idx].content.lines().count().max(1);
        let display_rows = line_count.max(20);
        let show_gutter = self.config.show_line_numbers && wrap;
        let editor_id = egui::Id::new(("editor_body", tab_idx));

        egui::ScrollArea::vertical()
            .id_salt(("editor_v", tab_idx))
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    if show_gutter {
                        self.draw_gutter(ui, tab_idx, &font, line_h, line_count);
                    }

                    let tab = &mut self.tabs[tab_idx];
                    let content_before = tab.content.clone();

                    // fixed: wrap_mode() removed — desired_width alone controls wrap
                    let editor = egui::TextEdit::multiline(&mut tab.content)
                        .id(editor_id)
                        .font(font.clone())
                        .desired_rows(display_rows)
                        .desired_width(if wrap { ui.available_width() } else { f32::INFINITY });

                    let output = editor.show(ui);
                    let resp = output.response.clone();
                    let cursor_range = output.cursor_range;

                    if let Some(cursor) = cursor_range {
                        self.post_edit_fixups(ui, editor_id, tab_idx, &content_before, cursor);
                        self.paint_decorations(ui, &output, cursor, line_h);
                        self.maybe_typewriter_scroll(ui, &output, cursor);
                        self.last_cursor = Some(cursor);
                    } else {
                        self.last_cursor = None;
                    }

                    if resp.changed() {
                        self.tabs[tab_idx].dirty = true;
                        self.tabs[tab_idx].refresh_title();
                    }
                });
            });
    }

    fn post_edit_fixups(
        &mut self,
        ui: &mut egui::Ui,
        editor_id: egui::Id,
        tab_idx: usize,
        content_before: &str,
        cursor: egui::text::CursorRange,
    ) {
        let tab = &mut self.tabs[tab_idx];
        let after = tab.content.chars().count();
        let before = content_before.chars().count();
        if after != before + 1 { return; }
        // fixed
        let pos = cursor.primary.ccursor.index;
        if pos == 0 || pos > after { return; }

        let inserted = tab.content.chars().nth(pos - 1);
        let mut new_content: Option<String> = None;
        let mut delta: isize = 0;

        match inserted {
            Some('\n') if self.config.auto_indent => {
                let chars: Vec<char> = tab.content.chars().collect();
                let mut line_start = 0;
                for i in (0..pos - 1).rev() {
                    if chars[i] == '\n' { line_start = i + 1; break; }
                }
                let indent: String = chars[line_start..pos - 1]
                    .iter()
                    .take_while(|c| c.is_whitespace())
                    .collect();
                if !indent.is_empty() {
                    let mut s: String = chars[..pos].iter().collect();
                    s.push_str(&indent);
                    s.extend(chars[pos..].iter());
                    new_content = Some(s);
                    delta = indent.len() as isize;
                }
            }
            Some(ch @ ('(' | '[' | '{' | '"' | '\'')) => {
                let close = match ch {
                    '(' => ')', '[' => ']', '{' => '}',
                    '"' => '"', '\'' => '\'', _ => unreachable!(),
                };
                let chars: Vec<char> = tab.content.chars().collect();
                let next = chars.get(pos).copied();
                if next != Some(close) {
                    let mut s: String = chars[..pos].iter().collect();
                    s.push(close);
                    s.extend(chars[pos..].iter());
                    new_content = Some(s);
                    delta = 0;
                }
            }
            _ => {}
        }

        if let Some(s) = new_content {
            tab.content = s;
            tab.dirty = true;
            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), editor_id) {
                let new_pos = (pos as isize + delta) as usize;
                state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                    egui::text::CCursor::new(new_pos),
                )));
                state.store(ui.ctx(), editor_id);
            }
        }
    }

    fn paint_decorations(
        &self,
        ui: &mut egui::Ui,
        output: &egui::text_edit::TextEditOutput,
        cursor: egui::text::CursorRange,
        line_h: f32,
    ) {
        // fixed: pos_from_cursor takes &Cursor (not CCursor)
        let cursor_rect = output.galley.pos_from_cursor(&cursor.primary);
        let screen_top = output.galley_pos.y + cursor_rect.top();
        let row_h = cursor_rect.height().max(line_h);

        let hl = if self.config.theme.is_dark {
            egui::Color32::from_rgba_premultiplied(255, 255, 255, 10)
        } else {
            egui::Color32::from_rgba_premultiplied(0, 0, 0, 8)
        };
        let hl_rect = egui::Rect::from_min_size(
            egui::pos2(ui.min_rect().left(), screen_top),
            egui::vec2(ui.min_rect().width(), row_h),
        );
        ui.painter().rect_filled(hl_rect, 2.0, hl);

        if self.config.show_whitespace {
            let dot_color = ui.visuals().weak_text_color().gamma_multiply(0.7);
            // fixed: Row is accessed directly (row.rect, row.glyphs) — not row.row.*
            for row in &output.galley.rows {
                let row_rect = row.rect;
                let mut last_non_space = 0usize;
                for (i, g) in row.glyphs.iter().enumerate() {
                    if g.chr != ' ' && g.chr != '\t' { last_non_space = i + 1; }
                }
                for g in row.glyphs.iter().skip(last_non_space) {
                    if g.chr == ' ' {
                        let x = output.galley_pos.x + row_rect.left() + g.pos.x + g.advance_width * 0.5;
                        let y = output.galley_pos.y + row_rect.top() + row_rect.height() * 0.5;
                        ui.painter().circle_filled(egui::pos2(x, y), 0.9, dot_color);
                    }
                }
            }
        }
    }

    fn maybe_typewriter_scroll(
        &self,
        ui: &mut egui::Ui,
        output: &egui::text_edit::TextEditOutput,
        cursor: egui::text::CursorRange,
    ) {
        if !self.config.typewriter_mode { return; }
        let typed = ui.input(|i| {
            i.events.iter().any(|e| matches!(e, egui::Event::Text(_))
                || matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        if !typed { return; }
        // fixed
        let pos = output.galley.pos_from_cursor(&cursor.primary);
        let screen_rect = egui::Rect::from_min_size(
            output.galley_pos + pos.min.to_vec2(),
            pos.size(),
        );
        ui.scroll_to_rect(screen_rect, Some(egui::Align::Center));
    }

    fn draw_gutter(
        &self,
        ui: &mut egui::Ui,
        tab_idx: usize,
        font: &egui::FontId,
        line_h: f32,
        line_count: usize,
    ) {
        let width = line_h * 2.6 + 8.0;
        let total_h = line_h * line_count as f32 + 8.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, total_h), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let text_color = ui.visuals().weak_text_color();
        let bookmark_color = ui.visuals().hyperlink_color;
        let bookmarks = &self.tabs[tab_idx].bookmarks;

        for i in 0..line_count {
            let y = rect.top() + 4.0 + i as f32 * line_h;
            if bookmarks.contains(&i) {
                painter.circle_filled(
                    egui::pos2(rect.left() + 7.0, y + line_h * 0.5),
                    2.2,
                    bookmark_color,
                );
            }
            painter.text(
                egui::pos2(rect.right() - 6.0, y),
                egui::Align2::RIGHT_TOP,
                format!("{}", i + 1),
                font.clone(),
                text_color,
            );
        }
    }

    fn draw_close_modal(&mut self, ctx: &egui::Context) {
        let Some(idx) = self.pending_close else { return };
        if idx >= self.tabs.len() {
            self.pending_close = None;
            return;
        }
        let title = self.tabs[idx].title.clone();
        let mut save_clicked = false;
        let mut discard = false;
        let mut cancel = false;

        egui::Window::new("Unsaved changes")
            .id(egui::Id::new("close_confirm"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!("Save changes to \"{}\"?", title));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() { save_clicked = true; }
                    if ui.button("Discard").clicked() { discard = true; }
                    if ui.button("Cancel").clicked() { cancel = true; }
                });
            });

        if save_clicked {
            self.active = idx;
            self.save(false);
            if !self.tabs[idx].dirty { self.finish_close(idx); }
        } else if discard {
            self.finish_close(idx);
        } else if cancel {
            self.pending_close = None;
        }
    }
}

impl eframe::App for NotingApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if self.last_focus && !focused {
            self.autosave();
        }
        self.last_focus = focused;

        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            if let Some(path) = f.path {
                self.open_path(path);
            }
        }

        self.handle_shortcuts(ctx);

        egui::TopBottomPanel::top("top").show(ctx, |ui| self.draw_top_bar(ui));

        if self.show_find {
            egui::TopBottomPanel::top("find").show(ctx, |ui| self.draw_find_bar(ui));
        }

        egui::SidePanel::right("settings")
            .resizable(true)
            .default_width(270.0)
            .show_animated(ctx, self.show_settings, |ui| self.draw_settings(ui));

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| self.draw_status(ui));

        egui::CentralPanel::default().show(ctx, |ui| {
            if self.is_welcome() {
                self.draw_welcome(ui);
            } else if let Some(_tab) = self.tabs.get(self.active) {
                let idx = self.active;
                self.draw_editor(ui, idx);
            }
        });

        self.draw_close_modal(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        config::save_config(&self.config);
        config::save_session(&self.build_session());
    }
}

// ── Helpers ───────────────────────────────────────────────────────────

fn find_matches(content: &str, query: &str, case_sensitive: bool) -> Vec<(usize, usize)> {
    if query.is_empty() { return Vec::new(); }
    let mut out = Vec::new();
    if case_sensitive {
        let mut start = 0;
        while let Some(pos) = content[start..].find(query) {
            let s = start + pos;
            out.push((s, s + query.len()));
            start = s + query.len().max(1);
        }
    } else {
        let hay = content.to_lowercase();
        let needle = query.to_lowercase();
        let mut start = 0;
        while let Some(pos) = hay[start..].find(&needle) {
            let s = start + pos;
            out.push((s, s + needle.len()));
            start = s + needle.len().max(1);
        }
    }
    out
}

fn title_case(s: &str) -> String {
    s.split_inclusive(|c: char| c.is_whitespace())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().chain(chars.flat_map(|c| c.to_lowercase())).collect(),
                None => String::new(),
            }
        })
        .collect()
}

fn sentence_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at_start = true;
    for c in s.chars() {
        if at_start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            at_start = false;
        } else {
            out.extend(c.to_lowercase());
            if matches!(c, '.' | '!' | '?') || c == '\n' { at_start = true; }
        }
    }
    out
}

fn read_text(path: &Path) -> std::io::Result<String> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(s),
        Err(_) => {
            let bytes = std::fs::read(path)?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
    }
}

fn file_title(path: &Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string()
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 { format!("{} B", bytes) }
    else if bytes < 1024 * 1024 { format!("{:.1} KB", bytes as f64 / 1024.0) }
    else { format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0)) }
}

fn unix_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn format_now() -> String {
    let secs = unix_now() as i64;
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let hour = tod / 3600;
    let minute = (tod % 3600) / 60;
    let (y, m, d) = days_to_ymd(days);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", y, m, d, hour, minute)
}

fn days_to_ymd(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y } as i32, m, d)
}
