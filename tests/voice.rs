use app::actions::rooms;
use app::game::LobbyOptions;
use app::models::{Friendship, Room, User, UserBlock};
use laravel::broadcast;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

const ADA_TAB: &str = "6f1c1a52-6a59-4c55-8f53-4f2a1f0b7a01";
const ADA_OTHER_TAB: &str = "6f1c1a52-6a59-4c55-8f53-4f2a1f0b7a02";
const BOB_TAB: &str = "6f1c1a52-6a59-4c55-8f53-4f2a1f0b7a03";
const EVE_TAB: &str = "6f1c1a52-6a59-4c55-8f53-4f2a1f0b7a04";

async fn befriend(a: &User, b: &User) -> laravel::Result<()> {
    create!(Friendship {
        user_id: a.id,
        friend_id: b.id,
        accepted_at: laravel::now(),
    })
    .await?;

    Ok(())
}

/// Ada hosts a room; Bob is her friend and Eve is a stranger.
async fn room_with_friends() -> laravel::Result<(Room, User, User, User)> {
    let [ada, bob, eve]: [User; 3] = User::factory().count(3).create().await?.try_into().unwrap();
    befriend(&ada, &bob).await?;
    let room = rooms::open(&ada, &LobbyOptions::default(), true).await?;

    Ok((room, ada, bob, eve))
}

fn voice(room: &Room) -> String {
    format!("/rooms/{}/voice", room.code)
}

fn signals(room: &Room) -> String {
    format!("/rooms/{}/signals", room.code)
}

#[laravel::test]
async fn joining_voice_finds_only_friends_already_talking(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, ada, bob, eve) = room_with_friends().await?;

    app.post(voice(&room))
        .acting_as(&eve)
        .json(json!({ "peer": EVE_TAB }))
        .await
        .assert_ok()
        .assert_json(json!({ "peers": [] }));
    app.post(voice(&room))
        .acting_as(&bob)
        .json(json!({ "peer": BOB_TAB }))
        .await
        .assert_ok()
        .assert_json(json!({ "peers": [] }));

    app.post(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json(json!({
            "iceServers": [{ "urls": "stun:stun.cloudflare.com:3478" }],
            "peers": [{ "userId": bob.id.to_string(), "peer": BOB_TAB }],
        }))
        .assert_json_count_at("peers", 1);

    let announced = broadcasts.broadcast_named("voice");
    assert_eq!(announced.len(), 3);
    assert_eq!(announced[2].channels, [format!("presence-rooms.{}", room.code)]);
    assert_eq!(
        announced[2].payload,
        json!({ "userId": ada.id.to_string(), "inVoice": true })
    );

    Ok(())
}

#[laravel::test]
async fn the_room_page_lists_friends_in_voice(app: Application) -> laravel::Result<()> {
    let (room, ada, bob, eve) = room_with_friends().await?;
    for (user, tab) in [(&bob, BOB_TAB), (&eve, EVE_TAB)] {
        app.post(voice(&room))
            .acting_as(user)
            .json(json!({ "peer": tab }))
            .await
            .assert_ok();
    }

    app.get(format!("/rooms/{}", room.code))
        .acting_as(&ada)
        .await
        .assert_inertia()
        .component("Rooms/Show")
        .has_count("friendsInVoice", 1)
        .equals("friendsInVoice.0", bob.id.to_string().as_str());

    Ok(())
}

#[laravel::test]
async fn signals_are_relayed_to_a_friends_tab(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, ada, bob, _) = room_with_friends().await?;
    for (user, tab) in [(&ada, ADA_TAB), (&bob, BOB_TAB)] {
        app.post(voice(&room))
            .acting_as(user)
            .json(json!({ "peer": tab }))
            .await
            .assert_ok();
    }

    let offer = json!({ "type": "offer", "sdp": "v=0" });
    app.post(signals(&room))
        .acting_as(&ada)
        .json(json!({ "from": ADA_TAB, "user_id": bob.id, "to": BOB_TAB, "signal": offer }))
        .await
        .assert_no_content();

    let relayed = broadcasts.broadcast_named("voice-signal");
    assert_eq!(relayed[0].channels, [format!("private-users.{}", bob.id)]);
    assert_eq!(
        relayed[0].payload,
        json!({ "room": room.code, "userId": ada.id.to_string(), "from": ADA_TAB, "to": BOB_TAB, "signal": offer })
    );

    Ok(())
}

#[laravel::test]
async fn strangers_cannot_signal_each_other(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, ada, _, eve) = room_with_friends().await?;
    for (user, tab) in [(&ada, ADA_TAB), (&eve, EVE_TAB)] {
        app.post(voice(&room))
            .acting_as(user)
            .json(json!({ "peer": tab }))
            .await
            .assert_ok();
    }

    app.post(signals(&room))
        .acting_as(&eve)
        .json(json!({ "from": EVE_TAB, "user_id": ada.id, "to": ADA_TAB, "signal": { "type": "offer", "sdp": "v=0" } }))
        .await
        .assert_invalid(&["user_id"]);

    assert!(broadcasts.broadcast_named("voice-signal").is_empty());

    Ok(())
}

#[laravel::test]
async fn unknown_signals_are_rejected(app: Application) -> laravel::Result<()> {
    let (room, ada, bob, _) = room_with_friends().await?;

    app.post(signals(&room))
        .acting_as(&ada)
        .json(json!({ "from": ADA_TAB, "user_id": bob.id, "to": BOB_TAB, "signal": { "type": "script" } }))
        .await
        .assert_invalid(&["signal"]);

    Ok(())
}

#[laravel::test]
async fn blocking_a_friend_ends_the_call(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, ada, bob, _) = room_with_friends().await?;
    for (user, tab) in [(&ada, ADA_TAB), (&bob, BOB_TAB)] {
        app.post(voice(&room))
            .acting_as(user)
            .json(json!({ "peer": tab }))
            .await
            .assert_ok();
    }

    app.post("/blocks")
        .acting_as(&ada)
        .form([("user_id", bob.id.to_string())])
        .await
        .assert_redirect();

    let hung_up = broadcasts.broadcast_named("voice-hangup");
    assert_eq!(hung_up.len(), 2);
    assert_eq!(hung_up[0].channels, [format!("private-users.{}", ada.id)]);
    assert_eq!(hung_up[0].payload, json!({ "userId": bob.id.to_string() }));
    assert_eq!(hung_up[1].channels, [format!("private-users.{}", bob.id)]);
    app.put(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await
        .assert_json(json!({ "peers": [] }));
    app.post(signals(&room))
        .acting_as(&bob)
        .json(json!({ "from": BOB_TAB, "user_id": ada.id, "to": ADA_TAB, "signal": { "type": "mute", "muted": true } }))
        .await
        .assert_invalid(&["user_id"]);

    Ok(())
}

#[laravel::test]
async fn a_block_outweighs_a_leftover_friendship(app: Application) -> laravel::Result<()> {
    let (room, ada, bob, _) = room_with_friends().await?;
    befriend(&bob, &ada).await?;
    create!(UserBlock {
        user_id: bob.id,
        blocked_id: ada.id,
    })
    .await?;
    app.post(voice(&room))
        .acting_as(&bob)
        .json(json!({ "peer": BOB_TAB }))
        .await
        .assert_ok();

    app.post(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await
        .assert_json(json!({ "peers": [] }));
    app.post(signals(&room))
        .acting_as(&ada)
        .json(json!({ "from": ADA_TAB, "user_id": bob.id, "to": BOB_TAB, "signal": { "type": "mute", "muted": true } }))
        .await
        .assert_invalid(&["user_id"]);

    Ok(())
}

#[laravel::test]
async fn signals_need_both_tabs_in_voice(app: Application) -> laravel::Result<()> {
    let (room, ada, bob, _) = room_with_friends().await?;
    let signal = |from: &str, to: &str| json!({ "from": from, "user_id": bob.id, "to": to, "signal": { "type": "candidates", "candidates": [] } });

    app.post(signals(&room))
        .acting_as(&ada)
        .json(signal(ADA_TAB, BOB_TAB))
        .await
        .assert_status(409);

    app.post(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await
        .assert_ok();
    app.post(signals(&room))
        .acting_as(&ada)
        .json(signal(ADA_TAB, BOB_TAB))
        .await
        .assert_status(410);

    Ok(())
}

#[laravel::test]
async fn oversized_signals_are_rejected(app: Application) -> laravel::Result<()> {
    let (room, ada, bob, _) = room_with_friends().await?;

    app.post(signals(&room))
        .acting_as(&ada)
        .json(json!({ "from": ADA_TAB, "user_id": bob.id, "to": BOB_TAB, "signal": { "sdp": "x".repeat(7000) } }))
        .await
        .assert_invalid(&["signal"]);

    Ok(())
}

#[laravel::test]
async fn another_tab_takes_over_voice(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, ada, _, _) = room_with_friends().await?;

    for tab in [ADA_TAB, ADA_OTHER_TAB] {
        app.post(voice(&room))
            .acting_as(&ada)
            .json(json!({ "peer": tab }))
            .await
            .assert_ok();
    }

    let replaced = broadcasts.broadcast_named("voice-replaced");
    assert_eq!(replaced[0].channels, [format!("private-users.{}", ada.id)]);
    assert_eq!(replaced[0].payload, json!({ "room": room.code, "peer": ADA_TAB }));

    app.put(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await
        .assert_status(409);
    app.put(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_OTHER_TAB }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn leaving_voice_tells_the_room(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let (room, ada, bob, _) = room_with_friends().await?;
    app.post(voice(&room))
        .acting_as(&bob)
        .json(json!({ "peer": BOB_TAB }))
        .await
        .assert_ok();

    app.delete(voice(&room))
        .acting_as(&bob)
        .json(json!({ "peer": BOB_TAB }))
        .await
        .assert_no_content();

    let announced = broadcasts.broadcast_named("voice");
    assert_eq!(
        announced[1].payload,
        json!({ "userId": bob.id.to_string(), "inVoice": false })
    );
    app.post(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await
        .assert_json(json!({ "peers": [] }));

    Ok(())
}

#[laravel::test]
async fn the_heartbeat_lists_friends_still_talking(app: Application) -> laravel::Result<()> {
    let (room, ada, bob, _) = room_with_friends().await?;
    for (user, tab) in [(&ada, ADA_TAB), (&bob, BOB_TAB)] {
        app.post(voice(&room))
            .acting_as(user)
            .json(json!({ "peer": tab }))
            .await
            .assert_ok();
    }

    app.put(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await
        .assert_json(json!({ "peers": [{ "userId": bob.id.to_string(), "peer": BOB_TAB }] }));

    app.travel(40.seconds());
    app.put(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await;
    app.travel(10.seconds());

    app.put(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await
        .assert_ok()
        .assert_json_count_at("peers", 0);

    Ok(())
}

#[laravel::test]
async fn voice_drops_out_without_a_heartbeat(app: Application) -> laravel::Result<()> {
    let (room, ada, bob, _) = room_with_friends().await?;
    app.post(voice(&room))
        .acting_as(&bob)
        .json(json!({ "peer": BOB_TAB }))
        .await
        .assert_ok();

    app.travel(1.minute());

    app.post(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await
        .assert_json(json!({ "peers": [] }));

    Ok(())
}

fn app_with_turn() -> Application {
    app::testing::configure()
        .with_envs([
            ("VOICE_ICE_SERVERS", r#"[{"urls":"stun:turn.example.com:3478"}]"#),
            ("VOICE_TURN_URLS", r#"["turn:turn.example.com:3478?transport=udp"]"#),
            ("VOICE_TURN_SECRET", "north-wind"),
        ])
        .create()
}

#[laravel::test(app = app_with_turn)]
async fn turn_credentials_are_signed_per_user(app: Application) -> laravel::Result<()> {
    let (room, ada, _, _) = room_with_friends().await?;
    app.travel_to("2026-01-01T00:00:00Z".parse::<laravel::time::Timestamp>().unwrap());

    let response = app
        .post(voice(&room))
        .acting_as(&ada)
        .json(json!({ "peer": ADA_TAB }))
        .await;

    let expires = 1_767_225_600 + 24 * 60 * 60;
    response.assert_ok().assert_json(json!({
        "iceServers": [
            { "urls": "stun:turn.example.com:3478" },
            { "urls": ["turn:turn.example.com:3478?transport=udp"], "username": format!("{expires}:{}", ada.id) },
        ],
    }));
    let credential = response.json()["iceServers"][1]["credential"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(credential.len(), 28, "a base64 HMAC-SHA1");
    assert!(!response.text().contains("north-wind"));

    Ok(())
}
