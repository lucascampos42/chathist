pub mod antigravity;
pub mod claude;
pub mod codex;
pub mod goose;
pub mod opencode;

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::model::{Message, Session, transcript};

pub struct Listing {
    pub sessions: Vec<Session>,
    pub warnings: Vec<String>,
}

pub fn list_all() -> Listing {
    let mut sessions = Vec::new();
    let mut warnings = Vec::new();

    for (name, result) in [
        ("OpenCode", opencode::list()),
        ("Claude Code", claude::list()),
        ("Codex", codex::list()),
        ("Goose", goose::list()),
        ("Antigravity", antigravity::list()),
    ] {
        match result {
            Ok(mut found) => sessions.append(&mut found),
            Err(err) => warnings.push(format!("{name}: {err:#}")),
        }
    }

    sessions.sort_by(|a, b| b.updated.cmp(&a.updated));
    Listing { sessions, warnings }
}

pub fn detail(session: &Session) -> Result<Vec<Message>> {
    match session.source {
        crate::model::Source::OpenCode => opencode::detail(session),
        crate::model::Source::Claude => claude::detail(session),
        crate::model::Source::Codex => codex::detail(session),
        crate::model::Source::Goose => goose::detail(session),
        crate::model::Source::Antigravity | crate::model::Source::AntigravityIde => {
            antigravity::detail(session)
        }
    }
}

pub fn detail_text(session: &Session) -> Result<String> {
    Ok(transcript(&detail(session)?))
}

pub fn trash(session: &Session) -> Result<PathBuf> {
    match session.source {
        crate::model::Source::OpenCode => opencode::trash(session),
        crate::model::Source::Claude => claude::trash(session),
        crate::model::Source::Codex => codex::trash(session),
        crate::model::Source::Goose => goose::trash(session),
        crate::model::Source::Antigravity | crate::model::Source::AntigravityIde => {
            antigravity::trash(session)
        }
    }
}

pub fn trash_root() -> Result<PathBuf> {
    let base = directories::BaseDirs::new().context("diretório home não encontrado")?;
    Ok(base.data_dir().join("chathist").join("trash"))
}

/// Writes a self-contained JSON snapshot (metadata + full transcript) so a
/// deletion is recoverable by hand even when the original store is gone.
pub fn export_snapshot(session: &Session, transcript: &str) -> Result<PathBuf> {
    let dir = trash_root()?.join(session.source.key());
    std::fs::create_dir_all(&dir).with_context(|| format!("criar {}", dir.display()))?;

    let path = dir.join(format!("{}.json", safe_name(&session.id)));
    let payload = serde_json::json!({
        "app": "chathist",
        "format": 1,
        "source": session.source.key(),
        "id": session.id,
        "title": session.title,
        "project": session.project,
        "updated": session.updated,
        "trashed_at": chrono::Utc::now().to_rfc3339(),
        "transcript": transcript,
    });
    std::fs::write(&path, serde_json::to_vec_pretty(&payload)?)
        .with_context(|| format!("escrever {}", path.display()))?;
    Ok(path)
}

pub fn safe_name(id: &str) -> String {
    let name: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() {
        "session".to_string()
    } else {
        name
    }
}
