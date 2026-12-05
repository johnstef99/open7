use app::actions::rooms;
use app::events::RoomUpdated;
use app::game::{LobbyOptions, Phase};
use app::http::handlers::rooms as handlers;
use app::jobs::AdvanceRoom;
use app::models::{Game, GameResult, Room, User};
use laravel::testing::prelude::*;
use laravel::{broadcast, queue};

async fn started_game(bots: usize) -> laravel::Result<(Room, User)> {
    started_game_to(50, bots).await
}

async fn started_game_to(target_score: i32, bots: usize) -> laravel::Result<(Room, User)> {
    let host = User::factory().create().await?;
    let mut room = rooms::open(
        &host,
        &LobbyOptions {
            target_score: Some(target_score),
            ..LobbyOptions::default()
        },
        false,
    )
    .await?;
    if bots == 0 {
        room = rooms::join(&room, &User::factory().create().await?).await?;
    }
    for _ in 0..bots {
        room = rooms::add_bot(&room, &host).await?;
    }

    Ok((rooms::start(&room, &host).await?, host))
}

#[laravel::test]
async fn a_stale_job_does_nothing(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (room, _) = started_game(0).await?;

    app.job(AdvanceRoom {
        room_id: room.id,
        version: room.version - 1,
    })
    .await
    .assert_succeeded();

    assert_eq!(Room::find_or_fail(room.id).await?.version, room.version);
    drop(queue);

    Ok(())
}

#[laravel::test]
async fn a_timed_out_player_is_played_for(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (room, _) = started_game(0).await?;

    app.job(AdvanceRoom {
        room_id: room.id,
        version: room.version,
    })
    .await
    .assert_succeeded();

    let after = Room::find_or_fail(room.id).await?;
    assert_eq!(after.version, room.version + 1);
    assert!(!after.last_events.is_empty());
    drop(queue);

    Ok(())
}

#[laravel::test]
async fn a_deleted_room_is_ignored(app: Application) {
    app.job(AdvanceRoom { room_id: 0, version: 1 }).await.assert_succeeded();
}

/// Tests give bots no thinking time and use the sync queue, so bots and timed-out turns play themselves.
#[laravel::test]
async fn a_game_against_bots_plays_to_the_end_and_is_recorded(app: Application) -> laravel::Result<()> {
    let (mut room, host) = started_game(2).await?;

    for _ in 0..100 {
        room = Room::find_or_fail(room.id).await?;
        match room.state.phase {
            Phase::GameOver => break,
            Phase::RoundScoring => {
                app.put(&route!(handlers::game::update, &room)?)
                    .acting_as(&host)
                    .await
                    .assert_redirect();
            }
            phase => panic!("game stalled in {phase:?}"),
        }
    }

    assert_eq!(room.state.phase, Phase::GameOver);

    let results = GameResult::query()
        .filter(GameResult::user_id.eq(host.id))
        .get()
        .await?;
    assert_eq!(results.len(), 1);
    assert_eq!(
        results[0].final_score,
        room.state.player(&host.id.to_string()).total_score
    );
    app.assert_database_count("game_results", 1).await;
    assert!(
        !Game::query().first_or_fail().await?.ranked,
        "games against bots alone aren't ranked"
    );

    Ok(())
}

#[laravel::test]
async fn a_bots_move_reaches_the_tab_whose_request_woke_it(app: Application) -> laravel::Result<()> {
    // Out of reach in one round, so the round ends in scoring.
    let (room, host) = started_game_to(1000, 2).await?;
    assert_eq!(Room::find_or_fail(room.id).await?.state.phase, Phase::RoundScoring);
    let broadcasts = broadcast::fake();

    app.put(&route!(handlers::game::update, &room)?)
        .acting_as(&host)
        .header("X-Socket-ID", "123.456")
        .await
        .assert_redirect();

    // The host's tab gets the next round in its response, but everything the bots play after it must still reach it.
    let updates = broadcasts.broadcasted::<RoomUpdated>();
    let skipping_the_tab = updates.iter().filter(|update| update.socket.is_some()).count();
    assert!(updates.len() > 1);
    assert_eq!(skipping_the_tab, 1);

    Ok(())
}
