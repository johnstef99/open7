use laravel::auth::{Auth, EmailVerification};
use laravel::hash::{self, Password};
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::verification;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct SaveAccount {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

/// Turns a guest into a full account, keeping their games and friends. Like signing up, the email needs verifying.
pub async fn store(
    Authenticated(guest): Authenticated<User>,
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<SaveAccount>,
) -> laravel::Result<Redirect> {
    let password = hash::make(&form.password).await?;

    // One write, and only while still a guest, so two saves at once can't mix one's email with the other's password...
    let saved = update!(User::query().filter(User::id.eq(guest.id)).filter(User::password.is_null()) {
        email: &form.email,
        password: Some(password),
        email_verified_at: None::<laravel::time::Timestamp>,
    })
    .await?;
    if saved == 0 {
        laravel::abort!(404);
    }

    // Sessions are tied to the password, so sign in again to keep this one and its remember cookie...
    let user = User::find_or_fail(guest.id).await?;
    auth.login(&user).remember(true).await?;
    verification.send_link(&user).await?;
    inertia::flash("status", "Account saved. Check your inbox to verify your email.")?;

    Ok(redirect!(verification::notice))
}
