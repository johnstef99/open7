use app::models::{PushSubscription, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn browsers_subscribe_and_unsubscribe(app: Application) -> laravel::Result<()> {
    let (ada, bob) = (User::factory().create().await?, User::factory().create().await?);
    let subscription = json!({ "endpoint": "https://push.example.com/abc", "p256dh": "key", "auth": "secret" });

    app.post("/push-subscription")
        .acting_as(&ada)
        .json(subscription.clone())
        .await
        .assert_no_content();
    app.post("/push-subscription")
        .acting_as(&bob)
        .json(subscription)
        .await
        .assert_no_content();

    let saved = PushSubscription::query().get().await?;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].user_id, bob.id);

    app.delete("/push-subscription")
        .acting_as(&bob)
        .json(json!({ "endpoint": "https://push.example.com/abc" }))
        .await
        .assert_no_content();
    app.assert_database_count("push_subscriptions", 0).await;

    Ok(())
}
