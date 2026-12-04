mod model;
mod sources;

use eframe::egui;
use model::{Session, Source};

fn main() -> eframe::Result {
    if let Some(flag) = std::env::args().nth(1) {
        match flag.as_str() {
            "--list" => {
                let listing = sources::list_all();
                for s in &listing.sessions {
                    println!(
                        "{}\t{}\t{}\t{}",
                        s.source.key(),
                        s.updated_str(),
                        s.project,
                        s.title_or_id()
                    );
                }
                for warning in &listing.warnings {
                    eprintln!("aviso: {warning}");
                }
                return Ok(());
            }
            "--dump" => {
                let key = std::env::args().nth(2).unwrap_or_default();
                let listing = sources::list_all();
                match listing.sessions.iter().find(|s| s.key() == key) {
                    Some(session) => match sources::detail(session) {
                        Ok(text) => println!("{text}"),
                        Err(err) => eprintln!("erro: {err:#}"),
                    },
                    None => eprintln!("sessão não encontrada: {key}"),
                }
                return Ok(());
            }
            _ => {}
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 500.0])
            .with_title("chathist"),
        ..Default::default()
    };

    eframe::run_native(
        "chathist",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(App::new()))
        }),
    )
}

struct App {
    sessions: Vec<Session>,
    warnings: Vec<String>,
    filter: String,
    enabled: Vec<Source>,
    selected: Option<String>,
    detail_key: Option<String>,
    detail_text: String,
    status: String,
    confirm: Option<String>,
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            sessions: Vec::new(),
            warnings: Vec::new(),
            filter: String::new(),
            enabled: Source::ALL.to_vec(),
            selected: None,
            detail_key: None,
            detail_text: String::new(),
            status: String::new(),
            confirm: None,
        };
        app.reload();
        app
    }

    fn reload(&mut self) {
        let listing = sources::list_all();
        self.sessions = listing.sessions;
        self.warnings = listing.warnings;

        if let Some(key) = &self.selected {
            if !self.sessions.iter().any(|s| &s.key() == key) {
                self.selected = None;
                self.detail_key = None;
                self.detail_text.clear();
            }
        }
    }

    fn select(&mut self, session: &Session) {
        let key = session.key();
        self.selected = Some(key.clone());
        self.detail_text = match sources::detail(session) {
            Ok(text) => text,
            Err(err) => format!("Erro ao carregar: {err:#}"),
        };
        self.detail_key = Some(key);
    }

    fn filtered(&self) -> Vec<usize> {
        let needle = self.filter.trim().to_lowercase();
        self.sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| self.enabled.contains(&s.source))
            .filter(|(_, s)| {
                needle.is_empty()
                    || s.title.to_lowercase().contains(&needle)
                    || s.project.to_lowercase().contains(&needle)
                    || s.id.to_lowercase().contains(&needle)
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn trash_selected(&mut self, key: &str) {
        let Some(session) = self.sessions.iter().find(|s| s.key() == key).cloned() else {
            return;
        };
        self.status = match sources::trash(&session) {
            Ok(path) => format!("Movido para {}", path.display()),
            Err(err) => format!("Falha ao remover: {err:#}"),
        };
        self.selected = None;
        self.detail_key = None;
        self.detail_text.clear();
        self.reload();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("⟳ Recarregar").clicked() {
                    self.reload();
                }
                ui.separator();
                ui.label("Filtrar:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text("título, projeto ou id")
                        .desired_width(240.0),
                );
                ui.separator();
                for source in Source::ALL {
                    let mut on = self.enabled.contains(&source);
                    if ui.checkbox(&mut on, source.label()).changed() {
                        if on {
                            self.enabled.push(source);
                        } else {
                            self.enabled.retain(|s| *s != source);
                        }
                    }
                }
            });
            ui.add_space(4.0);
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let total = self.sessions.len();
                let visible = self.filtered().len();
                ui.label(format!("{visible}/{total} sessões"));
                if !self.status.is_empty() {
                    ui.separator();
                    ui.label(&self.status);
                }
            });
            if !self.warnings.is_empty() {
                egui::CollapsingHeader::new(format!("{} aviso(s)", self.warnings.len()))
                    .show(ui, |ui| {
                        for warning in &self.warnings {
                            ui.label(egui::RichText::new(warning).small().color(egui::Color32::YELLOW));
                        }
                    });
            }
            ui.add_space(2.0);
        });

        let filtered = self.filtered();
        let mut clicked: Option<usize> = None;

        egui::Panel::left("list")
            .resizable(true)
            .default_size(430.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for index in filtered {
                            let session = &self.sessions[index];
                            let selected = self.selected.as_deref() == Some(session.key().as_str());
                            let label = format!(
                                "{}\n{}  ·  {}",
                                session.title_or_id(),
                                session.source.label(),
                                session.updated_str()
                            );
                            if ui.selectable_label(selected, label).clicked() {
                                clicked = Some(index);
                            }
                        }
                    });
            });

        if let Some(index) = clicked {
            let session = self.sessions[index].clone();
            self.select(&session);
        }

        let selected_session = self
            .selected
            .as_ref()
            .and_then(|key| self.sessions.iter().find(|s| &s.key() == key).cloned());

        let mut request_trash = false;
        let mut request_reload_detail = false;

        egui::CentralPanel::default().show(ui, |ui| {
            let Some(session) = &selected_session else {
                ui.centered_and_justified(|ui| {
                    ui.label("Selecione uma sessão à esquerda.");
                });
                return;
            };

            ui.heading(session.title_or_id());
            ui.label(
                egui::RichText::new(format!(
                    "{}  ·  {}  ·  {}",
                    session.source.label(),
                    session.updated_str(),
                    session.id
                ))
                .small()
                .weak(),
            );
            if !session.project.is_empty() {
                ui.label(egui::RichText::new(&session.project).small().weak());
            }
            if session.size > 0 {
                ui.label(
                    egui::RichText::new(format!("{:.1} KB", session.size as f64 / 1024.0))
                        .small()
                        .weak(),
                );
            }

            ui.horizontal(|ui| {
                if ui.button("⟳ Recarregar transcrição").clicked() {
                    request_reload_detail = true;
                }
                if ui
                    .button(egui::RichText::new("🗑 Mover para a lixeira").color(egui::Color32::LIGHT_RED))
                    .clicked()
                {
                    request_trash = true;
                }
            });
            ui.separator();

            if self.detail_key.as_deref() != Some(session.key().as_str()) {
                ui.label("(selecione novamente para carregar)");
            } else {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&self.detail_text).monospace(),
                            )
                            .selectable(true),
                        );
                    });
            }
        });

        if request_reload_detail {
            if let Some(session) = &selected_session {
                self.select(session);
            }
        }

        if request_trash {
            self.confirm = self.selected.clone();
        }

        if let Some(key) = self.confirm.clone() {
            let title = self
                .sessions
                .iter()
                .find(|s| s.key() == key)
                .map(|s| s.title_or_id().to_string())
                .unwrap_or_default();

            egui::Window::new("Mover para a lixeira?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    ui.label(format!(
                        "A sessão será exportada como JSON em ~/.local/share/chathist/trash\n\
                         e removida do app original.\n\
                         Feche o app original antes de confirmar.\n\n{title}"
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancelar").clicked() {
                            self.confirm = None;
                        }
                        if ui
                            .button(egui::RichText::new("Mover").color(egui::Color32::LIGHT_RED))
                            .clicked()
                        {
                            self.confirm = None;
                            self.trash_selected(&key);
                        }
                    });
                });
        }
    }
}
