use laravel::auth::{Auth, EmailVerification};
use laravel::hash::Password;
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
    Authenticated(mut user): Authenticated<User>,
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<SaveAccount>,
) -> laravel::Result<Redirect> {
    if !user.is_guest() {
        laravel::abort!(404);
    }

    update!(user {
        email: &form.email,
        email_verified_at: None::<laravel::time::Timestamp>,
    })
    .await?;
    // Through the guard, so the guest's own session and remember cookie stay valid under the new password...
    auth.update_password(&form.password).await?;
    verification.send_link(&user).await?;
    inertia::flash("status", "Account saved. Check your inbox to verify your email.")?;

    Ok(redirect!(verification::notice))
}
