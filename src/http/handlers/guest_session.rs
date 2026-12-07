use laravel::auth::Auth;
use laravel::inertia::{self, Page};
use laravel::model::create;
use laravel::prelude::*;
use laravel::str;

use crate::http::handlers::rooms;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Guest {
    #[validate(required, min_length(2), max_length(24))]
    pub name: String,
}

pub async fn create() -> Page {
    inertia::render("Auth/Guest", ())
}

/// Starts playing without an account. The remember cookie is the guest's only way back in, so it is always set.
pub async fn store(auth: Auth<User>, Valid(form): Valid<Guest>) -> laravel::Result<Redirect> {
    let guest = create!(User {
        name: form.name.trim(),
        email: format!("guest-{}@guest.invalid", str::uuid()),
        email_verified_at: laravel::now(),
    })
    .await?;

    auth.login(&guest).remember(true).await?;

    Ok(Redirect::intended(rooms::index, ()))
}
