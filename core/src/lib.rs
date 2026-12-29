//! Everything Later does apart from its windows: reading conversations, keeping items and asking a model.
pub mod agents;
pub mod config;
pub mod conversations;
pub mod dates;
pub mod engines;
pub mod handoff;
pub mod items;
pub mod later;
pub mod link;
pub mod sent;
pub mod system;
pub mod text;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
