use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value;

use super::{export_snapshot, safe_name};
use crate::model::{Session, Source};

fn root() -> Result<PathBuf> {
    let base = directories::BaseDirs::new().context("diretório home não encontrado")?;
    Ok(base.home_dir().join(".claude").join("projects"))
}

pub fn list() -> Result<Vec<Session>> {
    let root = root()?;
    if !root.exists() {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();
    for project in std::fs::read_dir(&root)? {
        let project = project?;
        if !project.file_type()?.is_dir() {
            continue;
        }
        let project_name = project_name(&project.path());
        for file in std::fs::read_dir(project.path())? {
            let file = file?;
            let path = file.path();
            if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|e| e.to_str()).map(str::to_string) else {
                continue;
            };
            let Ok(meta) = file.metadata() else { continue };
            let updated = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);

            let preview = first_user_text(&path).unwrap_or_default();
            out.push(Session {
                source: Source::Claude,
                title: if preview.is_empty() { id.clone() } else { preview.clone() },
                id,
                project: project_name.clone(),
                updated,
                size: meta.len(),
                preview,
            });
        }
    }
    Ok(out)
}

pub fn detail(session: &Session) -> Result<String> {
    let path = find_file(&session)?;
    let file = std::fs::File::open(&path).with_context(|| format!("abrir {}", path.display()))?;
    let reader = BufReader::new(file);

    let mut out = String::new();
    let mut last_role = String::new();

    for line in reader.lines() {
        let Ok(line) = line else { continue };
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let role = value.get("type").and_then(|t| t.as_str()).unwrap_or("");
        if role != "user" && role != "assistant" {
            continue;
        }
        let Some(text) = message_text(&value) else {
            continue;
        };
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if last_role != role {
            out.push_str(&format!("\n## {}\n", role.to_uppercase()));
            last_role = role.to_string();
        }
        out.push_str(text);
        out.push_str("\n");
    }
    Ok(out)
}

pub fn trash(session: &Session) -> Result<PathBuf> {
    let source = find_file(session)?;
    let transcript = detail(session).unwrap_or_default();
    let snapshot = export_snapshot(session, &transcript)?;

    let dir = super::trash_root()?.join(Source::Claude.key());
    std::fs::create_dir_all(&dir)?;
    let target = dir.join(format!("{}.jsonl", safe_name(&session.id)));

    if std::fs::rename(&source, &target).is_err() {
        std::fs::copy(&source, &target)?;
        std::fs::remove_file(&source)?;
    }

    Ok(snapshot)
}

fn find_file(session: &Session) -> Result<PathBuf> {
    let root = root()?;
    for project in std::fs::read_dir(&root)? {
        let project = project?;
        if !project.file_type()?.is_dir() {
            continue;
        }
        let candidate = project.path().join(format!("{}.jsonl", session.id));
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    anyhow::bail!("arquivo da sessão não encontrado")
}

fn project_name(dir: &Path) -> String {
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .trim_start_matches('-');
    let path = format!("/{}", name.replace('-', "/"));
    path
}

fn first_user_text(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let reader = BufReader::new(file);

    for line in reader.lines().take(400) {
        let Ok(line) = line else { continue };
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if value.get("type").and_then(|t| t.as_str()) != Some("user") {
            continue;
        }
        let Some(text) = message_text(&value) else {
            continue;
        };
        let text = text.trim();
        if text.is_empty() || text.starts_with('<') {
            continue;
        }
        return Some(truncate(text, 120));
    }
    None
}

fn message_text(value: &Value) -> Option<String> {
    let content = value.get("message")?.get("content")?;
    if let Some(text) = content.as_str() {
        return Some(text.to_string());
    }
    let blocks = content.as_array()?;
    let mut out = String::new();
    for block in blocks {
        if block.get("type").and_then(|t| t.as_str()) == Some("text") {
            if let Some(text) = block.get("text").and_then(|t| t.as_str()) {
                out.push_str(text);
                out.push('\n');
            }
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

fn truncate(text: &str, max: usize) -> String {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= max {
        clean
    } else {
        let mut out: String = clean.chars().take(max).collect();
        out.push('…');
        out
    }
}
