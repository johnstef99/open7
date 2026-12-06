use laravel::broadcast;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::voice;
use crate::models::{Friendship, Room, User};

/// Offers, answers, and network candidates fit well within this; it keeps broadcasts under Reverb's size limit.
const MAX_SIGNAL_BYTES: usize = 6000;

/// A WebRTC message from one voice tab to a friend's, relayed so the friend's browser address stays private to friends.
#[laravel::input]
#[validate(authenticated)]
pub struct NewSignal {
    #[validate(required, uuid)]
    pub from: String,
    pub user_id: u64,
    #[validate(required, uuid)]
    pub to: String,
    pub signal: Value,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    room: Room,
    Valid(input): Valid<NewSignal>,
) -> laravel::Result<StatusCode> {
    let kind = input.signal.get("type").and_then(Value::as_str);
    if !matches!(kind, Some("offer" | "answer" | "candidates" | "mute"))
        || input.signal.to_string().len() > MAX_SIGNAL_BYTES
    {
        invalid!(signal => "That voice message isn't valid.");
    }
    if !voice::is_talking_from(&room, user.id, &input.from).await? {
        return Ok(StatusCode::CONFLICT);
    }
    if !Friendship::are_friends(user.id, input.user_id).await? {
        invalid!(user_id => "Voice chat only connects friends.");
    }
    if !voice::is_talking_from(&room, input.user_id, &input.to).await? {
        return Ok(StatusCode::GONE);
    }

    broadcast::private(format!("users.{}", input.user_id))
        .send_now(
            "voice-signal",
            json!({
                "room": room.code,
                "userId": user.id.to_string(),
                "from": input.from,
                "to": input.to,
                "signal": input.signal,
            }),
        )
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
