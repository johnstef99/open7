use laravel::prelude::*;
use serde::Deserialize;

use crate::actions::rooms;
use crate::models::{Room, User};

#[derive(Deserialize)]
pub struct BotParams {
    bot: String,
}

pub async fn store(Authenticated(user): Authenticated<User>, room: Room) -> laravel::Result<Redirect> {
    rooms::add_bot(&room, &user).await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    room: Room,
    Params(params): Params<BotParams>,
) -> laravel::Result<Redirect> {
    rooms::remove_bot(&room, &user, &params.bot).await?;

    Ok(Redirect::back())
}
