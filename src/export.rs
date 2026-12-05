//! Exportação de conversas para arquivo.

use crate::model::Session;

/// Grava a conversa em Markdown na pasta Downloads (ou na home, se não houver).
pub(crate) fn save_markdown(
    session: &Session,
    markdown: &str,
) -> anyhow::Result<std::path::PathBuf> {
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
