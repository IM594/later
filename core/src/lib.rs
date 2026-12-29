//! Everything Later does apart from its windows: reading conversations, keeping items and asking a model.
pub mod agents;
pub mod ask;
pub mod collect;
pub mod config;
pub mod conversations;
pub mod dates;
pub mod doubao;
pub mod engines;
pub mod handoff;
pub mod items;
pub mod judge;
pub mod later;
pub mod link;
pub mod sent;
pub mod system;
pub mod tell;
pub mod text;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
