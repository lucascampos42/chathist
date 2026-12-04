use std::path::PathBuf;

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};

use super::export_snapshot;
use crate::model::{Session, Source};

fn db_path() -> Result<PathBuf> {
    let base = directories::BaseDirs::new().context("diretório home não encontrado")?;
    Ok(base.data_dir().join("opencode").join("opencode.db"))
}

fn open_read_only() -> Result<Connection> {
    let path = db_path()?;
    Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("abrir {}", path.display()))
}

pub fn list() -> Result<Vec<Session>> {
    let conn = open_read_only()?;
    let mut stmt = conn.prepare(
        "SELECT id, COALESCE(title, ''), COALESCE(directory, ''),
                COALESCE(time_updated, time_created, 0)
           FROM session_v2
          ORDER BY time_updated DESC",
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(Session {
            source: Source::OpenCode,
            id: row.get(0)?,
            title: row.get(1)?,
            project: row.get(2)?,
            updated: row.get(3)?,
            size: 0,
            preview: String::new(),
        })
    })?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn detail(session: &Session) -> Result<String> {
    let conn = open_read_only()?;
    let mut stmt = conn.prepare(
        "SELECT m.type,
                COALESCE(json_extract(m.data, '$.text'), ''),
                p.type,
                COALESCE(json_extract(p.data, '$.text'), ''),
                COALESCE(json_extract(p.data, '$.name'), '')
           FROM session_message m
           LEFT JOIN session_part p ON p.message_id = m.id
          WHERE m.session_id = ?1
          ORDER BY m.seq, p.ordinal",
    )?;

    let mut rows = stmt.query([&session.id])?;
    let mut out = String::new();
    let mut last_role = String::new();

    while let Some(row) = rows.next()? {
        let role: String = row.get(0)?;
        let message_text: String = row.get(1)?;
        let part_type: Option<String> = row.get(2)?;
        let part_text: String = row.get(3)?;
        let tool_name: String = row.get(4)?;

        if !message_text.trim().is_empty() && role != "assistant" {
            if last_role != role {
                out.push_str(&format!("\n## {}\n", role.to_uppercase()));
                last_role = role.clone();
            }
            out.push_str(message_text.trim());
            out.push_str("\n");
            continue;
        }

        match part_type.as_deref() {
            Some("text") if !part_text.trim().is_empty() => {
                if last_role != role {
                    out.push_str(&format!("\n## {}\n", role.to_uppercase()));
                    last_role = role.clone();
                }
                out.push_str(part_text.trim());
                out.push_str("\n");
            }
            Some("tool") => {
                out.push_str(&format!("\n[tool] {tool_name}\n"));
                last_role.clear();
            }
            _ => {}
        }
    }

    Ok(out)
}

pub fn trash(session: &Session) -> Result<PathBuf> {
    let transcript = detail(session).unwrap_or_default();
    let snapshot = export_snapshot(session, &transcript)?;

    let conn = Connection::open(db_path()?)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM session_part WHERE session_id = ?1", [&session.id])?;
    tx.execute("DELETE FROM session_message WHERE session_id = ?1", [&session.id])?;
    tx.execute("DELETE FROM session_v2 WHERE id = ?1", [&session.id])?;
    tx.commit()?;

    Ok(snapshot)
}
