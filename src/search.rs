//! Casamento da busca com metadados e transcrição.

use crate::model::{Message, Role, Session};

/// Título, projeto, id ou o texto da conversa (já em minúsculas).
pub(crate) fn matches_query(session: &Session, needle: &str, text: Option<&String>) -> bool {
    session.title.to_lowercase().contains(needle)
        || session.project.to_lowercase().contains(needle)
        || session.id.to_lowercase().contains(needle)
        || text.is_some_and(|text| text.contains(needle))
}

/// Trechos de `text` que casam com `needle` (já em minúsculas), sem diferenciar
/// maiúsculas. Se a conversão mudar o tamanho do texto, não destaca nada.
pub(crate) fn match_ranges(text: &str, needle: &str) -> Vec<std::ops::Range<usize>> {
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

/// Rebuilds messages from the plain transcript kept in a trash snapshot.
pub(crate) fn transcript_messages(text: &str) -> Vec<Message> {
    pub(crate) fn flush(out: &mut Vec<Message>, role: &mut Option<Role>, buffer: &mut String) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Message, Role, Session, Source, transcript};
    use crate::ui::list::row_meta;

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
            model: "claude-opus-5-5".to_string(),
        };
        assert_eq!(row_meta(&session, Some(42)), "42 msgs · opus-5-5");
        assert_eq!(row_meta(&session, None), "opus-5-5");
        assert!(matches_query(&session, "parser", None));
        assert!(matches_query(&session, "chathist", None));
        assert!(matches_query(&session, "abc", None));
        assert!(!matches_query(&session, "borboleta", None));

        let text = "discutimos o bug do sqlite na sessão".to_string();
        assert!(matches_query(&session, "sqlite", Some(&text)));
        assert!(!matches_query(&session, "sqlite", None));
    }
}
