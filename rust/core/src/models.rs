//! Közös adattípusok a felület és a hálózati réteg között.

use serde_json::Value;

/// Egy beszélgetés a listához.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub directory: String,
    pub updated_at: i64,
    pub running: bool,
    /// A beszélgetés engedélyszabálya mindent enged (nincs külön engedélykérés).
    pub allow_all: bool,
    /// A gépen beállított ügynök és modell; új beszélgetésnél ezt adjuk át.
    pub agent: String,
    pub model_provider: String,
    pub model_id: String,
    /// A projekt azonosítója a gépen.
    pub project_id: String,
}

/// Egy eszközhívás összefoglalója a chatben.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolRow {
    pub name: String,
    pub status: String,
    pub detail: String,
}

impl ToolRow {
    pub fn is_running(&self) -> bool {
        self.status == "running" || self.status == "streaming"
    }

    pub fn is_error(&self) -> bool {
        self.status == "error"
    }
}

/// A chatben megjelenő sorok.
#[derive(Clone, Debug, PartialEq)]
pub enum ChatRow {
    User {
        key: String,
        text: String,
    },
    Assistant {
        key: String,
        texts: Vec<String>,
        tools: Vec<ToolRow>,
    },
    Notice {
        key: String,
        text: String,
        is_error: bool,
    },
    /// A válaszra váró, animált sor a lista alján.
    Typing,
}

impl ChatRow {
    pub fn key(&self) -> &str {
        match self {
            ChatRow::User { key, .. } => key,
            ChatRow::Assistant { key, .. } => key,
            ChatRow::Notice { key, .. } => key,
            ChatRow::Typing => "typing",
        }
    }
}

/// Élő esemény a szolgáltatástól.
#[derive(Clone, Debug)]
pub struct ServerEvent {
    pub event_type: String,
    pub session_id: String,
    pub directory: String,
    /// Az esemény adattartalma (pl. szövegdelta, üzenetazonosító).
    pub data: Option<Value>,
}

/// Egy oldal üzenet a beszélgetésből, idősorrendben.
#[derive(Clone, Debug, Default)]
pub struct MessagesPage {
    pub messages: Vec<Value>,
    pub older_cursor: Option<String>,
}

/// Hiba a szolgáltatással való kommunikációban.
#[derive(Clone, Debug, Default)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
}

impl ApiError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ApiError {}
