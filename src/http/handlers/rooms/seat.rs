use laravel::prelude::*;

use crate::actions::rooms;
use crate::http::handlers::rooms::{index, show};
use crate::models::{Room, User};

/// Takes a seat in the lobby, or joins the waitlist for the next game.
pub async fn store(Authenticated(user): Authenticated<User>, room: Room) -> laravel::Result<Redirect> {
    let room = rooms::join(&room, &user).await?;

    Ok(redirect!(show, &room))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, room: Room) -> laravel::Result<Redirect> {
    rooms::leave(&room, &user).await?;

    Ok(redirect!(index))
}
