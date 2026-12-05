use laravel::prelude::*;

use crate::actions::rooms;
use crate::game::Command;
use crate::models::{Room, User};

/// Starts the game, or a rematch once it is over.
pub async fn store(Authenticated(user): Authenticated<User>, room: Room) -> laravel::Result<Redirect> {
    rooms::start(&room, &user).await?;

    Ok(Redirect::back())
}

/// Deals the next round after the scores are shown.
pub async fn update(Authenticated(user): Authenticated<User>, room: Room) -> laravel::Result<Redirect> {
    rooms::play(&room, &user, Command::StartNextRound).await?;

    Ok(Redirect::back())
}

/// Returns a finished game to the lobby.
pub async fn destroy(Authenticated(user): Authenticated<User>, room: Room) -> laravel::Result<Redirect> {
    rooms::reset(&room, &user).await?;

    Ok(Redirect::back())
}
