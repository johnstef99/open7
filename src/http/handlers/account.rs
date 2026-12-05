pub mod password;

use laravel::auth::{Auth, EmailVerification};
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::actions::rooms;
use crate::http::handlers::session;
use crate::models::{Room, User};

#[laravel::input]
#[validate(authenticated)]
pub struct AccountDetails {
    #[validate(required, min_length(2), max_length(24))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    pub email: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteAccount {
    #[validate(required, current_password)]
    pub password: Password,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render(
        "Account/Edit",
        props! {
            account => props! { name => &user.name, email => &user.email },
        },
    )
}

/// Saves the name and email. A new email has to be verified again before the user can keep playing.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<AccountDetails>,
) -> laravel::Result<Redirect> {
    let name = form.name.trim();

    if form.email == user.email {
        update!(user { name }).await?;
        inertia::flash("status", "Your account is updated.")?;
        return Ok(Redirect::back());
    }

    update!(user {
        name,
        email: &form.email,
        email_verified_at: None::<laravel::time::Timestamp>,
    })
    .await?;
    verification.send_link(&user).await?;
    inertia::flash("status", "Check your inbox to verify your new email.")?;

    Ok(Redirect::back())
}

/// Deletes the account after the user confirms their password. Their seats go to bots so running games can finish.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    auth: Auth<User>,
    inertia: Inertia,
    Valid(_): Valid<DeleteAccount>,
) -> laravel::Result<Redirect> {
    for room in Room::query().get().await? {
        if room.user_ids().contains(&user.id) {
            rooms::leave(&room, &user).await?;
        }
    }

    auth.logout().await?;
    user.delete().await?;
    inertia.clear_history();

    Ok(redirect!(session::create))
}
