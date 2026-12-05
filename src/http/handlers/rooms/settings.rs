use laravel::prelude::*;

use crate::actions::rooms;
use crate::http::handlers::rooms::RoomOptions;
use crate::models::{Room, User};

pub async fn update(
    Authenticated(user): Authenticated<User>,
    room: Room,
    Valid(options): Valid<RoomOptions>,
) -> laravel::Result<Redirect> {
    rooms::configure(&room, &user, &options.lobby_options(), options.public).await?;

    Ok(Redirect::back())
}
