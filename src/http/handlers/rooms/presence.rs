use laravel::prelude::*;

use crate::actions::presence;
use crate::models::{Room, User};

/// The room page's heartbeat, which tells the server who still has the room open.
pub async fn update(Authenticated(user): Authenticated<User>, room: Room) -> laravel::Result<StatusCode> {
    presence::mark(&room, &user).await?;

    Ok(StatusCode::NO_CONTENT)
}
