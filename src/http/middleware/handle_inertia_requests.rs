use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::services::WebPush;
use crate::models::{Friendship, User};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let friend_requests = match &user {
            Some(user) => {
                Friendship::query()
                    .filter(Friendship::friend_id.eq(user.id))
                    .filter(Friendship::accepted_at.is_null())
                    .count()
                    .await?
            }
            None => 0,
        };

        let user = user.map(|user| json!({ "id": user.id.to_string(), "name": user.name, "guest": user.is_guest() }));

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => json!({ "user": user }),
            vapidPublicKey => laravel::config().section::<WebPush>().public_key.clone(),
            friendRequests => friend_requests,
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
