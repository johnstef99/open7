use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;

use crate::game::{GameEvent, GameState};
use crate::models::User;

#[model(route_key = "code")]
pub struct Room {
    pub id: u64,
    pub code: String,
    #[serde(skip)]
    pub state: Json<GameState>,
    #[default]
    pub version: i64,
    #[default]
    pub last_events: Json<Vec<GameEvent>>,
    #[default]
    pub waitlist: Json<Vec<u64>>,
    pub deadline_at: Option<Timestamp>,
    #[default]
    pub is_public: bool,
    /// When a quick match fills its empty seats with bots and starts on its own.
    pub starts_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Room {
    /// Whether the user is playing their own seat, rather than a bot playing it for them.
    pub fn seats(&self, user: &User) -> bool {
        self.state.is_seated_human(&user.id.to_string())
    }

    pub fn has_bot_playing_for(&self, user: &User) -> bool {
        self.state.player_is_bot(&user.id.to_string())
    }

    pub fn is_hosted_by(&self, user: &User) -> bool {
        self.state.host_player_id == user.id.to_string()
    }

    pub fn is_waiting(&self, user: &User) -> bool {
        self.waitlist.contains(&user.id)
    }

    /// Users with a seat at the table, including seats a bot took over, or waiting for the next game.
    pub fn user_ids(&self) -> Vec<u64> {
        let seated = self.state.players.iter().filter_map(|player| player.id.parse().ok());

        seated.chain(self.waitlist.iter().copied()).collect()
    }
}
