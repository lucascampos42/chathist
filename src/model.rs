use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    OpenCode,
    Claude,
    Antigravity,
    AntigravityIde,
}

impl Source {
    pub const ALL: [Source; 4] = [
        Source::OpenCode,
        Source::Claude,
        Source::Antigravity,
        Source::AntigravityIde,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Source::OpenCode => "OpenCode",
            Source::Claude => "Claude Code",
            Source::Antigravity => "Antigravity",
            Source::AntigravityIde => "Antigravity IDE",
        }
    }

    /// Stable key used for trash folders and the export manifest.
    pub fn key(self) -> &'static str {
        match self {
            Source::OpenCode => "opencode",
            Source::Claude => "claude",
            Source::Antigravity => "antigravity",
            Source::AntigravityIde => "antigravity-ide",
        }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Clone, Debug)]
pub struct Session {
    pub source: Source,
    pub id: String,
    pub title: String,
    pub project: String,
    /// Unix milliseconds, 0 when unknown.
    pub updated: i64,
    pub size: u64,
    /// Short text shown when the full transcript is no longer available.
    pub preview: String,
}

impl Session {
    pub fn key(&self) -> String {
        format!("{}/{}", self.source.key(), self.id)
    }

    pub fn updated_str(&self) -> String {
        chrono::DateTime::from_timestamp_millis(self.updated)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_else(|| "—".to_string())
    }

    pub fn title_or_id(&self) -> &str {
        if self.title.trim().is_empty() {
            &self.id
        } else {
            &self.title
        }
    }
}
