use app::actions::rooms;
use app::events::RoomUpdated;
use app::game::RuleId::*;
use app::game::{Command, Engine, LobbyOptions, Phase};
use app::http::handlers::rooms as handlers;
use app::jobs::AdvanceRoom;
use app::models::{Room, User};
use laravel::db::Json;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::{broadcast, queue};

async fn lobby_with(players: usize) -> laravel::Result<(Room, Vec<User>)> {
    let users = User::factory().count(players).create().await?;
    let mut room = rooms::open(&users[0], &LobbyOptions::default(), false).await?;
    for user in &users[1..] {
        room = rooms::join(&room, user).await?;
    }

    Ok((room, users))
}

/// Starts the game from a deck of plain numbers, so nobody is asked to target anyone.
async fn deal(room: &Room) -> laravel::Result<Room> {
    let mut engine = Engine::secure();
    engine.stacked_deck = Some(vec![
        Classic1, Classic2, Classic3, Classic4, Classic5, Classic6, Classic7, Classic8,
    ]);
    let state = Json(
        engine
            .dispatch(&room.state, &room.state.host_player_id, Command::StartGame)
            .unwrap()
            .state,
    );

    let mut room = room.clone();
    update!(room { state }).await?;

    Ok(room)
}

fn current(room: &Room, users: &[User]) -> (User, User) {
    let current = room.state.current_player_id.clone().unwrap();
    let (playing, waiting): (Vec<_>, Vec<_>) = users.iter().cloned().partition(|user| user.id.to_string() == current);

    (playing[0].clone(), waiting[0].clone())
}

async fn fresh(room: &Room) -> laravel::Result<Room> {
    Room::find_or_fail(room.id).await
}

#[laravel::test]
async fn creating_a_room_seats_the_host(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app
        .post("/rooms")
        .acting_as(&user)
        .form([("mode", "VENGEANCE"), ("target_score", "150")])
        .await;

    let room = Room::query().first_or_fail().await?;
    response.assert_redirect_to(route!(handlers::show, &room)?);
    assert_eq!(room.code.len(), rooms::CODE_LENGTH);
    assert!(room.seats(&user) && room.is_hosted_by(&user));
    assert_eq!(room.state.config.target_score, 150);

    Ok(())
}

#[laravel::test]
async fn room_options_are_validated(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/rooms")
        .acting_as(&user)
        .form([("mode", "POKER"), ("target_score", "5")])
        .await
        .assert_invalid(&["mode", "target_score"]);

    Ok(())
}

#[laravel::test]
async fn the_lobby_lists_only_public_rooms(app: Application) -> laravel::Result<()> {
    let (private, users) = lobby_with(2).await?;
    let public = rooms::open(&users[1], &LobbyOptions::default(), true).await?;

    app.get("/")
        .acting_as(&users[0])
        .await
        .assert_inertia()
        .component("Rooms/Index")
        .has_count("rooms", 1)
        .equals("rooms.0.code", public.code.as_str())
        .equals("rooms.0.players.0.name", users[1].name.as_str());

    app.get(&route!(handlers::show, &private)?)
        .acting_as(&User::factory().create().await?)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_lobby_lists_the_games_you_are_in(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (playing, users) = lobby_with(2).await?;
    let playing = rooms::start(&playing, &users[0]).await?;
    let (waiting, others) = lobby_with(2).await?;
    let waiting = rooms::start(&waiting, &others[0]).await?;
    let waiting = rooms::join(&waiting, &users[1]).await?;
    lobby_with(1).await?;

    app.get("/")
        .acting_as(&users[1])
        .await
        .assert_inertia()
        .has_count("yourRooms", 2)
        .equals("yourRooms.0.code", waiting.code.as_str())
        .equals("yourRooms.1.code", playing.code.as_str());
    drop(queue);

    Ok(())
}

#[laravel::test]
async fn the_host_makes_a_room_public(app: Application) -> laravel::Result<()> {
    let (room, users) = lobby_with(1).await?;

    app.put(&route!(handlers::settings::update, &room)?)
        .acting_as(&users[0])
        .form([("mode", "CLASSIC"), ("public", "true")])
        .await
        .assert_redirect();

    assert!(fresh(&room).await?.is_public);

    Ok(())
}

#[laravel::test]
async fn a_bot_plays_for_someone_who_leaves_mid_game_until_they_return(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let (room, users) = lobby_with(2).await?;
    let room = deal(&room).await?;
    let seat = route!(handlers::seat::destroy, &room)?;

    app.delete(&seat).acting_as(&users[0]).await.assert_redirect_to("/");

    let room = fresh(&room).await?;
    assert!(room.has_bot_playing_for(&users[0]) && !room.seats(&users[0]));
    assert!(room.is_hosted_by(&users[1]));

    app.post(&seat).acting_as(&users[0]).await.assert_redirect();
    assert!(fresh(&room).await?.seats(&users[0]));

    Ok(())
}

#[laravel::test]
async fn the_room_closes_when_everyone_leaves_mid_game(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let (room, users) = lobby_with(2).await?;
    let room = deal(&room).await?;
    let seat = route!(handlers::seat::destroy, &room)?;

    app.delete(&seat).acting_as(&users[0]).await.assert_redirect();
    app.delete(&seat).acting_as(&users[1]).await.assert_redirect();

    app.assert_model_missing(&room).await;

    Ok(())
}

#[laravel::test]
async fn players_see_their_moves_and_spectators_see_the_odds(app: Application) -> laravel::Result<()> {
    let (room, users) = lobby_with(2).await?;
    let room = deal(&room).await?;
    let spectator = User::factory().create().await?;
    let (playing, _) = current(&room, &users);
    let url = route!(handlers::show, &room)?;

    app.get(&url)
        .acting_as(&playing)
        .await
        .assert_inertia()
        .component("Rooms/Show")
        .equals("game.role", "player")
        .equals("game.legalMoves.canHit", true)
        .missing("game.snapshot.players.0.safeNextCardPercentage")
        .equals("game.version", room.version);

    app.get(&url)
        .acting_as(&spectator)
        .await
        .assert_inertia()
        .equals("game.role", "spectator")
        .equals("game.legalMoves.canHit", false)
        .has("game.snapshot.players.0.safeNextCardPercentage");

    Ok(())
}

#[laravel::test]
async fn starting_a_game_gives_the_first_player_thirty_seconds(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (room, users) = lobby_with(2).await?;

    app.post(&route!(handlers::game::store, &room)?)
        .acting_as(&users[0])
        .await
        .assert_redirect();

    let room = fresh(&room).await?;
    assert_ne!(room.state.phase, Phase::Lobby);
    assert!(
        room.deadline_at
            .is_some_and(|deadline| deadline > laravel::now().timestamp())
    );
    queue.assert_pushed_where::<AdvanceRoom>(|job| {
        job.room_id == room.id && job.version == room.version && job.delay() == 30.seconds()
    });

    Ok(())
}

#[laravel::test]
async fn the_waitlist_gets_a_fresh_lobby_when_the_last_player_leaves(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let (room, users) = lobby_with(2).await?;
    let room = deal(&room).await?;
    let waiting = User::factory().count(2).create().await?;
    for user in &waiting {
        rooms::join(&fresh(&room).await?, user).await?;
    }
    let seat = route!(handlers::seat::destroy, &room)?;

    app.delete(&seat).acting_as(&users[0]).await.assert_redirect();
    app.delete(&seat).acting_as(&users[1]).await.assert_redirect();

    let room = fresh(&room).await?;
    assert_eq!(room.state.phase, Phase::Lobby);
    assert!(room.is_hosted_by(&waiting[0]) && room.seats(&waiting[1]));
    assert_eq!(room.state.players.len(), 2);
    assert!(room.waitlist.is_empty());

    Ok(())
}

#[laravel::test]
async fn joining_the_waitlist_keeps_the_turn_clock(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (room, users) = lobby_with(2).await?;
    let mut room = rooms::start(&room, &users[0]).await?;
    let deadline_at = Some((laravel::now() + 10.seconds()).timestamp());
    update!(room { deadline_at }).await?;
    // Postgres keeps microseconds, so compare against the deadline as stored rather than Linux's nanosecond clock.
    let deadline_at = fresh(&room).await?.deadline_at;

    app.post(&route!(handlers::seat::store, &room)?)
        .acting_as(&User::factory().create().await?)
        .await
        .assert_redirect();

    let room = fresh(&room).await?;
    assert_eq!(room.deadline_at, deadline_at);
    queue.assert_pushed_where::<AdvanceRoom>(|job| job.version == room.version && job.delay() <= 10.seconds());

    Ok(())
}

#[laravel::test]
async fn joining_a_lobby_takes_a_seat_and_joining_a_game_waits_for_the_next(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (room, users) = lobby_with(1).await?;
    let (guest, latecomer) = (User::factory().create().await?, User::factory().create().await?);
    let seat = route!(handlers::seat::store, &room)?;

    app.post(&seat).acting_as(&guest).await.assert_redirect();
    assert!(fresh(&room).await?.seats(&guest));

    rooms::start(&fresh(&room).await?, &users[0]).await?;
    app.post(&seat).acting_as(&latecomer).await.assert_redirect();

    let room = fresh(&room).await?;
    assert!(!room.seats(&latecomer) && room.is_waiting(&latecomer));
    drop(queue);

    Ok(())
}

#[laravel::test]
async fn a_rematch_seats_the_waitlist(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (room, users) = lobby_with(2).await?;
    let latecomer = User::factory().create().await?;
    let room = rooms::start(&room, &users[0]).await?;
    let room = rooms::join(&room, &latecomer).await?;

    let mut finished = room.clone();
    let mut state = room.state.0.clone();
    state.phase = Phase::GameOver;
    let state = Json(state);
    update!(finished { state }).await?;

    app.post(&route!(handlers::game::store, &room)?)
        .acting_as(&users[0])
        .await
        .assert_redirect();

    let room = fresh(&room).await?;
    assert!(room.seats(&latecomer));
    assert!(room.waitlist.is_empty());
    assert!(!matches!(room.state.phase, Phase::Lobby | Phase::GameOver));
    drop(queue);

    Ok(())
}

#[laravel::test]
async fn the_last_player_leaving_a_lobby_closes_it(app: Application) -> laravel::Result<()> {
    let (room, users) = lobby_with(2).await?;
    let seat = route!(handlers::seat::destroy, &room)?;

    app.delete(&seat).acting_as(&users[0]).await.assert_redirect_to("/");
    let after = fresh(&room).await?;
    assert!(after.is_hosted_by(&users[1]));

    app.delete(&seat).acting_as(&users[1]).await.assert_redirect_to("/");
    app.assert_model_missing(&room).await;

    Ok(())
}

#[laravel::test]
async fn only_the_host_manages_bots(app: Application) -> laravel::Result<()> {
    let (room, users) = lobby_with(2).await?;
    let bots = route!(handlers::bots::store, &room)?;

    app.post(&bots).acting_as(&users[1]).await.assert_invalid(&["move"]);
    app.post(&bots).acting_as(&users[0]).await.assert_redirect();

    let room = fresh(&room).await?;
    let bot = room
        .state
        .players
        .iter()
        .find(|player| player.is_bot)
        .expect("a bot was seated");

    app.delete(&route!(handlers::bots::destroy, &room, bot.id.as_str())?)
        .acting_as(&users[0])
        .await
        .assert_redirect();
    assert_eq!(fresh(&room).await?.state.players.len(), 2);

    Ok(())
}

#[laravel::test]
async fn the_host_changes_the_settings(app: Application) -> laravel::Result<()> {
    let (room, users) = lobby_with(2).await?;
    let settings = route!(handlers::settings::update, &room)?;

    app.put(&settings)
        .acting_as(&users[1])
        .form([("mode", "MIXED")])
        .await
        .assert_invalid(&["move"]);
    app.put(&settings)
        .acting_as(&users[0])
        .form([("mode", "VENGEANCE"), ("brutal_mode", "true")])
        .await
        .assert_redirect();

    let config = &fresh(&room).await?.state.config;
    assert!(config.variant_rules.brutal_modifier_targeting);

    Ok(())
}

#[laravel::test]
async fn a_game_needs_two_players(app: Application) -> laravel::Result<()> {
    let (room, users) = lobby_with(1).await?;

    app.post(&route!(handlers::game::store, &room)?)
        .acting_as(&users[0])
        .await
        .assert_invalid_messages(&[("move", "At least 2 players")]);

    Ok(())
}

#[laravel::test]
async fn players_take_turns_and_out_of_turn_moves_are_rejected(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let broadcasts = broadcast::fake();
    let (room, users) = lobby_with(2).await?;
    let room = deal(&room).await?;
    let (playing, waiting) = current(&room, &users);
    let (playing, waiting) = (&playing, &waiting);
    let moves = route!(handlers::moves::store, &room)?;

    app.post(&moves)
        .acting_as(waiting)
        .form([("kind", "hit")])
        .await
        .assert_invalid(&["move"]);
    app.post(&moves)
        .acting_as(playing)
        .form([("kind", "target")])
        .await
        .assert_invalid(&["kind"]);
    app.post(&moves)
        .acting_as(playing)
        .form([("kind", "stay")])
        .await
        .assert_redirect();

    let after = fresh(&room).await?;
    assert_eq!(after.version, room.version + 1);
    assert_ne!(after.state.current_player_id, room.state.current_player_id);
    broadcasts
        .assert_broadcasted_where::<RoomUpdated>(|event| event.channels == [format!("presence-rooms.{}", room.code)]);
    queue.assert_pushed_where::<AdvanceRoom>(|job| job.version == after.version);

    Ok(())
}

#[laravel::test]
async fn reactions_are_limited_to_emotes(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, users) = lobby_with(1).await?;
    let reactions = route!(handlers::reactions::store, &room)?;

    app.post(&reactions)
        .acting_as(&users[0])
        .form([("emote", "buy cheap pills")])
        .await
        .assert_invalid(&["emote"]);
    app.post(&reactions)
        .acting_as(&users[0])
        .form([("emote", "🔥")])
        .await
        .assert_no_content();

    let records = broadcasts.broadcast_named("reaction");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].channels, [format!("presence-rooms.{}", room.code)]);
    assert_eq!(records[0].payload["emote"], "🔥");

    Ok(())
}

#[laravel::test]
async fn only_seated_players_react(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, _) = lobby_with(1).await?;
    let spectator = User::factory().create().await?;

    app.post(&route!(handlers::reactions::store, &room)?)
        .acting_as(&spectator)
        .form([("emote", "🔥")])
        .await
        .assert_invalid(&["emote"]);

    assert!(broadcasts.broadcast_named("reaction").is_empty());

    Ok(())
}

#[laravel::test]
async fn reactions_allow_a_short_burst_then_cool_down(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, users) = lobby_with(1).await?;
    let reactions = route!(handlers::reactions::store, &room)?;

    for _ in 0..3 {
        app.post(&reactions)
            .acting_as(&users[0])
            .form([("emote", "🔥")])
            .await
            .assert_no_content();
    }
    app.post(&reactions)
        .acting_as(&users[0])
        .form([("emote", "🔥")])
        .await
        .assert_too_many_requests();

    assert_eq!(broadcasts.broadcast_named("reaction").len(), 3);

    Ok(())
}
