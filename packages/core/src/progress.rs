use serde::Serialize;
use std::sync::Arc;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Event {
    Stage { text: String },
    Progress { done: u64, total: u64 },
    Log { text: String },
    Game { line: String },
}

pub type Reporter = Arc<dyn Fn(Event) + Send + Sync>;

pub fn noop() -> Reporter { Arc::new(|_| {}) }
pub fn stage(r: &Reporter, text: impl Into<String>) { r(Event::Stage { text: text.into() }); }
pub fn log(r: &Reporter, text: impl Into<String>) { r(Event::Log { text: text.into() }); }
