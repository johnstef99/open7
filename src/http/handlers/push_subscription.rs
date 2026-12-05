use laravel::db;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{PushSubscription, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewSubscription {
    #[validate(required, url, max_length(2000))]
    pub endpoint: String,
    #[validate(required, max_length(255))]
    pub p256dh: String,
    #[validate(required, max_length(255))]
    pub auth: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct OldSubscription {
    #[validate(required, max_length(2000))]
    pub endpoint: String,
}

/// Saves this browser's push subscription, moving it to the current user if it was someone else's.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewSubscription>,
) -> laravel::Result<StatusCode> {
    db::transaction(async |_| {
        PushSubscription::query()
            .filter(PushSubscription::endpoint.eq(&input.endpoint))
            .delete()
            .await?;

        create!(PushSubscription {
            user_id: user.id,
            endpoint: &input.endpoint,
            p256dh: &input.p256dh,
            auth: &input.auth,
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<OldSubscription>,
) -> laravel::Result<StatusCode> {
    PushSubscription::query()
        .filter(PushSubscription::user_id.eq(user.id) & PushSubscription::endpoint.eq(&input.endpoint))
        .delete()
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
