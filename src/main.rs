mod model;
mod settings;
mod sources;
mod theme;

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{
    Align, Button, Color32, Frame, Label, Layout, Margin, Response, RichText, Sense, Stroke,
    StrokeKind, Ui,
};

use model::{Message, Role, Session, Source};
use sources::TrashEntry;

fn main() -> eframe::Result {
    if handle_cli() {
        return Ok(());
    }

    let settings = settings::Settings::load();
    let theme = theme_preference(&settings.theme);
    let size = settings.window.unwrap_or([1280.0, 820.0]);

    // Mesmo nome do arquivo .desktop, para o Wayland achar o ícone.
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([900.0, 520.0])
        .with_title("chathist")
        .with_app_id("chathist");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(
        "../assets/icons/hicolor/256x256/apps/chathist.png"
    )) {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "chathist",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            cc.egui_ctx.set_theme(theme);
            theme::apply_palette(&cc.egui_ctx, theme::resolve(&cc.egui_ctx, theme));
            Ok(Box::new(App::new(cc, settings)))
        }),
    )
}

fn theme_preference(key: &str) -> egui::ThemePreference {
    match key {
        "light" => egui::ThemePreference::Light,
        "dark" => egui::ThemePreference::Dark,
        _ => egui::ThemePreference::System,
    }
}

fn handle_cli() -> bool {
    let mut args = std::env::args().skip(1);
    let Some(flag) = args.next() else {
        return false;
    };

    match flag.as_str() {
        "--list" => {
            let listing = sources::list_all();
            for session in &listing.sessions {
                println!(
                    "{}\t{}\t{}\t{}",
                    session.source.key(),
                    session.updated_str(),
                    session.project,
                    session.title_or_id()
                );
            }
            for warning in &listing.warnings {
                eprintln!("aviso: {warning}");
            }
            true
        }
        "--dump" => {
            let key = args.next().unwrap_or_default();
            let listing = sources::list_all();
            match listing.sessions.iter().find(|s| s.key() == key) {
                Some(session) => match sources::detail_text(session) {
                    Ok(text) => println!("{text}"),
                    Err(err) => eprintln!("erro: {err:#}"),
                },
                None => eprintln!("sessão não encontrada: {key}"),
            }
            true
        }
        _ => false,
    }
}

struct Detail {
    key: String,
    messages: Vec<Message>,
}

#[derive(Clone)]
enum Confirm {
    One(String),
    Many(Vec<String>),
}

enum RowAction {
    None,
    Open,
    Trash,
}

struct App {
    sessions: Vec<Session>,
    warnings: Vec<String>,
    filter: String,
    project_filter: Option<String>,
    period: Period,
    enabled: Vec<Source>,
    selected: Option<String>,
    detail: Option<Detail>,
    hovered: Option<String>,
    selecting: bool,
    checked: BTreeSet<String>,
    status: String,
    confirm: Option<Confirm>,
    trash: bool,
    trash_entries: Vec<TrashEntry>,
    trash_selected: Option<std::path::PathBuf>,
    purge: Option<std::path::PathBuf>,
    empty_trash: bool,
    help: bool,
    focused: bool,
    scroll_match: bool,
    scroll_list: bool,
    theme: egui::ThemePreference,
    ctx: egui::Context,
    /// Texto das conversas em minúsculas, para buscar no conteúdo.
    index: Arc<Mutex<HashMap<String, String>>>,
    /// Reloads incrementam isto; um índice antigo não sobrescreve o novo.
    index_epoch: Arc<AtomicU64>,
    /// Impressão digital da lista já indexada, para não reler tudo ao atualizar.
    indexed: Option<u64>,
    saved: settings::Settings,
    last_save: Instant,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, settings: settings::Settings) -> Self {
        let enabled = match &settings.sources {
            None => Source::ALL.to_vec(),
            Some(keys) => Source::ALL
                .iter()
                .copied()
                .filter(|source| keys.iter().any(|key| key == source.key()))
                .collect(),
        };
        let mut app = Self {
            sessions: Vec::new(),
            warnings: Vec::new(),
            filter: String::new(),
            project_filter: settings.project.clone(),
            period: Period::from_key(&settings.period),
            enabled,
            selected: None,
            detail: None,
            hovered: None,
            selecting: false,
            checked: BTreeSet::new(),
            status: String::new(),
            confirm: None,
            trash: false,
            trash_entries: Vec::new(),
            trash_selected: None,
            purge: None,
            empty_trash: false,
            help: false,
            focused: true,
            scroll_match: false,
            scroll_list: false,
            theme: theme_preference(&settings.theme),
            ctx: cc.egui_ctx.clone(),
            index: Arc::new(Mutex::new(HashMap::new())),
            index_epoch: Arc::new(AtomicU64::new(0)),
            indexed: None,
            saved: settings,
            last_save: Instant::now(),
        };
        app.reload();
        app
    }

    fn reload(&mut self) {
        let listing = sources::list_all();
        self.sessions = listing.sessions;
        self.warnings = listing.warnings;

        if let Some(key) = &self.selected
            && !self.sessions.iter().any(|s| &s.key() == key)
        {
            self.selected = None;
            self.detail = None;
        }

        if let Some(project) = &self.project_filter
            && !self.sessions.iter().any(|s| &s.project == project)
        {
            self.project_filter = None;
        }

        let sessions = &self.sessions;
        self.checked
            .retain(|key| sessions.iter().any(|s| &s.key() == key));

        self.start_index();
    }

    /// Lê a transcrição de todas as conversas fora da thread da UI; a busca
    /// passa a achar pelo texto assim que o índice fica pronto.
    fn start_index(&mut self) {
        // Atualizar sem nada novo (voltar o foco para a janela, por exemplo)
        // não deve reler todas as transcrições.
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for session in &self.sessions {
            std::hash::Hash::hash(&session.key(), &mut hasher);
            std::hash::Hash::hash(&session.updated, &mut hasher);
        }
        let fingerprint = std::hash::Hasher::finish(&hasher);
        if self.indexed == Some(fingerprint) {
            return;
        }
        self.indexed = Some(fingerprint);

        let epoch = self.index_epoch.fetch_add(1, Ordering::Relaxed) + 1;
        let index = self.index.clone();
        let epochs = self.index_epoch.clone();
        let sessions = self.sessions.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            for session in sessions {
                let mut text = sources::detail_text(&session).unwrap_or_default();
                // shortcut: sessão gigante fica indexada só no começo; aumentar se doer.
                if text.len() > 1 << 20 {
                    text.truncate(text.floor_char_boundary(1 << 20));
                }
                text.push_str(&session.preview);
                if epochs.load(Ordering::Relaxed) != epoch {
                    return;
                }
                // Publica cada conversa assim que lê, para a busca funcionar
                // mesmo quando uma fonte lenta ainda está sendo lida.
                if let Ok(mut guard) = index.lock() {
                    guard.insert(session.key(), text.to_lowercase());
                }
                ctx.request_repaint();
            }
        });
    }

    fn snapshot(&self) -> settings::Settings {
        settings::Settings {
            theme: match self.theme {
                egui::ThemePreference::Light => "light",
                egui::ThemePreference::Dark => "dark",
                egui::ThemePreference::System => "system",
            }
            .to_string(),
            sources: Some(
                self.enabled
                    .iter()
                    .map(|source| source.key().to_string())
                    .collect(),
            ),
            project: self.project_filter.clone(),
            period: self.period.key().to_string(),
            window: Some(self.ctx.input(|i| i.content_rect().size()).into()),
        }
    }

    /// Grava as preferências um instante depois da última mudança, para não
    /// escrever um arquivo a cada tecla.
    fn persist_settings(&mut self) {
        let due = self.last_save + Duration::from_millis(800);
        if let Some(remaining) = due.checked_duration_since(Instant::now()) {
            // Acorda a UI no vencimento; sem isso o app pode ficar parado e nunca salvar.
            self.ctx.request_repaint_after(remaining);
            return;
        }
        self.last_save = Instant::now();
        let current = self.snapshot();
        if current != self.saved && current.save().is_ok() {
            self.saved = current;
        }
    }

    fn restore_entry(&mut self, entry: &sources::TrashEntry) {
        match sources::restore(entry) {
            Ok(()) => {
                self.status = format!(
                    "“{}” restaurada no {}",
                    entry.title_or_id(),
                    entry.source.label()
                );
                self.trash_selected = None;
                self.load_trash();
                self.reload();
            }
            Err(err) => self.status = format!("Não foi possível restaurar: {err:#}"),
        }
    }

    fn load_trash(&mut self) {
        self.trash_entries = sources::trash_entries();
        if let Some(path) = &self.trash_selected
            && !self.trash_entries.iter().any(|entry| &entry.path == path)
        {
            self.trash_selected = None;
        }
    }

    fn ensure_detail(&mut self) {
        let Some(key) = self.selected.clone() else {
            self.detail = None;
            return;
        };
        if self.detail.as_ref().is_some_and(|d| d.key == key) {
            return;
        }
        let Some(session) = self.sessions.iter().find(|s| s.key() == key).cloned() else {
            return;
        };
        let messages = sources::detail(&session).unwrap_or_else(|err| {
            vec![Message {
                role: Role::System,
                text: format!("Erro ao carregar: {err:#}"),
            }]
        });
        self.detail = Some(Detail { key, messages });
    }

    fn select(&mut self, session: &Session) {
        self.selected = Some(session.key());
        self.detail = None;
        self.status.clear();
        self.scroll_match = !self.filter.trim().is_empty();
    }

    fn filtered(&self) -> Vec<usize> {
        let needle = self.filter.trim().to_lowercase();
        let now = chrono::Local::now();
        let index = self.index.lock().ok();
        self.sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| self.enabled.contains(&s.source))
            .filter(|(_, s)| {
                self.project_filter
                    .as_ref()
                    .is_none_or(|project| &s.project == project)
            })
            .filter(|(_, s)| self.period.contains(s.updated, now))
            .filter(|(_, s)| {
                needle.is_empty()
                    || matches_query(s, &needle, index.as_ref().and_then(|map| map.get(&s.key())))
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Janela de ajuda: o que o app faz e todos os atalhos de teclado.
    fn show_help(&mut self, ctx: &egui::Context) {
        let cmd = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl"
        };
        let features: [(&str, &str); 6] = [
            (
                "Buscar e filtrar",
                "Busca por título, projeto, id ou texto; filtros por app, período e projeto.",
            ),
            (
                "Ler",
                "Clique numa conversa para ver a transcrição completa.",
            ),
            (
                "Reabrir",
                "Copie o comando que retoma a conversa no app de origem.",
            ),
            (
                "Excluir",
                "Lixeira na linha, Selecionar para várias ou lixeira do projeto no filtro.",
            ),
            (
                "Lixeira",
                "Nada é apagado na hora: releia, apague de vez ou esvazie.",
            ),
            (
                "Tema",
                "Siga o sistema ou escolha claro ou escuro no canto superior.",
            ),
        ];
        let shortcuts: Vec<(Vec<&str>, &str)> = vec![
            (vec![cmd, "F"], "Focar a busca"),
            (
                vec!["Esc"],
                "Limpar a busca / sair da seleção ou da lixeira",
            ),
            (vec!["Delete"], "Excluir a conversa aberta ou as marcadas"),
            (vec!["Enter"], "Confirmar a exclusão (Espaço também)"),
            (vec!["Esc"], "Cancelar uma confirmação"),
            (vec!["↑", "↓"], "Percorrer e abrir as conversas da lista"),
            (vec!["F5"], "Atualizar a lista"),
            (vec![cmd, "R"], "Atualizar a lista"),
            (vec!["F1"], "Abrir ou fechar esta ajuda"),
        ];

        let response = egui::Modal::new(egui::Id::unique("help"))
            .frame(
                Frame::new()
                    .fill(theme::raised())
                    .stroke(Stroke::new(1.0, theme::hairline()))
                    .corner_radius(14)
                    .inner_margin(Margin::same(26)),
            )
            .show(ctx, |ui| {
                ui.set_width(520.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Como usar o chathist")
                            .font(theme::display(22.0))
                            .color(theme::text()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("✕").font(theme::ui(13.0)).color(theme::dim()),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Fechar (Esc)")
                            .clicked()
                        {
                            self.help = false;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Conversas locais de OpenCode, Claude Code, Codex, Goose e Antigravity.",
                    )
                    .font(theme::ui(13.0))
                    .color(theme::dim()),
                );

                ui.add_space(18.0);
                section_title(ui, "Funções");
                for (name, text) in features {
                    ui.horizontal_top(|ui| {
                        ui.add_sized(
                            [120.0, 20.0],
                            Label::new(
                                RichText::new(name)
                                    .font(theme::ui(13.5))
                                    .color(theme::text()),
                            ),
                        );
                        ui.add(
                            Label::new(
                                RichText::new(text)
                                    .font(theme::ui(13.0))
                                    .color(theme::dim()),
                            )
                            .wrap(),
                        );
                    });
                    ui.add_space(4.0);
                }

                ui.add_space(14.0);
                section_title(ui, "Atalhos");
                for (keys, text) in &shortcuts {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(120.0, 24.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for key in keys {
                                    keycap(ui, key);
                                }
                            },
                        );
                        ui.label(
                            RichText::new(*text)
                                .font(theme::ui(13.0))
                                .color(theme::dim()),
                        );
                    });
                    ui.add_space(2.0);
                }

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("chathist · MIT")
                            .font(theme::ui(11.5))
                            .color(theme::faint()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.hyperlink_to(
                            RichText::new("Lucas Campos")
                                .font(theme::ui(11.5))
                                .color(theme::dim()),
                            "https://github.com/lucascampos42",
                        );
                        ui.label(
                            RichText::new("desenvolvido por")
                                .font(theme::ui(11.5))
                                .color(theme::faint()),
                        );
                    });
                });
            });
        if response.should_close() {
            self.help = false;
        }
    }

    /// ↑/↓ percorrem a lista e abrem a conversa; com a busca em foco, ↓ entra
    /// na lista. No modo de seleção, Enter marca ou desmarca a conversa atual.
    fn keyboard_nav(&mut self, ctx: &egui::Context) {
        if self.trash
            || self.help
            || self.confirm.is_some()
            || self.purge.is_some()
            || self.empty_trash
        {
            return;
        }
        let search_focused = ctx.memory(|m| m.has_focus(egui::Id::unique("search")));
        if ctx.text_edit_focused() && !search_focused {
            return;
        }
        let (up, down, enter) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::Enter),
            )
        });
        if search_focused && !down {
            return;
        }

        if enter && self.selecting && !search_focused {
            if let Some(key) = self.selected.clone() {
                self.toggle_checked(key);
            }
            return;
        }
        if !up && !down {
            return;
        }

        let list = self.filtered();
        if list.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|key| list.iter().position(|&i| &self.sessions[i].key() == key));
        let next = match (current, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(list.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        if search_focused {
            ctx.memory_mut(|m| m.surrender_focus(egui::Id::unique("search")));
        }
        if current != Some(next) {
            let session = self.sessions[list[next]].clone();
            self.select(&session);
            self.scroll_list = true;
        }
    }

    fn has_filters(&self) -> bool {
        !self.filter.trim().is_empty()
            || self.project_filter.is_some()
            || self.period != Period::Any
            || Source::ALL
                .iter()
                .any(|s| !self.enabled.contains(s) && self.sessions.iter().any(|x| x.source == *s))
    }

    fn clear_filters(&mut self) {
        self.filter.clear();
        self.project_filter = None;
        self.period = Period::Any;
        self.enabled = Source::ALL.to_vec();
    }

    /// Busca com lupa, botão de limpar, `Ctrl+F` para focar e `Esc` para limpar.
    fn search_field(&mut self, ui: &mut Ui) {
        let id = egui::Id::unique("search");
        let focused = ui.memory(|m| m.has_focus(id));
        let stroke = if focused {
            Stroke::new(1.5, theme::accent())
        } else {
            Stroke::new(1.0, theme::hairline())
        };
        Frame::new()
            .fill(theme::bg())
            .stroke(stroke)
            .corner_radius(11)
            .inner_margin(Margin {
                left: 10,
                right: 8,
                top: 6,
                bottom: 6,
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_height(24.0);
                    let (icon, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                    let color = if focused {
                        theme::accent()
                    } else {
                        theme::faint()
                    };
                    let center = icon.center() - egui::vec2(1.0, 1.0);
                    ui.painter()
                        .circle_stroke(center, 5.0, Stroke::new(1.6, color));
                    ui.painter().line_segment(
                        [center + egui::vec2(3.7, 3.7), center + egui::vec2(7.0, 7.0)],
                        Stroke::new(1.8, color),
                    );
                    ui.add_space(4.0);

                    let has_text = !self.filter.is_empty();
                    let right = if has_text { 26.0 } else { 52.0 };
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.filter)
                            .id(id)
                            .hint_text(
                                RichText::new("Buscar no título, no projeto e na conversa")
                                    .color(theme::faint()),
                            )
                            .font(theme::ui(14.0))
                            .text_color(theme::text())
                            .desired_width((ui.available_width() - right).max(60.0))
                            .frame(Frame::NONE)
                            .margin(Margin::ZERO)
                            .min_size(egui::vec2(0.0, 22.0))
                            .align(egui::Align2::LEFT_CENTER),
                    );
                    if edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.filter.clear();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if has_text {
                            let clear = ui
                                .add(
                                    Button::new(
                                        RichText::new("✕")
                                            .font(theme::ui(12.0))
                                            .color(theme::dim()),
                                    )
                                    .fill(theme::raised())
                                    .corner_radius(99)
                                    .min_size(egui::vec2(20.0, 20.0)),
                                )
                                .on_hover_text("Limpar busca (Esc)");
                            if clear.clicked() {
                                self.filter.clear();
                                ui.memory_mut(|m| m.request_focus(id));
                            }
                        } else if !focused {
                            let galley = ui.painter().layout_no_wrap(
                                "Ctrl F".to_string(),
                                theme::mono(10.5),
                                theme::faint(),
                            );
                            let size = galley.size() + egui::vec2(10.0, 4.0);
                            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                            ui.painter().rect_stroke(
                                rect,
                                5.0,
                                Stroke::new(1.0, theme::hairline()),
                                StrokeKind::Inside,
                            );
                            ui.painter().galley(
                                rect.center() - galley.size() / 2.0,
                                galley,
                                theme::faint(),
                            );
                        }
                    });
                });
            });

        let shortcut = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F));
        if shortcut {
            ui.memory_mut(|m| m.request_focus(id));
        }
    }

    fn projects(&self) -> Vec<(String, String)> {
        let mut projects: Vec<(String, String)> = self
            .sessions
            .iter()
            .filter(|s| !s.project.trim().is_empty())
            .map(|s| (s.project.clone(), s.project_name()))
            .collect();
        projects.sort_by_key(|a| a.1.to_lowercase());
        projects.dedup_by(|a, b| a.0 == b.0);
        projects
    }

    fn toggle_checked(&mut self, key: String) {
        if !self.checked.remove(&key) {
            self.checked.insert(key);
        }
    }

    fn check_all_visible(&mut self) {
        for index in self.filtered() {
            self.checked.insert(self.sessions[index].key());
        }
    }

    fn exit_selecting(&mut self) {
        self.selecting = false;
        self.checked.clear();
    }

    fn trash_one(&mut self, key: &str) {
        let Some(session) = self.sessions.iter().find(|s| s.key() == key).cloned() else {
            return;
        };
        self.status = match sources::trash(&session) {
            Ok(path) => format!("Movido para {}", path.display()),
            Err(err) => format!("Falha ao remover: {err:#}"),
        };
        self.selected = None;
        self.detail = None;
        self.reload();
    }

    fn trash_many(&mut self, keys: Vec<String>) {
        // shortcut: one open/transaction per session; batch if bulk deletes get slow.
        let mut moved = 0usize;
        let mut failures = 0usize;
        for key in keys {
            let Some(session) = self.sessions.iter().find(|s| s.key() == key).cloned() else {
                continue;
            };
            match sources::trash(&session) {
                Ok(_) => moved += 1,
                Err(_) => failures += 1,
            }
        }

        self.status = if failures == 0 {
            format!("{moved} conversa(s) movida(s) para a lixeira")
        } else {
            format!("{moved} movida(s), {failures} falha(s)")
        };
        self.selected = None;
        self.detail = None;
        self.exit_selecting();
        self.reload();
    }

    fn trash_panel(&mut self, ui: &mut Ui) {
        let mut back = false;
        let mut open = None;
        let root = sources::trash_root()
            .map(|path| path.display().to_string())
            .unwrap_or_default();

        Frame::new()
            .inner_margin(Margin {
                left: 22,
                right: 22,
                top: 16,
                bottom: 14,
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Lixeira")
                            .font(theme::ui(12.5))
                            .color(theme::dim()),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new(format!("{}", self.trash_entries.len()))
                            .font(theme::mono(11.0))
                            .color(theme::faint()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("Voltar")
                                        .font(theme::ui(12.0))
                                        .color(theme::faint()),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Voltar às conversas (Esc)")
                            .clicked()
                        {
                            back = true;
                        }
                        ui.add_space(12.0);
                        let empty = self.trash_entries.is_empty();
                        let esvaziar =
                            Button::new(RichText::new("Esvaziar").font(theme::ui(12.0)).color(
                                if empty {
                                    theme::faint()
                                } else {
                                    theme::danger()
                                },
                            ))
                            .frame(false);
                        if ui
                            .add_enabled(!empty, esvaziar)
                            .on_hover_text("Apagar tudo da lixeira de vez")
                            .clicked()
                        {
                            self.empty_trash = true;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.add(
                    Label::new(
                        RichText::new(&root)
                            .font(theme::mono(10.5))
                            .color(theme::faint()),
                    )
                    .truncate(),
                )
                .on_hover_text("Snapshots recuperáveis; nada é apagado de vez sem confirmação");
            });

        let top = ui.cursor().top();
        ui.painter().hline(
            ui.max_rect().x_range(),
            top,
            Stroke::new(1.0, theme::hairline()),
        );

        if self.trash_entries.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Lixeira vazia")
                        .font(theme::display(20.0))
                        .color(theme::dim()),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new("As conversas excluídas ficam aqui, com a transcrição salva.")
                        .font(theme::ui(13.0))
                        .color(theme::faint()),
                );
            });
        } else {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(6.0);
                    for entry in &self.trash_entries {
                        let selected = self.trash_selected.as_deref() == Some(entry.path.as_path());
                        if trash_row(ui, entry, selected).clicked() {
                            open = Some(entry.path.clone());
                        }
                    }
                });
        }

        if back {
            self.trash = false;
            self.trash_selected = None;
        }
        if let Some(path) = open {
            self.trash_selected = Some(path);
        }
    }

    fn trash_detail(&mut self, ui: &mut Ui) {
        let entry = self
            .trash_selected
            .as_ref()
            .and_then(|path| self.trash_entries.iter().find(|entry| &entry.path == path))
            .cloned();

        let Some(entry) = entry else {
            let rect = ui.max_rect();
            let center = rect.center();
            ui.painter().text(
                egui::pos2(center.x, center.y - 18.0),
                egui::Align2::CENTER_CENTER,
                "Escolha uma conversa na lixeira",
                theme::display(24.0),
                theme::dim(),
            );
            ui.painter().text(
                egui::pos2(center.x, center.y + 16.0),
                egui::Align2::CENTER_CENTER,
                "Ela continua aqui, com a transcrição salva, até você apagar de vez.",
                theme::ui(13.5),
                theme::faint(),
            );
            return;
        };

        Frame::new()
            .inner_margin(Margin {
                left: 34,
                right: 34,
                top: 20,
                bottom: 18,
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let purge = Button::new(
                            RichText::new("Apagar de vez")
                                .font(theme::ui(12.5))
                                .color(theme::danger()),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::new(1.0, theme::hairline()))
                        .corner_radius(7)
                        .min_size(egui::vec2(0.0, 30.0));
                        if ui.add(purge).clicked() {
                            self.purge = Some(entry.path.clone());
                        }
                        ui.add_space(6.0);
                        let restore = Button::new(
                            RichText::new("↩  Restaurar")
                                .font(theme::ui(12.5))
                                .color(theme::accent()),
                        )
                        .fill(theme::accent_soft())
                        .stroke(Stroke::NONE)
                        .corner_radius(7)
                        .min_size(egui::vec2(0.0, 30.0));
                        if ui
                            .add(restore)
                            .on_hover_text(format!(
                                "Devolver a conversa ao {}",
                                entry.source.label()
                            ))
                            .clicked()
                        {
                            self.restore_entry(&entry);
                        }
                    });
                });

                ui.add_space(10.0);
                ui.add(
                    Label::new(
                        RichText::new(entry.title_or_id())
                            .font(theme::display(27.0))
                            .color(theme::text()),
                    )
                    .wrap(),
                );
                if !entry.project.is_empty() {
                    ui.add_space(4.0);
                    ui.add(
                        Label::new(
                            RichText::new(&entry.project)
                                .font(theme::mono(11.5))
                                .color(theme::faint()),
                        )
                        .truncate(),
                    );
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let color = theme::source_color(entry.source);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(6.0, 6.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.0, color);
                    ui.label(
                        RichText::new(entry.source.label())
                            .font(theme::ui(12.0))
                            .color(color),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("na lixeira em {}", entry.trashed_short()))
                            .font(theme::ui(12.0))
                            .color(theme::dim()),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        Label::new(
                            RichText::new(&entry.id)
                                .font(theme::mono(11.0))
                                .color(theme::faint()),
                        )
                        .truncate(),
                    );
                });
            });

        let rect = ui.max_rect();
        ui.painter().hline(
            rect.x_range(),
            rect.top(),
            Stroke::new(1.0, theme::hairline()),
        );

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let pad = 34.0;
                let max_width = 760.0;
                let extra = ((ui.available_width() - max_width - pad * 2.0) / 2.0).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(pad + extra);
                    ui.vertical(|ui| {
                        ui.set_max_width(max_width);
                        ui.add_space(18.0);
                        transcript_ui(ui, &transcript_messages(&entry.transcript), "", &mut false);
                        ui.add_space(48.0);
                    });
                });
            });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.ensure_detail();
        self.persist_settings();
        let ctx = ui.ctx().clone();

        // Relê as conversas ao voltar para a janela: o que mudou nos outros apps
        // aparece sozinho, sem precisar do botão.
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        if focused && !self.focused {
            self.reload();
        }
        self.focused = focused;
        self.keyboard_nav(&ctx);
        if ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::F5)
                || i.consume_key(egui::Modifiers::COMMAND, egui::Key::R)
        }) {
            self.reload();
        }

        // Follow live OS theme changes while in "Sistema".
        if self.theme == egui::ThemePreference::System
            && let Some(system) = ctx.system_theme()
        {
            let light = system == egui::Theme::Light;
            if light != theme::is_light() {
                theme::apply_palette(&ctx, light);
            }
        }

        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.help = !self.help;
        }
        if self.help {
            self.show_help(&ctx);
        }

        if !self.help
            && self.confirm.is_none()
            && self.selecting
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.exit_selecting();
        }

        if !self.help
            && self.confirm.is_none()
            && self.trash
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.trash = false;
            self.trash_selected = None;
        }

        if !self.help
            && self.confirm.is_none()
            && self.purge.is_none()
            && !self.empty_trash
            && self.trash
            && !ctx.text_edit_focused()
            && ctx.input(|i| i.key_pressed(egui::Key::Delete))
        {
            self.purge = self.trash_selected.clone();
        }

        if !self.help
            && self.confirm.is_none()
            && !self.trash
            && !ctx.text_edit_focused()
            && ctx.input(|i| i.key_pressed(egui::Key::Delete))
        {
            if self.selecting {
                if !self.checked.is_empty() {
                    self.confirm = Some(Confirm::Many(self.checked.iter().cloned().collect()));
                }
            } else if let Some(key) = self.selected.clone() {
                self.confirm = Some(Confirm::One(key));
            }
        }

        let mut select_now: Option<usize> = None;
        let mut hover_now: Option<String> = None;
        let mut toggle_now: Option<String> = None;
        let mut trash_now: Option<String> = None;

        egui::Panel::top("header")
            .exact_size(60.0)
            .frame(Frame::new().fill(theme::panel()).inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(20.0);
                    brand_mark(ui);
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("chathist")
                            .font(theme::display(19.0))
                            .color(theme::text()),
                    );
                    ui.add_space(10.0);
                    pill(
                        ui,
                        "arquivo local de conversas",
                        theme::dim(),
                        theme::raised(),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(20.0);
                        if help_button(ui).clicked() {
                            self.help = true;
                        }
                        ui.add_space(8.0);
                        if round_button(ui, "⟳", theme::ui(16.0))
                            .on_hover_text(
                                "Atualizar a lista (F5)\nTambém atualiza sozinho ao voltar para a janela",
                            )
                            .clicked()
                        {
                            self.reload();
                        }
                        ui.add_space(8.0);
                        pill(
                            ui,
                            &format!("{} conversas", self.sessions.len()),
                            theme::accent(),
                            theme::accent_soft(),
                        );
                        ui.add_space(8.0);
                        if theme_switch(ui, &mut self.theme) {
                            ctx.set_theme(self.theme);
                            theme::apply_palette(&ctx, theme::resolve(&ctx, self.theme));
                        }
                    });
                });

                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom(),
                    Stroke::new(1.0, theme::hairline()),
                );
            });

        egui::Panel::bottom("status")
            .exact_size(32.0)
            .frame(Frame::new().fill(theme::panel()).inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(22.0);
                    let summary = if self.trash {
                        format!("{} na lixeira", self.trash_entries.len())
                    } else {
                        format!(
                            "{} de {} conversas",
                            self.filtered().len(),
                            self.sessions.len()
                        )
                    };
                    ui.label(
                        RichText::new(summary)
                            .font(theme::mono(11.5))
                            .color(theme::faint()),
                    );
                    if !self.status.is_empty() {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(&self.status)
                                .font(theme::ui(12.0))
                                .color(theme::dim()),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(22.0);
                        if !self.warnings.is_empty() {
                            ui.add(
                                Label::new(
                                    RichText::new(format!(
                                        "{} fonte(s) com aviso",
                                        self.warnings.len()
                                    ))
                                    .font(theme::ui(12.0))
                                    .color(theme::accent()),
                                )
                                .sense(Sense::hover()),
                            )
                            .on_hover_text(self.warnings.join("\n"));
                        }
                    });
                });
                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.x_range(),
                    rect.top(),
                    Stroke::new(1.0, theme::hairline()),
                );
            });

        egui::Panel::left("list")
            .resizable(true)
            .default_size(428.0)
            .min_size(344.0)
            .max_size(600.0)
            .frame(Frame::new().fill(theme::panel()).inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                if self.trash {
                    self.trash_panel(ui);
                    return;
                }

                Frame::new()
                    .inner_margin(Margin {
                        left: 22,
                        right: 22,
                        top: 16,
                        bottom: 14,
                    })
                    .show(ui, |ui| {
                        self.search_field(ui);

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Conversas")
                                    .font(theme::ui(12.5))
                                    .color(theme::dim()),
                            );
                            ui.add_space(5.0);
                            ui.label(
                                RichText::new(format!("{}", self.filtered().len()))
                                    .font(theme::mono(11.0))
                                    .color(theme::faint()),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let label = if self.selecting {
                                    "Cancelar"
                                } else {
                                    "Selecionar"
                                };
                                let color = if self.selecting {
                                    theme::accent()
                                } else {
                                    theme::faint()
                                };
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new(label).font(theme::ui(12.0)).color(color),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("Excluir várias conversas de uma vez")
                                    .clicked()
                                {
                                    if self.selecting {
                                        self.exit_selecting();
                                    } else {
                                        self.selecting = true;
                                    }
                                }
                                ui.add_space(12.0);
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new("Lixeira")
                                                .font(theme::ui(12.0))
                                                .color(theme::faint()),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("Conversas movidas para a lixeira")
                                    .clicked()
                                {
                                    self.trash = true;
                                    self.selecting = false;
                                    self.load_trash();
                                }
                            });
                        });

                        if self.selecting {
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{} selecionada(s)", self.checked.len()))
                                        .font(theme::ui(12.0))
                                        .color(if self.checked.is_empty() {
                                            theme::faint()
                                        } else {
                                            theme::accent()
                                        }),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let can_delete = !self.checked.is_empty();
                                    let delete = Button::new(
                                        RichText::new("Excluir").font(theme::ui(12.0)).color(
                                            if can_delete {
                                                theme::danger()
                                            } else {
                                                theme::faint()
                                            },
                                        ),
                                    )
                                    .frame(false);
                                    if ui.add_enabled(can_delete, delete).clicked() {
                                        self.confirm = Some(Confirm::Many(
                                            self.checked.iter().cloned().collect(),
                                        ));
                                    }
                                    ui.add_space(2.0);
                                    if ui
                                        .add(
                                            Button::new(
                                                RichText::new("Todas")
                                                    .font(theme::ui(12.0))
                                                    .color(theme::faint()),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Selecionar as conversas visíveis")
                                        .clicked()
                                    {
                                        self.check_all_visible();
                                    }
                                    ui.add_space(2.0);
                                    if ui
                                        .add_enabled(
                                            !self.checked.is_empty(),
                                            Button::new(
                                                RichText::new("Limpar")
                                                    .font(theme::ui(12.0))
                                                    .color(theme::faint()),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        self.checked.clear();
                                    }
                                });
                            });
                        }

                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            for source in Source::ALL {
                                let count =
                                    self.sessions.iter().filter(|s| s.source == source).count();
                                if count == 0 {
                                    continue;
                                }
                                let active = self.enabled.contains(&source);
                                if chip(ui, source, active).clicked() {
                                    if active {
                                        self.enabled.retain(|s| *s != source);
                                    } else {
                                        self.enabled.push(source);
                                    }
                                }
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("período")
                                    .font(theme::ui(11.5))
                                    .color(theme::faint()),
                            );
                            ui.add_space(2.0);
                            for period in Period::ALL {
                                if period_chip(ui, period.label(), self.period == period).clicked()
                                {
                                    self.period = period;
                                }
                            }
                            if self.has_filters() {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(
                                            Button::new(
                                                RichText::new("Limpar filtros")
                                                    .font(theme::ui(12.0))
                                                    .color(theme::accent()),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        self.clear_filters();
                                    }
                                });
                            }
                        });

                        ui.add_space(10.0);
                        let projects = self.projects();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("projeto")
                                    .font(theme::ui(11.5))
                                    .color(theme::faint()),
                            );
                            ui.add_space(2.0);
                            let selected = self
                                .project_filter
                                .as_deref()
                                .map(Session::project_label)
                                .unwrap_or_else(|| "Todos os projetos".to_string());
                            let trash_room = if self.project_filter.is_some() {
                                34.0
                            } else {
                                0.0
                            };
                            let width = (ui.available_width() - 4.0 - trash_room).max(120.0);
                            egui::ComboBox::from_id_salt("project-filter")
                                .selected_text(
                                    RichText::new(selected)
                                        .font(theme::ui(12.0))
                                        .color(theme::text()),
                                )
                                .width(width)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            self.project_filter.is_none(),
                                            "Todos os projetos",
                                        )
                                        .clicked()
                                    {
                                        self.project_filter = None;
                                    }
                                    for (path, label) in &projects {
                                        let active =
                                            self.project_filter.as_deref() == Some(path.as_str());
                                        let response = ui.selectable_label(active, label);
                                        if response.clicked() {
                                            self.project_filter = Some(path.clone());
                                        }
                                        response.on_hover_text(path);
                                    }
                                });
                            if let Some(project) = self.project_filter.clone() {
                                let keys: Vec<String> = self
                                    .sessions
                                    .iter()
                                    .filter(|s| s.project == project)
                                    .map(|s| s.key())
                                    .collect();
                                let trash = trash_button(ui).on_hover_text(format!(
                                    "Mover as {} conversas deste projeto para a lixeira",
                                    keys.len()
                                ));
                                if trash.clicked() && !keys.is_empty() {
                                    self.confirm = Some(Confirm::Many(keys));
                                }
                            }
                        });
                    });

                let top = ui.cursor().top();
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    top,
                    Stroke::new(1.0, theme::hairline()),
                );

                let filtered = self.filtered();
                if filtered.is_empty() {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Nada encontrado")
                                .font(theme::display(20.0))
                                .color(theme::dim()),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Ajuste a busca, o app ou o projeto.")
                                .font(theme::ui(13.0))
                                .color(theme::faint()),
                        );
                    });
                    return;
                }

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let now = chrono::Local::now();
                        let mut group = String::new();
                        for index in filtered {
                            let session = &self.sessions[index];
                            let label = model::date_group(session.updated, now);
                            if label != group {
                                group_header(ui, &label, group.is_empty());
                                group = label;
                            }
                            let key = session.key();
                            let selected = self.selected.as_deref() == Some(key.as_str());
                            let hovered = self.hovered.as_deref() == Some(key.as_str());
                            let check = self.selecting.then(|| self.checked.contains(&key));
                            let (response, action) =
                                session_row(ui, session, selected, hovered, check);
                            if selected && self.scroll_list {
                                response.scroll_to_me(None);
                                self.scroll_list = false;
                            }
                            match action {
                                RowAction::Open => {
                                    if self.selecting {
                                        toggle_now = Some(key.clone());
                                    } else {
                                        select_now = Some(index);
                                    }
                                }
                                RowAction::Trash => trash_now = Some(key.clone()),
                                RowAction::None => {}
                            }
                            if response.hovered() {
                                hover_now = Some(key);
                            }
                        }
                    });

                let rect = ui.max_rect();
                ui.painter().vline(
                    rect.right(),
                    rect.y_range(),
                    Stroke::new(1.0, theme::hairline()),
                );
            });

        self.hovered = hover_now;
        if let Some(key) = toggle_now {
            self.toggle_checked(key);
        }
        if let Some(key) = trash_now {
            self.confirm = Some(Confirm::One(key));
        }
        if let Some(index) = select_now {
            let session = self.sessions[index].clone();
            self.select(&session);
        }

        let selected = self
            .selected
            .as_ref()
            .and_then(|key| self.sessions.iter().find(|s| &s.key() == key).cloned());

        let mut reload_detail = false;
        let mut ask_trash = false;
        let mut export_status: Option<String> = None;

        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::bg()).inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                if self.trash {
                    self.trash_detail(ui);
                    return;
                }

                let Some(session) = &selected else {
                    empty_detail(ui);
                    return;
                };

                Frame::new()
                    .inner_margin(Margin {
                        left: 34,
                        right: 34,
                        top: 20,
                        bottom: 18,
                    })
                    .show(ui, |ui| {
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                            // Botões ficam no topo à direita; o título ocupa o resto
                            // da largura e quebra linha sem empurrá-los para baixo.
                            ui.horizontal(|ui| {
                                let mut trash = trash_button(ui);
                                if self.confirm.is_none() {
                                    trash = trash.on_hover_text("Mover para a lixeira (Delete)");
                                }
                                if trash.clicked() {
                                    ask_trash = true;
                                }
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new("Recarregar")
                                                .font(theme::ui(12.5))
                                                .color(theme::dim()),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    reload_detail = true;
                                }
                                if let Some(detail) =
                                    self.detail.as_ref().filter(|d| d.key == session.key())
                                {
                                    let md = model::markdown(session, &detail.messages);
                                    ui.menu_button(
                                        RichText::new("Exportar")
                                            .font(theme::ui(12.5))
                                            .color(theme::dim()),
                                        |ui| {
                                            if ui.button("Copiar como Markdown").clicked() {
                                                ui.ctx().copy_text(md.clone());
                                                export_status = Some(
                                                    "Conversa copiada como Markdown".to_string(),
                                                );
                                                ui.close();
                                            }
                                            if ui.button("Salvar .md em Downloads").clicked() {
                                                export_status =
                                                    Some(match save_markdown(session, &md) {
                                                        Ok(path) => {
                                                            format!("Salvo em {}", path.display())
                                                        }
                                                        Err(err) => {
                                                            format!("Falha ao salvar: {err:#}")
                                                        }
                                                    });
                                                ui.close();
                                            }
                                        },
                                    );
                                }
                            });
                            ui.add_space(16.0);
                            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                                ui.add(
                                    Label::new(
                                        RichText::new(session.title_or_id())
                                            .font(theme::display(27.0))
                                            .color(theme::text()),
                                    )
                                    .wrap(),
                                );
                            });
                        });
                        if !session.project.is_empty() {
                            ui.add_space(4.0);
                            ui.add(
                                Label::new(
                                    RichText::new(&session.project)
                                        .font(theme::mono(11.5))
                                        .color(theme::faint()),
                                )
                                .truncate(),
                            );
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let color = theme::source_color(session.source);
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(6.0, 6.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 3.0, color);
                            ui.label(
                                RichText::new(session.source.label())
                                    .font(theme::ui(12.0))
                                    .color(color),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(session.updated_short())
                                    .font(theme::ui(12.0))
                                    .color(theme::dim()),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                Label::new(
                                    RichText::new(&session.id)
                                        .font(theme::mono(11.0))
                                        .color(theme::faint()),
                                )
                                .truncate(),
                            );
                        });

                        ui.add_space(14.0);
                        reopen_row(ui, session, &mut self.status);
                    });

                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.x_range(),
                    rect.top(),
                    Stroke::new(1.0, theme::hairline()),
                );

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let pad = 34.0;
                        let max_width = 760.0;
                        let extra = ((ui.available_width() - max_width - pad * 2.0) / 2.0).max(0.0);
                        ui.horizontal_top(|ui| {
                            ui.add_space(pad + extra);
                            ui.vertical(|ui| {
                                ui.set_max_width(max_width);
                                ui.add_space(18.0);
                                match &self.detail {
                                    Some(detail) if detail.key == session.key() => {
                                        let needle = self.filter.trim().to_lowercase();
                                        let hits: usize = detail
                                            .messages
                                            .iter()
                                            .map(|m| match_ranges(&m.text, &needle).len())
                                            .sum();
                                        if hits > 0 {
                                            pill(
                                                ui,
                                                &format!(
                                                    "{hits} ocorrência(s) de “{}”",
                                                    self.filter.trim()
                                                ),
                                                theme::accent(),
                                                theme::accent_soft(),
                                            );
                                        }
                                        transcript_ui(
                                            ui,
                                            &detail.messages,
                                            &needle,
                                            &mut self.scroll_match,
                                        );
                                    }
                                    _ => {
                                        ui.label(
                                            RichText::new("Carregando…")
                                                .font(theme::ui(13.0))
                                                .color(theme::faint()),
                                        );
                                    }
                                }
                                ui.add_space(48.0);
                            });
                        });
                    });
            });

        if reload_detail {
            self.detail = None;
        }
        if let Some(status) = export_status {
            self.status = status;
        }
        if ask_trash && let Some(key) = &self.selected {
            self.confirm = Some(Confirm::One(key.clone()));
        }

        if let Some(confirm) = self.confirm.clone() {
            let (heading, lines, extra, keys) = match &confirm {
                Confirm::One(key) => {
                    let title = self
                        .sessions
                        .iter()
                        .find(|s| s.key() == *key)
                        .map(|s| s.title_or_id().to_string())
                        .unwrap_or_default();
                    (
                        "Mover para a lixeira?".to_string(),
                        vec![title],
                        None,
                        vec![key.clone()],
                    )
                }
                Confirm::Many(keys) => {
                    let lines: Vec<String> = keys
                        .iter()
                        .take(4)
                        .filter_map(|key| {
                            self.sessions
                                .iter()
                                .find(|s| &s.key() == key)
                                .map(|s| s.title_or_id().to_string())
                        })
                        .collect();
                    let extra =
                        (keys.len() > 4).then(|| format!("e mais {} conversa(s)", keys.len() - 4));
                    (
                        format!("Mover {} conversas para a lixeira?", keys.len()),
                        lines,
                        extra,
                        keys.clone(),
                    )
                }
            };
            let mut decision: Option<bool> = None;

            egui::Modal::new(egui::Id::unique("trash-confirm"))
                .frame(
                    Frame::new()
                        .fill(theme::raised())
                        .stroke(Stroke::new(1.0, theme::hairline()))
                        .corner_radius(14)
                        .inner_margin(Margin::same(24)),
                )
                .show(&ctx, |ui| {
                    ui.set_width(440.0);
                    ui.label(
                        RichText::new(&heading)
                            .font(theme::display(22.0))
                            .color(theme::text()),
                    );
                    ui.add_space(10.0);
                    for line in &lines {
                        ui.add(
                            Label::new(
                                RichText::new(line)
                                    .font(theme::ui(14.5))
                                    .color(theme::text()),
                            )
                            .truncate(),
                        );
                        ui.add_space(2.0);
                    }
                    if let Some(extra) = &extra {
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(extra)
                                .font(theme::ui(13.0))
                                .color(theme::faint()),
                        );
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "As conversas são exportadas para ~/.local/share/chathist/trash \
                             e removidas do app original. Feche o app original antes de confirmar.",
                        )
                        .font(theme::ui(12.5))
                        .color(theme::dim()),
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("Cancelar")
                                        .font(theme::ui(13.5))
                                        .color(theme::dim()),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::new(1.0, theme::hairline()))
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            decision = Some(false);
                        }
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("Mover")
                                        .font(theme::ui(13.5))
                                        .color(theme::bg()),
                                )
                                .fill(theme::danger())
                                .stroke(Stroke::NONE)
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            decision = Some(true);
                        }
                    });

                    if decision.is_none() {
                        let confirm = ctx.input(|i| {
                            i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)
                        });
                        if confirm {
                            decision = Some(true);
                        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                            decision = Some(false);
                        }
                    }
                });

            if let Some(confirmed) = decision {
                self.confirm = None;
                if confirmed {
                    if keys.len() == 1 {
                        self.trash_one(&keys[0]);
                    } else {
                        self.trash_many(keys);
                    }
                }
            }
        }

        if let Some(path) = self.purge.clone()
            && let Some(entry) = self
                .trash_entries
                .iter()
                .find(|entry| entry.path == path)
                .cloned()
        {
            let mut decision: Option<bool> = None;

            egui::Modal::new(egui::Id::unique("purge-confirm"))
                .frame(
                    Frame::new()
                        .fill(theme::raised())
                        .stroke(Stroke::new(1.0, theme::hairline()))
                        .corner_radius(14)
                        .inner_margin(Margin::same(24)),
                )
                .show(&ctx, |ui| {
                    ui.set_width(440.0);
                    ui.label(
                        RichText::new("Apagar definitivamente?")
                            .font(theme::display(22.0))
                            .color(theme::text()),
                    );
                    ui.add_space(10.0);
                    ui.add(
                        Label::new(
                            RichText::new(entry.title_or_id())
                                .font(theme::ui(14.5))
                                .color(theme::text()),
                        )
                        .truncate(),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "O snapshot e o arquivo guardado na lixeira serão removidos. \
                             Não dá para desfazer.",
                        )
                        .font(theme::ui(12.5))
                        .color(theme::dim()),
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("Cancelar")
                                        .font(theme::ui(13.5))
                                        .color(theme::dim()),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::new(1.0, theme::hairline()))
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            decision = Some(false);
                        }
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("Apagar")
                                        .font(theme::ui(13.5))
                                        .color(theme::bg()),
                                )
                                .fill(theme::danger())
                                .stroke(Stroke::NONE)
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            decision = Some(true);
                        }
                    });

                    if decision.is_none() {
                        let confirm = ctx.input(|i| {
                            i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)
                        });
                        if confirm {
                            decision = Some(true);
                        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                            decision = Some(false);
                        }
                    }
                });

            if let Some(confirmed) = decision {
                self.purge = None;
                if confirmed {
                    self.status = match sources::purge(&entry) {
                        Ok(()) => "Apagado definitivamente".to_string(),
                        Err(err) => format!("Falha ao apagar: {err:#}"),
                    };
                    if self.trash_selected.as_deref() == Some(entry.path.as_path()) {
                        self.trash_selected = None;
                    }
                    self.load_trash();
                }
            }
        }

        if self.empty_trash {
            let count = self.trash_entries.len();
            let mut decision: Option<bool> = None;

            egui::Modal::new(egui::Id::unique("empty-trash-confirm"))
                .frame(
                    Frame::new()
                        .fill(theme::raised())
                        .stroke(Stroke::new(1.0, theme::hairline()))
                        .corner_radius(14)
                        .inner_margin(Margin::same(24)),
                )
                .show(&ctx, |ui| {
                    ui.set_width(440.0);
                    ui.label(
                        RichText::new("Esvaziar a lixeira?")
                            .font(theme::display(22.0))
                            .color(theme::text()),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!("{count} conversa(s) serão apagadas de vez."))
                            .font(theme::ui(14.5))
                            .color(theme::text()),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Os snapshots e os arquivos guardados na lixeira serão removidos. \
                             Não dá para desfazer.",
                        )
                        .font(theme::ui(12.5))
                        .color(theme::dim()),
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("Cancelar")
                                        .font(theme::ui(13.5))
                                        .color(theme::dim()),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::new(1.0, theme::hairline()))
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            decision = Some(false);
                        }
                        if ui
                            .add(
                                Button::new(
                                    RichText::new("Esvaziar")
                                        .font(theme::ui(13.5))
                                        .color(theme::bg()),
                                )
                                .fill(theme::danger())
                                .stroke(Stroke::NONE)
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            decision = Some(true);
                        }
                    });

                    if decision.is_none() {
                        let confirm = ctx.input(|i| {
                            i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)
                        });
                        if confirm {
                            decision = Some(true);
                        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                            decision = Some(false);
                        }
                    }
                });

            if let Some(confirmed) = decision {
                self.empty_trash = false;
                if confirmed {
                    let mut failures = 0;
                    for entry in &self.trash_entries {
                        if sources::purge(entry).is_err() {
                            failures += 1;
                        }
                    }
                    self.status = if failures == 0 {
                        format!("{count} conversa(s) apagada(s) de vez")
                    } else {
                        format!("{failures} falha(s) ao apagar")
                    };
                    self.trash_selected = None;
                    self.load_trash();
                }
            }
        }
    }
}

fn trash_row(ui: &mut Ui, entry: &TrashEntry, selected: bool) -> Response {
    let fill = if selected {
        theme::raised()
    } else {
        Color32::TRANSPARENT
    };

    let response = Frame::new()
        .fill(fill)
        .inner_margin(Margin {
            left: 22,
            right: 22,
            top: 13,
            bottom: 13,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                Label::new(
                    RichText::new(entry.title_or_id())
                        .font(theme::ui(15.0))
                        .color(theme::text()),
                )
                .truncate(),
            );
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), Sense::hover());
                ui.painter()
                    .circle_filled(rect.center(), 3.0, theme::source_color(entry.source));
                let meta = if entry.project.is_empty() {
                    entry.source.label().to_string()
                } else {
                    format!("{} · {}", entry.source.label(), entry.project_name())
                };
                let reserve = 96.0;
                let width = (ui.available_width() - reserve).max(60.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(width, 18.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            Label::new(
                                RichText::new(meta)
                                    .font(theme::mono(12.0))
                                    .color(theme::dim()),
                            )
                            .truncate(),
                        );
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(Label::new(
                        RichText::new(entry.trashed_short())
                            .font(theme::mono(11.0))
                            .color(theme::faint()),
                    ));
                });
            });
        })
        .response;

    if selected {
        let rect = response.rect;
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.left_top(), egui::vec2(2.0, rect.height())),
            0,
            theme::accent(),
        );
    }

    ui.painter().hline(
        response.rect.x_range(),
        response.rect.bottom(),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x23, 0x28, 0x31, 150)),
    );

    response.interact(Sense::click()).on_hover_text(format!(
        "{}\n{}",
        entry.source.label(),
        entry.id
    ))
}

/// Rebuilds messages from the plain transcript kept in a trash snapshot.
fn transcript_messages(text: &str) -> Vec<Message> {
    fn flush(out: &mut Vec<Message>, role: &mut Option<Role>, buffer: &mut String) {
        if let Some(role) = role.take() {
            let body = buffer.trim();
            if !body.is_empty() {
                out.push(Message {
                    role,
                    text: body.to_string(),
                });
            }
            buffer.clear();
        }
    }

    let mut out = Vec::new();
    let mut role = None;
    let mut buffer = String::new();

    for line in text.lines() {
        if let Some(marker) = line.strip_prefix("## ") {
            match marker.trim() {
                "USER" => {
                    flush(&mut out, &mut role, &mut buffer);
                    role = Some(Role::User);
                }
                "ASSISTANT" => {
                    flush(&mut out, &mut role, &mut buffer);
                    role = Some(Role::Assistant);
                }
                "SYSTEM" => {
                    flush(&mut out, &mut role, &mut buffer);
                    role = Some(Role::System);
                }
                "TOOL" => {
                    flush(&mut out, &mut role, &mut buffer);
                    role = Some(Role::Tool);
                }
                "CONVERSA" => {
                    flush(&mut out, &mut role, &mut buffer);
                    role = Some(Role::Other);
                }
                // Markdown headings inside a message are not turn markers.
                _ => {
                    buffer.push_str(line);
                    buffer.push('\n');
                }
            }
        } else if let Some(tool) = line.strip_prefix("[tool] ") {
            flush(&mut out, &mut role, &mut buffer);
            if !tool.trim().is_empty() {
                out.push(Message {
                    role: Role::Tool,
                    text: tool.trim().to_string(),
                });
            }
        } else {
            buffer.push_str(line);
            buffer.push('\n');
        }
    }
    flush(&mut out, &mut role, &mut buffer);
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Period {
    Any,
    Today,
    Week,
    Month,
    Older,
}

impl Period {
    const ALL: [Period; 5] = [
        Period::Any,
        Period::Today,
        Period::Week,
        Period::Month,
        Period::Older,
    ];

    fn label(self) -> &'static str {
        match self {
            Period::Any => "Tudo",
            Period::Today => "Hoje",
            Period::Week => "7 dias",
            Period::Month => "30 dias",
            Period::Older => "Mais antigas",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Period::Any => "any",
            Period::Today => "today",
            Period::Week => "week",
            Period::Month => "month",
            Period::Older => "older",
        }
    }

    fn from_key(key: &str) -> Period {
        match key {
            "today" => Period::Today,
            "week" => Period::Week,
            "month" => Period::Month,
            "older" => Period::Older,
            _ => Period::Any,
        }
    }

    /// `updated` em milissegundos; "Hoje" segue o dia do calendário local.
    fn contains(self, updated: i64, now: chrono::DateTime<chrono::Local>) -> bool {
        let day = chrono::Duration::days(1);
        let age = now.timestamp_millis() - updated;
        match self {
            Period::Any => true,
            Period::Today => chrono::DateTime::from_timestamp_millis(updated)
                .map(|t| t.with_timezone(&chrono::Local).date_naive() == now.date_naive())
                .unwrap_or(false),
            Period::Week => age <= (day * 7).num_milliseconds(),
            Period::Month => age <= (day * 30).num_milliseconds(),
            Period::Older => age > (day * 30).num_milliseconds(),
        }
    }
}

/// Título, projeto, id ou o texto da conversa (já em minúsculas).
fn matches_query(session: &Session, needle: &str, text: Option<&String>) -> bool {
    session.title.to_lowercase().contains(needle)
        || session.project.to_lowercase().contains(needle)
        || session.id.to_lowercase().contains(needle)
        || text.is_some_and(|text| text.contains(needle))
}

fn period_chip(ui: &mut Ui, label: &str, active: bool) -> Response {
    let (text, fill, stroke) = if active {
        (theme::accent(), theme::accent_soft(), Stroke::NONE)
    } else {
        (
            theme::dim(),
            Color32::TRANSPARENT,
            Stroke::new(1.0, theme::hairline()),
        )
    };
    ui.add(
        Button::new(RichText::new(label).font(theme::ui(12.0)).color(text))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(20)
            .min_size(egui::vec2(0.0, 25.0)),
    )
}

fn chip(ui: &mut Ui, source: Source, active: bool) -> Response {
    let color = theme::source_color(source);
    let text_color = if active { color } else { theme::faint() };
    let fill = if active {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 24)
    } else {
        Color32::TRANSPARENT
    };
    ui.add(
        Button::new(
            RichText::new(source.label())
                .font(theme::ui(12.0))
                .color(text_color),
        )
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(20)
        .min_size(egui::vec2(0.0, 25.0)),
    )
}

fn session_row(
    ui: &mut Ui,
    session: &Session,
    selected: bool,
    hovered: bool,
    check: Option<bool>,
) -> (Response, RowAction) {
    let highlighted = selected || check == Some(true);
    let fill = if highlighted {
        theme::raised()
    } else if hovered {
        theme::hover()
    } else {
        Color32::TRANSPARENT
    };
    let mut trash_rect: Option<egui::Rect> = None;

    let response = Frame::new()
        .fill(fill)
        .inner_margin(Margin {
            left: 22,
            right: 22,
            top: 13,
            bottom: 13,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let text_width = (ui.available_width() - 32.0).max(80.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(text_width);
                    ui.horizontal(|ui| {
                        if let Some(checked) = check {
                            checkbox(ui, checked);
                        }
                        ui.add(
                            Label::new(
                                RichText::new(session.title_or_id())
                                    .font(theme::ui(15.0))
                                    .color(theme::text()),
                            )
                            .truncate(),
                        );
                    });
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(7.0, 7.0), Sense::hover());
                        ui.painter().circle_filled(
                            rect.center(),
                            3.0,
                            theme::source_color(session.source),
                        );
                        let reserve = 88.0;
                        let width = (ui.available_width() - reserve).max(60.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(width, 18.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.add(
                                    Label::new(
                                        RichText::new(session.project_name())
                                            .font(theme::mono(12.5))
                                            .color(theme::dim()),
                                    )
                                    .truncate(),
                                );
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add(Label::new(
                                RichText::new(session.updated_short())
                                    .font(theme::mono(11.0))
                                    .color(theme::faint()),
                            ));
                        });
                    });
                });

                if check.is_none() {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::hover());
                    let over = ui.rect_contains_pointer(rect);
                    if over {
                        ui.painter().rect_filled(rect, 5.0, theme::hover());
                    }
                    let color = if over {
                        theme::danger()
                    } else {
                        Color32::from_rgba_unmultiplied(
                            theme::danger().r(),
                            theme::danger().g(),
                            theme::danger().b(),
                            150,
                        )
                    };
                    trash_glyph(ui, rect, color);
                    trash_rect = Some(rect);
                }
            });
        })
        .response;

    if highlighted {
        let rect = response.rect;
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.left_top(), egui::vec2(2.0, rect.height())),
            0,
            theme::accent(),
        );
    }

    ui.painter().hline(
        response.rect.x_range(),
        response.rect.bottom(),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x23, 0x28, 0x31, 150)),
    );

    let response = response.interact(Sense::click()).on_hover_text(format!(
        "{}\n{}",
        session.source.label(),
        session.updated_str()
    ));

    let action = if response.clicked() {
        match trash_rect {
            Some(rect)
                if response
                    .hover_pos()
                    .is_some_and(|p| rect.expand(2.0).contains(p)) =>
            {
                RowAction::Trash
            }
            _ => RowAction::Open,
        }
    } else {
        RowAction::None
    };

    (response, action)
}

/// Logo: quadrado arredondado na cor de destaque com um balão de conversa.
fn brand_mark(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 9.0, theme::accent());
    let bubble =
        egui::Rect::from_center_size(rect.center() - egui::vec2(0.0, 1.5), egui::vec2(16.0, 11.0));
    painter.rect_filled(bubble, 4.0, theme::panel());
    let tail = vec![
        egui::pos2(bubble.left() + 3.5, bubble.bottom() - 1.0),
        egui::pos2(bubble.left() + 8.5, bubble.bottom() - 1.0),
        egui::pos2(bubble.left() + 3.0, bubble.bottom() + 4.0),
    ];
    painter.add(egui::Shape::convex_polygon(
        tail,
        theme::panel(),
        Stroke::NONE,
    ));
    for dx in [-4.0, 0.0, 4.0] {
        painter.circle_filled(bubble.center() + egui::vec2(dx, 0.0), 1.3, theme::accent());
    }
}

/// Etiqueta arredondada com texto pequeno, na altura do texto.
fn pill(ui: &mut Ui, text: &str, color: Color32, fill: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), theme::ui(11.5), color);
    let size = galley.size() + egui::vec2(20.0, 9.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, rect.height() / 2.0, fill);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
}

/// Controle segmentado Sistema / Claro / Escuro, só com ícones e um destaque
/// que desliza até a opção ativa.
fn theme_switch(ui: &mut Ui, preference: &mut egui::ThemePreference) -> bool {
    use egui::ThemePreference as T;
    const OPTIONS: [(T, &str); 3] = [
        (T::System, "Seguir o sistema"),
        (T::Light, "Tema claro"),
        (T::Dark, "Tema escuro"),
    ];
    let seg = egui::vec2(32.0, 26.0);
    let pad = 3.0;
    let size = egui::vec2(seg.x * 3.0 + pad * 2.0, seg.y + pad * 2.0);
    let (outer, _) = ui.allocate_exact_size(size, Sense::hover());

    let painter = ui.painter();
    painter.rect(
        outer,
        10.0,
        theme::raised(),
        Stroke::new(1.0, theme::hairline()),
        StrokeKind::Inside,
    );

    let index = OPTIONS
        .iter()
        .position(|(v, _)| v == preference)
        .unwrap_or(0) as f32;
    let x = ui
        .ctx()
        .animate_value_with_time(egui::Id::unique("theme-switch"), index, 0.15);
    let slot =
        |i: f32| egui::Rect::from_min_size(outer.min + egui::vec2(pad + seg.x * i, pad), seg);
    ui.painter().rect_filled(slot(x), 7.0, theme::accent_soft());

    let mut changed = false;
    for (i, (value, hint)) in OPTIONS.into_iter().enumerate() {
        let rect = slot(i as f32);
        let response = ui
            .interact(rect, ui.scope_id().with(("theme", i)), Sense::click())
            .on_hover_text(hint);
        let active = *preference == value;
        let color = if active {
            theme::accent()
        } else if response.hovered() {
            theme::text()
        } else {
            theme::faint()
        };
        // Fundo real atrás do ícone, para o recorte da lua não aparecer.
        let behind = if active {
            theme::raised().blend(theme::accent_soft())
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect.shrink(1.0), 7.0, theme::hover());
            theme::hover()
        } else {
            theme::raised()
        };
        theme_icon(ui.painter(), rect.center(), value, color, behind);
        if response.clicked() && !active {
            *preference = value;
            changed = true;
        }
    }
    changed
}

fn theme_icon(
    painter: &egui::Painter,
    c: egui::Pos2,
    kind: egui::ThemePreference,
    color: Color32,
    behind: Color32,
) {
    use egui::{pos2, vec2};
    let stroke = Stroke::new(1.5, color);
    match kind {
        egui::ThemePreference::System => {
            let screen = egui::Rect::from_center_size(c - vec2(0.0, 1.5), vec2(14.0, 9.5));
            painter.rect_stroke(screen, 2.0, stroke, StrokeKind::Middle);
            painter.line_segment(
                [pos2(c.x - 3.5, c.y + 6.0), pos2(c.x + 3.5, c.y + 6.0)],
                stroke,
            );
            painter.line_segment([pos2(c.x, c.y + 3.5), pos2(c.x, c.y + 6.0)], stroke);
        }
        egui::ThemePreference::Light => {
            painter.circle_stroke(c, 3.3, stroke);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let d = vec2(a.cos(), a.sin());
                painter.line_segment([c + d * 5.6, c + d * 7.4], stroke);
            }
        }
        egui::ThemePreference::Dark => {
            // Lua crescente: disco cheio menos um disco deslocado na cor de fundo.
            painter.circle_filled(c, 6.0, color);
            painter.circle_filled(c + vec2(3.2, -2.6), 5.0, behind);
        }
    }
}

fn help_button(ui: &mut Ui) -> Response {
    round_button(ui, "?", theme::display(15.0)).on_hover_text("Ajuda e atalhos (F1)")
}

/// Botão redondo de 32 px com um único glifo, usado no cabeçalho.
fn round_button(ui: &mut Ui, glyph: &str, font: egui::FontId) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
    let hovered = response.hovered();
    ui.painter().circle(
        rect.center(),
        14.0,
        if hovered {
            theme::hover()
        } else {
            theme::raised()
        },
        Stroke::new(1.0, theme::hairline()),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph,
        font,
        if hovered { theme::text() } else { theme::dim() },
    );
    response
}

fn section_title(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .font(theme::ui(11.0))
            .color(theme::faint()),
    );
    ui.add_space(6.0);
}

fn keycap(ui: &mut Ui, key: &str) {
    let galley = ui
        .painter()
        .layout_no_wrap(key.to_string(), theme::mono(11.5), theme::text());
    let size = egui::vec2(galley.size().x + 12.0, 22.0).max(egui::vec2(22.0, 22.0));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        rect,
        5.0,
        theme::bg(),
        Stroke::new(1.0, theme::hairline()),
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, theme::text());
}

fn group_header(ui: &mut Ui, label: &str, first: bool) {
    ui.add_space(if first { 8.0 } else { 14.0 });
    ui.horizontal(|ui| {
        ui.add_space(22.0);
        ui.label(
            RichText::new(label.to_uppercase())
                .font(theme::ui(10.5))
                .color(theme::faint()),
        );
    });
    ui.add_space(2.0);
}

/// Grava a conversa em Markdown na pasta Downloads (ou na home, se não houver).
fn save_markdown(session: &Session, markdown: &str) -> anyhow::Result<std::path::PathBuf> {
    let dirs =
        directories::UserDirs::new().ok_or_else(|| anyhow::anyhow!("home não encontrada"))?;
    let dir = dirs
        .download_dir()
        .map(|d| d.to_path_buf())
        .unwrap_or_else(|| dirs.home_dir().to_path_buf());
    let slug: String = session
        .title_or_id()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .take(8)
        .collect::<Vec<_>>()
        .join("-");
    let name = if slug.is_empty() {
        session.id.clone()
    } else {
        slug
    };
    let mut path = dir.join(format!("chathist-{name}.md"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("chathist-{name}-{n}.md"));
        n += 1;
    }
    std::fs::write(&path, markdown)?;
    Ok(path)
}

fn trash_button(ui: &mut Ui) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(30.0, 24.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 6.0, theme::hover());
    }
    trash_glyph(ui, rect, theme::danger());
    response
}

fn trash_glyph(ui: &Ui, rect: egui::Rect, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let center = rect.center();
    let top = center.y - 4.5;
    let bottom = center.y + 6.5;

    ui.painter().line_segment(
        [
            egui::pos2(center.x - 6.0, top),
            egui::pos2(center.x + 6.0, top),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 2.5, top - 2.0),
            egui::pos2(center.x + 2.5, top - 2.0),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 4.8, top + 1.5),
            egui::pos2(center.x - 3.8, bottom),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x + 4.8, top + 1.5),
            egui::pos2(center.x + 3.8, bottom),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 3.8, bottom),
            egui::pos2(center.x + 3.8, bottom),
        ],
        stroke,
    );
    for offset in [-1.7, 1.7] {
        ui.painter().line_segment(
            [
                egui::pos2(center.x + offset, top + 3.0),
                egui::pos2(center.x + offset * 0.75, bottom - 1.5),
            ],
            stroke,
        );
    }
}

fn checkbox(ui: &mut Ui, checked: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
    let stroke_color = if checked {
        theme::accent()
    } else {
        theme::faint()
    };
    ui.painter().rect(
        rect,
        3.0,
        if checked {
            theme::accent()
        } else {
            Color32::TRANSPARENT
        },
        Stroke::new(1.0, stroke_color),
        StrokeKind::Inside,
    );
    if checked {
        let center = rect.center();
        ui.painter().add(egui::Shape::line(
            vec![
                egui::pos2(rect.left() + 3.5, center.y),
                egui::pos2(center.x - 1.0, rect.bottom() - 3.5),
                egui::pos2(rect.right() - 3.0, rect.top() + 3.5),
            ],
            Stroke::new(1.6, theme::bg()),
        ));
    }
}

fn reopen_row(ui: &mut Ui, session: &Session, status: &mut String) {
    let Some(command) = session.reopen_command() else {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("reabrir")
                    .font(theme::ui(11.5))
                    .color(theme::faint()),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("sem comando — abra o app e use o histórico")
                    .font(theme::ui(11.5))
                    .color(theme::faint()),
            );
        });
        return;
    };

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("reabrir")
                .font(theme::ui(11.5))
                .color(theme::faint()),
        );
        ui.add_space(4.0);

        let reserved = 80.0;
        let width = (ui.available_width() - reserved).max(120.0);
        let command_response = ui
            .allocate_ui_with_layout(
                egui::vec2(width, 26.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    Frame::new()
                        .fill(theme::panel())
                        .stroke(Stroke::new(1.0, theme::hairline()))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(9, 5))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(
                                Label::new(
                                    RichText::new(&command)
                                        .font(theme::mono(11.0))
                                        .color(theme::dim()),
                                )
                                .truncate(),
                            );
                        });
                },
            )
            .response
            .interact(Sense::click())
            .on_hover_text("Clique para copiar");

        if command_response.clicked() {
            ui.ctx().copy_text(command.clone());
            *status = "Comando copiado".to_string();
        }

        let copy = Button::new(
            RichText::new("Copiar")
                .font(theme::ui(11.5))
                .color(theme::dim()),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0, theme::hairline()))
        .corner_radius(6)
        .min_size(egui::vec2(0.0, 26.0));
        if ui.add(copy).clicked() {
            ui.ctx().copy_text(command);
            *status = "Comando copiado".to_string();
        }
    });
}

fn empty_detail(ui: &mut Ui) {
    let rect = ui.max_rect();
    let center = rect.center();
    ui.painter().text(
        egui::pos2(center.x, center.y - 18.0),
        egui::Align2::CENTER_CENTER,
        "Escolha uma conversa",
        theme::display(24.0),
        theme::dim(),
    );
    ui.painter().text(
        egui::pos2(center.x, center.y + 16.0),
        egui::Align2::CENTER_CENTER,
        "OpenCode, Claude Code, Codex, Goose e Antigravity, num só lugar.",
        theme::ui(13.5),
        theme::faint(),
    );
}

/// `needle` em minúsculas destaca os trechos encontrados; com `scroll_first`
/// a área rola até a primeira mensagem que tem um deles.
fn transcript_ui(ui: &mut Ui, messages: &[Message], needle: &str, scroll_first: &mut bool) {
    if messages.is_empty() {
        ui.label(
            RichText::new("Sem texto recuperável nesta conversa.")
                .font(theme::ui(13.0))
                .color(theme::faint()),
        );
        return;
    }

    let mut previous: Option<Role> = None;

    for message in messages {
        if message.role == Role::Tool {
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("⚙ {}", message.text))
                    .font(theme::mono(11.5))
                    .color(theme::faint()),
            );
            previous = None;
            continue;
        }

        let repeated = previous == Some(message.role);
        ui.add_space(if repeated { 8.0 } else { 18.0 });
        if !repeated {
            ui.label(
                RichText::new(message.role.label())
                    .font(theme::ui(11.5))
                    .color(theme::role_color(message.role)),
            );
            ui.add_space(4.0);
        }

        if message.role == Role::User {
            Frame::new()
                .fill(theme::raised())
                .corner_radius(10)
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let response = ui.add(
                        Label::new(body_job(&message.text, 15.0, theme::text(), needle)).wrap(),
                    );
                    scroll_if_match(&response, &message.text, needle, scroll_first);
                });
        } else {
            let color = if message.role == Role::System {
                theme::dim()
            } else {
                theme::text()
            };
            let response = ui.add(Label::new(body_job(&message.text, 15.0, color, needle)).wrap());
            scroll_if_match(&response, &message.text, needle, scroll_first);
        }
        previous = Some(message.role);
    }
}

fn scroll_if_match(response: &Response, text: &str, needle: &str, scroll_first: &mut bool) {
    if *scroll_first && !match_ranges(text, needle).is_empty() {
        response.scroll_to_me(Some(Align::Center));
        *scroll_first = false;
    }
}

/// Trechos de `text` que casam com `needle` (já em minúsculas), sem diferenciar
/// maiúsculas. Se a conversão mudar o tamanho do texto, não destaca nada.
fn match_ranges(text: &str, needle: &str) -> Vec<std::ops::Range<usize>> {
    if needle.is_empty() {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    if lower.len() != text.len() {
        return Vec::new();
    }
    lower
        .match_indices(needle)
        .map(|(start, found)| start..start + found.len())
        .filter(|r| text.is_char_boundary(r.start) && text.is_char_boundary(r.end))
        .collect()
}

fn body_job(text: &str, size: f32, color: Color32, needle: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let format = egui::TextFormat {
        font_id: theme::ui(size),
        color,
        line_height: Some(size * 1.6),
        ..Default::default()
    };
    let highlight = egui::TextFormat {
        color: theme::text(),
        background: Color32::from_rgba_unmultiplied(0xf5, 0xc2, 0x42, 90),
        ..format.clone()
    };
    let mut at = 0;
    for range in match_ranges(text, needle) {
        job.append(&text[at..range.start], 0.0, format.clone());
        job.append(&text[range.clone()], 0.0, highlight.clone());
        at = range.end;
    }
    job.append(&text[at..], 0.0, format);
    job
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::transcript;

    #[test]
    fn finds_matches_ignoring_case() {
        assert_eq!(
            match_ranges("Erro no Parser, outro erro", "erro"),
            vec![0..4, 22..26]
        );
        assert!(match_ranges("abc", "").is_empty());
        assert_eq!(match_ranges("Ação ação", "ação"), vec![0..6, 7..13]);
    }

    #[test]
    fn parses_transcript_snapshot() {
        let messages = vec![
            Message {
                role: Role::User,
                text: "oi".into(),
            },
            Message {
                role: Role::Tool,
                text: "shell".into(),
            },
            Message {
                role: Role::Assistant,
                text: "olá\n\n## detalhe".into(),
            },
        ];
        let parsed = transcript_messages(&transcript(&messages));
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[2].role, Role::Assistant);
        assert!(parsed[2].text.contains("## detalhe"));
    }

    #[test]
    fn query_matches_metadata_and_transcript() {
        let session = Session {
            source: Source::Claude,
            id: "abc-123".to_string(),
            title: "Corrigir o parser".to_string(),
            project: "/home/eu/dev/chathist".to_string(),
            updated: 0,
            preview: String::new(),
        };
        assert!(matches_query(&session, "parser", None));
        assert!(matches_query(&session, "chathist", None));
        assert!(matches_query(&session, "abc", None));
        assert!(!matches_query(&session, "borboleta", None));

        let text = "discutimos o bug do sqlite na sessão".to_string();
        assert!(matches_query(&session, "sqlite", Some(&text)));
        assert!(!matches_query(&session, "sqlite", None));
    }
}
