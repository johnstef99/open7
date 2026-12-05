use laravel::broadcast::{Channels, Member};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Room, User};

pub fn routes(channel: &mut Channels) {
    channel.private("lobby", async |_user: Authenticated<User>| true);
    channel.private(
        "users.{user}",
        async |Params(id): Params<u64>, Authenticated(user): Authenticated<User>| id == user.id,
    );
    channel.presence("rooms.{room}", room);
}

async fn room(_room: Room, Authenticated(user): Authenticated<User>) -> laravel::Result<Option<Member>> {
    Ok(Some(Member::new(
        user.id.to_string(),
        json!({ "id": user.id.to_string(), "name": user.name }),
    )?))
}
