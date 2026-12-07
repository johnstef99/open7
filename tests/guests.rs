use app::actions::rooms;
use app::game::{LobbyOptions, Phase};
use app::http::handlers::rooms as handlers;
use app::models::{GameResult, Room, User};
use laravel::auth::VerificationEmail;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn anyone_can_play_as_a_guest(app: Application) -> laravel::Result<()> {
    app.get("/guest").await.assert_ok();
    app.post("/guest")
        .form([("name", "  Ada  ")])
        .await
        .assert_redirect_to("/")
        .assert_authenticated();

    let guest = User::query().first_or_fail().await?;
    assert_eq!(guest.name, "Ada");
    assert!(guest.is_guest());

    app.get("/").acting_as(&guest).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn guests_go_on_to_the_page_they_asked_for(app: Application) -> laravel::Result<()> {
    let asked = app.get("/rankings").await;
    asked.assert_redirect_to("/login");

    app.post("/guest")
        .with_cookies_from(&asked)
        .form([("name", "Ada")])
        .await
        .assert_redirect_to("/rankings");

    Ok(())
}

#[laravel::test]
async fn guests_need_a_name(app: Application) {
    app.post("/guest")
        .form([("name", "A")])
        .await
        .assert_invalid(&["name"])
        .assert_guest();
}

#[laravel::test]
async fn guests_cannot_log_in_with_a_password(app: Application) -> laravel::Result<()> {
    let guest = User::factory().guest().create().await?;

    app.post("/login")
        .form([("email", guest.email.as_str()), ("password", "")])
        .await
        .assert_invalid(&["password"])
        .assert_guest();
    app.post("/login")
        .form([("email", guest.email.as_str()), ("password", "password")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn guests_can_save_their_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let guest = User::factory().guest().create().await?;

    app.post("/account/registration")
        .acting_as(&guest)
        .form([
            ("email", "Ada@Example.com"),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "correct-horse-battery"),
        ])
        .await
        .assert_redirect_to("/verify-email");

    let user = User::find_or_fail(guest.id).await?;
    assert!(!user.is_guest());
    assert_eq!(user.email, "ada@example.com");
    assert_eq!(user.email_verified_at, None);
    assert_eq!(mail.queued::<VerificationEmail>().len(), 1);

    app.post("/login")
        .form([("email", "ada@example.com"), ("password", "correct-horse-battery")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn saving_the_account_keeps_the_guest_signed_in(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let started = app.post("/guest").form([("name", "Ada")]).await;

    app.post("/account/registration")
        .with_cookies_from(&started)
        .form([
            ("email", "ada@example.com"),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "correct-horse-battery"),
        ])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn a_second_save_cannot_overwrite_the_first(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let guest = User::factory().guest().create().await?;
    let save = |email: &'static str, password: &'static str| {
        app.post("/account/registration").acting_as(&guest).form([
            ("email", email),
            ("password", password),
            ("password_confirmation", password),
        ])
    };

    save("ada@example.com", "correct-horse-battery")
        .await
        .assert_redirect_to("/verify-email");
    save("bob@example.com", "another-long-password")
        .await
        .assert_not_found();

    assert_eq!(User::find_or_fail(guest.id).await?.email, "ada@example.com");
    app.post("/login")
        .form([("email", "ada@example.com"), ("password", "correct-horse-battery")])
        .await
        .assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn members_cannot_register_again(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/account/registration")
        .acting_as(&user)
        .form([
            ("email", "other@example.com"),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "correct-horse-battery"),
        ])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_set_an_email_through_their_details(app: Application) -> laravel::Result<()> {
    let guest = User::factory().guest().create().await?;

    app.put("/account")
        .acting_as(&guest)
        .form([("name", "Ada"), ("email", "ada@example.com")])
        .await
        .assert_not_found();

    assert_eq!(User::find_or_fail(guest.id).await?.email, guest.email);

    Ok(())
}

#[laravel::test]
async fn logging_out_deletes_a_guest_and_gives_up_their_seats(app: Application) -> laravel::Result<()> {
    let ada = User::factory().create().await?;
    let guest = User::factory().guest().create().await?;
    let room = rooms::join(&rooms::open(&ada, &LobbyOptions::default(), false).await?, &guest).await?;

    app.post("/logout")
        .acting_as(&guest)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.assert_model_missing(&guest).await;
    assert_eq!(Room::find_or_fail(room.id).await?.state.players.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_game_a_guest_left_still_finishes(app: Application) -> laravel::Result<()> {
    let host = User::factory().create().await?;
    let guest = User::factory().guest().create().await?;
    let room = rooms::join(&rooms::open(&host, &LobbyOptions::default(), false).await?, &guest).await?;
    rooms::start(&room, &host).await?;

    app.post("/logout").acting_as(&guest).await.assert_redirect_to("/login");
    app.assert_model_missing(&guest).await;

    let mut room = Room::find_or_fail(room.id).await?;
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
    assert_eq!(GameResult::query().count().await?, 1);

    Ok(())
}
