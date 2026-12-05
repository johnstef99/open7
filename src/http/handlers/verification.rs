use laravel::auth::{EmailVerification, InvalidVerificationLink, MustVerifyEmail};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::url::InvalidSignature;

use crate::http::handlers::rooms;
use crate::models::User;

#[laravel::auth::page(verification_notice)]
pub async fn notice(Authenticated(user): Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(rooms::index, ()).into_response();
    }

    inertia::render("Auth/VerifyEmail", props! { email => &user.email }).into_response()
}

pub async fn resend(
    Authenticated(user): Authenticated<User>,
    verification: EmailVerification<User>,
) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(rooms::index, ()));
    }

    verification.send_link(&user).await?;
    inertia::flash("status", "We sent you a new verification link.")?;

    Ok(Redirect::back())
}

#[laravel::auth::page(verify_email)]
pub async fn verify(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if let Err(error) = verification.verify().await {
        if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() {
            inertia::flash(
                "status",
                "That link has expired or is invalid. Ask for a new one below.",
            )?;
            return Ok(redirect!(notice));
        }

        return Err(error);
    }

    inertia::flash("status", "Your email is verified. Have fun!")?;

    Ok(Redirect::intended(rooms::index, ()))
}
