use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::head::schema::{Thing, WebSite};
use laravel::head::{self, Head};
use laravel::inertia::{self, Inertia, Page};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::actions::accounts;
use crate::http::handlers::rooms;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> laravel::Result<Page> {
    let home = route!(rooms::index)?;
    head::merge(
        Head::new().schema(WebSite::new().name("Open7").url(&home)).schema(
            Thing::new("VideoGame")
                .set("name", "Open7")
                .set("url", &home)
                .set("genre", ["Card game", "Party game"])
                .set("gamePlatform", "Web browser")
                .set("playMode", ["MultiPlayer", "SinglePlayer"])
                .set("isAccessibleForFree", true),
        ),
    );

    Ok(inertia::render("Auth/Login", ()))
}

pub async fn store(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());

    rate_limit::check(&key, limit).await??;

    if let Err(error) = auth
        .attempt(&login.email, &login.password)
        .remember(login.remember)
        .await
    {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    rate_limit::clear(&key).await?;

    Ok(Redirect::intended(rooms::index, ()))
}

/// Logs out. A guest can't log back in, so their account goes with it.
pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    if let Some(guest) = auth.user().await?.filter(User::is_guest) {
        accounts::delete_guest(guest).await?;
    }

    auth.logout().await?;

    inertia.clear_history();

    Ok(redirect!(create))
}
