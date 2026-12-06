use app::actions::rooms;
use app::game::LobbyOptions;
use app::http::handlers::{friends, rooms as handlers};
use app::jobs::SendPush;
use app::models::{Friendship, User, UserBlock};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;

async fn friends_with(user: &User) -> laravel::Result<User> {
    let friend = User::factory().create().await?;
    create!(Friendship {
        user_id: user.id,
        friend_id: friend.id,
        accepted_at: laravel::now(),
    })
    .await?;

    Ok(friend)
}

#[laravel::test]
async fn players_send_and_accept_friend_requests(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (ada, bob) = (User::factory().create().await?, User::factory().create().await?);

    app.post("/friends")
        .acting_as(&ada)
        .form([("user_id", bob.id.to_string())])
        .await
        .assert_redirect();
    queue.assert_nothing_pushed();

    let request = Friendship::query().first_or_fail().await?;
    app.get("/friends")
        .acting_as(&bob)
        .await
        .assert_inertia()
        .component("Friends")
        .equals("friendRequests", 1)
        .has_count("incoming", 1)
        .equals("incoming.0.name", ada.name.as_str());

    let accept = route!(friends::update, &request)?;
    app.put(&accept).acting_as(&ada).await.assert_forbidden();
    app.put(&accept).acting_as(&bob).await.assert_redirect();

    assert!(Friendship::are_friends(ada.id, bob.id).await?);
    queue.assert_pushed_where::<SendPush>(|job| job.user_ids == [ada.id]);

    Ok(())
}

#[laravel::test]
async fn asking_someone_who_already_asked_you_makes_you_friends(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let (ada, bob) = (User::factory().create().await?, User::factory().create().await?);
    create!(Friendship {
        user_id: bob.id,
        friend_id: ada.id,
    })
    .await?;

    app.post("/friends")
        .acting_as(&ada)
        .form([("user_id", bob.id.to_string())])
        .await
        .assert_redirect();

    assert!(Friendship::are_friends(ada.id, bob.id).await?);
    app.assert_database_count("friendships", 1).await;

    Ok(())
}

#[laravel::test]
async fn either_friend_can_end_the_friendship(app: Application) -> laravel::Result<()> {
    let ada = User::factory().create().await?;
    let bob = friends_with(&ada).await?;
    let stranger = User::factory().create().await?;
    let friendship = Friendship::query().first_or_fail().await?;
    let remove = route!(friends::destroy, &friendship)?;

    app.delete(&remove).acting_as(&stranger).await.assert_forbidden();
    app.delete(&remove).acting_as(&bob).await.assert_redirect();

    app.assert_database_count("friendships", 0).await;

    Ok(())
}

#[laravel::test]
async fn room_invitations_only_reach_friends(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let ada = User::factory().create().await?;
    let (bob, cat) = (friends_with(&ada).await?, friends_with(&ada).await?);
    let stranger = User::factory().create().await?;
    let room = rooms::open(&ada, &LobbyOptions::default(), false).await?;
    let invite = route!(handlers::invitations::store, &room)?;

    app.post(&invite)
        .acting_as(&ada)
        .form([("friend_id", stranger.id.to_string())])
        .await
        .assert_invalid(&["invitation"]);
    app.post(&invite)
        .acting_as(&stranger)
        .await
        .assert_invalid_messages(&[("invitation", "Join the room")]);

    app.post(&invite)
        .acting_as(&ada)
        .await
        .assert_redirect()
        .assert_valid(&["invitation"]);
    queue.assert_pushed_where::<SendPush>(|job| {
        let mut ids = job.user_ids.clone();
        ids.sort();
        ids == [bob.id, cat.id] && job.notice.url == format!("/rooms/{}", room.code)
    });

    app.post(&invite)
        .acting_as(&ada)
        .await
        .assert_invalid_messages(&[("invitation", "moment")]);

    Ok(())
}

#[laravel::test]
async fn blocking_ends_the_friendship_and_silences_requests(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let ada = User::factory().create().await?;
    let bob = friends_with(&ada).await?;

    app.post("/blocks")
        .acting_as(&ada)
        .form([("user_id", bob.id.to_string())])
        .await
        .assert_redirect();
    assert!(Friendship::between(ada.id, bob.id).await?.is_none());

    app.post("/friends")
        .acting_as(&bob)
        .form([("user_id", ada.id.to_string())])
        .await
        .assert_redirect()
        .assert_valid(&["user_id"]);
    app.assert_database_count("friendships", 0).await;

    app.post("/friends")
        .acting_as(&ada)
        .form([("user_id", bob.id.to_string())])
        .await
        .assert_invalid(&["user_id"]);

    let block = UserBlock::query().first_or_fail().await?;
    app.delete(&route!(app::http::handlers::blocks::destroy, &block)?)
        .acting_as(&bob)
        .await
        .assert_forbidden();
    app.delete(&route!(app::http::handlers::blocks::destroy, &block)?)
        .acting_as(&ada)
        .await
        .assert_redirect();
    app.assert_database_count("user_blocks", 0).await;

    Ok(())
}

#[laravel::test]
async fn blocking_clears_friendships_both_ways(app: Application) -> laravel::Result<()> {
    let ada = User::factory().create().await?;
    let bob = friends_with(&ada).await?;
    create!(Friendship {
        user_id: bob.id,
        friend_id: ada.id,
        accepted_at: laravel::now(),
    })
    .await?;

    app.post("/blocks")
        .acting_as(&ada)
        .form([("user_id", bob.id.to_string())])
        .await
        .assert_redirect();

    app.assert_database_count("friendships", 0).await;

    Ok(())
}
