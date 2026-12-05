use app::actions::rooms;
use app::game::Phase;
use app::http::handlers::rooms as handlers;
use app::jobs::StartQuickMatch;
use app::models::{Room, User};
use laravel::queue;
use laravel::testing::prelude::*;

#[laravel::test]
async fn quick_match_fills_a_waiting_match_before_opening_another(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (ada, bob) = (User::factory().create().await?, User::factory().create().await?);

    app.post("/quick-match").acting_as(&ada).await.assert_redirect();
    let room = Room::query().first_or_fail().await?;
    assert!(room.is_public && room.starts_at.is_some() && room.seats(&ada));
    queue.assert_pushed_where::<StartQuickMatch>(|job| job.room_id == room.id);

    app.post("/quick-match")
        .acting_as(&bob)
        .await
        .assert_redirect_to(route!(handlers::show, &room)?);

    assert!(Room::find_or_fail(room.id).await?.seats(&bob));
    app.assert_database_count("rooms", 1).await;

    Ok(())
}

#[laravel::test]
async fn matches_that_already_started_are_skipped(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let (ada, bob) = (User::factory().create().await?, User::factory().create().await?);
    let first = rooms::quick_match(&ada).await?;

    app.travel((rooms::QUICK_MATCH_WAIT_SECONDS as i64 + 1).seconds());
    let second = rooms::quick_match(&bob).await?;

    assert_ne!(first.id, second.id);

    Ok(())
}

#[laravel::test]
async fn a_quick_match_starts_with_bots_in_the_empty_seats(_app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let ada = User::factory().create().await?;
    let room = rooms::quick_match(&ada).await?;

    let room = rooms::kick_off(&room).await?;

    assert_eq!(room.state.players.len(), 4);
    assert_eq!(room.state.players.iter().filter(|player| player.is_bot).count(), 3);
    assert_ne!(room.state.phase, Phase::Lobby);

    Ok(())
}
