use laravel::prelude::*;
use serde_json::json;

use crate::actions::voice;
use crate::config::services::Voice;
use crate::models::{Room, User};

/// The browser tab talking, so a second tab can take over voice without confusing the first.
#[laravel::input]
#[validate(authenticated)]
pub struct VoiceTab {
    #[validate(required, uuid)]
    pub peer: String,
}

/// Joins the room's voice chat, answering with the friends to call and how to reach them.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    room: Room,
    Valid(input): Valid<VoiceTab>,
) -> laravel::Result<Response> {
    let peers = voice::join(&room, &user, &input.peer).await?;
    let ice_servers = voice::ice_servers(laravel::config().section::<Voice>(), &user);

    // The TURN credentials are per user, so nothing should keep a copy...
    Ok(Json(json!({ "iceServers": ice_servers, "peers": peers })).with_header("cache-control", "no-store"))
}

/// The voice heartbeat, answering with who's still talking so the tab can drop friends who vanished.
/// A conflict tells the tab another one took over.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    room: Room,
    Valid(input): Valid<VoiceTab>,
) -> laravel::Result<Response> {
    if !voice::stay(&room, &user, &input.peer).await? {
        return Ok(StatusCode::CONFLICT.into_response());
    }

    let peers = voice::friends_in_voice(&room, user.id).await?;

    Ok(Json(json!({ "peers": peers })).into_response())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    room: Room,
    Valid(input): Valid<VoiceTab>,
) -> laravel::Result<StatusCode> {
    voice::leave(&room, &user, &input.peer).await?;

    Ok(StatusCode::NO_CONTENT)
}
