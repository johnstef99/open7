//! The Open 7 rules engine. It knows nothing about HTTP, the database, or broadcasting.

pub mod bots;
pub mod cards;
pub mod config;
pub mod engine;
pub mod events;
mod resolution;
pub mod rng;
mod rounds;
pub mod scoring;
pub mod state;
pub mod view;

pub use cards::{CardId, Category, Deck, RuleId};
pub use config::{GameConfig, LobbyOptions, Mode, VariantRules};
pub use engine::{Command, Engine, IllegalCommand, Outcome};
pub use events::{GameEvent, Open7Reward};
pub use resolution::valid_targets;
pub use state::{GameState, Pending, Phase, Player, PlayerId, TurnStatus};
pub use view::{LegalMoves, Snapshot, legal_moves};
