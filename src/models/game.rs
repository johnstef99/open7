use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

use crate::models::User;

/// A finished game, kept for the rankings.
#[model]
pub struct Game {
    pub id: u64,
    pub room_code: String,
    pub mode: String,
    pub target_score: i32,
    pub variant_rules: serde_json::Value,
    pub winner_id: Option<u64>,
    /// Whether the game counts toward the rankings: only games with at least two people do.
    #[default]
    pub ranked: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub results: HasMany<GameResult>,
}

#[model]
pub struct GameResult {
    pub id: u64,
    pub game_id: u64,
    pub user_id: u64,
    pub final_score: i32,
    pub placement: i32,
    pub won: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub game: BelongsTo<Game>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
