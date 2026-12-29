//! Everything Later does apart from its windows: reading conversations, keeping items and asking a model.
pub mod agents;
pub mod conversations;
pub mod system;
pub mod text;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
