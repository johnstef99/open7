use laravel::broadcast;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{Room, User};

/// Emotes only, so room chat never needs moderation.
pub const EMOTES: [&str; 12] = ["👍", "👏", "😂", "😮", "😬", "😭", "😡", "🔥", "🍀", "🎉", "🤞", "👋"];

#[laravel::input]
#[validate(authenticated)]
pub struct NewReaction {
    #[validate(
        required,
        one_of("👍", "👏", "😂", "😮", "😬", "😭", "😡", "🔥", "🍀", "🎉", "🤞", "👋")
    )]
    pub emote: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    room: Room,
    Valid(input): Valid<NewReaction>,
) -> laravel::Result<StatusCode> {
    // Reactions show on the player's tile, so only seated players have somewhere to show them.
    let you = user.id.to_string();
    if !room.state.players.iter().any(|player| player.id == you) {
        invalid!(emote => "Take a seat to react.");
    }

    broadcast::presence(format!("rooms.{}", room.code))
        .send_now(
            "reaction",
            json!({ "userId": user.id.to_string(), "name": user.name, "emote": input.emote }),
        )
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
