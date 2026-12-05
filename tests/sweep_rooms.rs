use app::actions::rooms;
use app::game::RuleId::*;
use app::game::{Command, Engine, LobbyOptions, Phase};
use app::http::handlers::rooms as handlers;
use app::models::{Room, User};
use laravel::db::Json;
use laravel::model::update;
use laravel::queue;
use laravel::testing::prelude::*;

async fn lobby_with(players: usize) -> laravel::Result<(Room, Vec<User>)> {
    let users = User::factory().count(players).create().await?;
    let mut room = rooms::open(&users[0], &LobbyOptions::default(), false).await?;
    for user in &users[1..] {
        room = rooms::join(&room, user).await?;
    }

    Ok((room, users))
}

async fn heartbeat(app: &Application, room: &Room, user: &User) -> laravel::Result<()> {
    app.put(&route!(handlers::presence::update, room)?)
        .acting_as(user)
        .await
        .assert_no_content();

    Ok(())
}

#[laravel::test]
async fn rooms_everyone_left_are_closed(app: Application) -> laravel::Result<()> {
    let (abandoned, _) = lobby_with(1).await?;
    let (kept, others) = lobby_with(1).await?;

    app.travel(2.minutes());
    heartbeat(&app, &kept, &others[0]).await?;
    app.travel(2.minutes());
    app::console::sweep_rooms().await?;

    app.assert_model_missing(&abandoned).await;
    app.assert_model_exists(&kept).await;

    Ok(())
}

#[laravel::test]
async fn people_who_went_away_give_up_their_lobby_seats_and_the_host_role(app: Application) -> laravel::Result<()> {
    let (room, users) = lobby_with(3).await?;

    app.travel(2.minutes());
    heartbeat(&app, &room, &users[1]).await?;
    app::console::sweep_rooms().await?;

    let room = Room::find_or_fail(room.id).await?;
    assert!(room.is_hosted_by(&users[1]));
    assert!(!room.seats(&users[0]) && !room.seats(&users[2]));

    Ok(())
}

#[laravel::test]
async fn bots_play_for_people_who_went_away_mid_game(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let (room, users) = lobby_with(2).await?;
    let room = rooms::start(&room, &users[0]).await?;
    assert_ne!(room.state.phase, Phase::Lobby);

    app.travel(2.minutes());
    heartbeat(&app, &room, &users[1]).await?;
    app::console::sweep_rooms().await?;

    let room = Room::find_or_fail(room.id).await?;
    assert!(room.has_bot_playing_for(&users[0]));
    assert!(room.is_hosted_by(&users[1]));

    Ok(())
}

#[laravel::test]
async fn the_sweep_picks_up_a_bot_turn_that_never_ran(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let (room, users) = lobby_with(1).await?;
    let room = rooms::add_bot(&room, &users[0]).await?;
    let bot = room.state.players[1].id.clone();

    // A server restart while the bot was thinking leaves the table waiting on it.
    let mut engine = Engine::secure();
    engine.stacked_deck = Some(vec![Classic1, Classic2, Classic3, Classic4]);
    let mut state = engine
        .dispatch(&room.state, &room.state.host_player_id, Command::StartGame)
        .unwrap()
        .state;
    state.current_player_id = Some(bot);
    let mut room = room;
    let state = Json(state);
    update!(room { state }).await?;

    app.travel(1.minutes());
    heartbeat(&app, &room, &users[0]).await?;
    app::console::sweep_rooms().await?;

    assert!(Room::find_or_fail(room.id).await?.version > room.version);

    Ok(())
}
