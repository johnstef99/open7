use laravel::prelude::*;

use crate::actions::rooms;
use crate::http::handlers::rooms::show;
use crate::models::User;

/// Drops the user into a public game that's about to start, opening one if none is.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let room = rooms::quick_match(&user).await?;

    Ok(redirect!(show, &room))
}
