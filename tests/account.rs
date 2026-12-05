use app::actions::rooms;
use app::game::LobbyOptions;
use app::models::{Room, User};
use laravel::auth::{ResetPasswordEmail, VerificationEmail};
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn forgotten_passwords_are_reset_by_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();
    app.post("/forgot-password")
        .form([("email", "nobody@example.com")])
        .await
        .assert_redirect();

    let emails = mail.queued::<ResetPasswordEmail>();
    assert_eq!(emails.len(), 1);
    let token = &emails[0].mailable().token;

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "brand-new-password"),
            ("password_confirmation", "brand-new-password"),
        ])
        .await
        .assert_redirect_to("/")
        .assert_authenticated();

    app.post("/logout").await;
    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "brand-new-password")])
        .await
        .assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn players_rename_themselves_and_reverify_a_new_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.put("/account")
        .acting_as(&user)
        .form([("name", "Ada"), ("email", user.email.as_str())])
        .await
        .assert_redirect();
    let renamed = User::find_or_fail(user.id).await?;
    assert_eq!(renamed.name, "Ada");
    assert!(renamed.email_verified_at.is_some());

    app.put("/account")
        .acting_as(&renamed)
        .form([("name", "Ada"), ("email", "ada@example.com")])
        .await
        .assert_redirect();
    let moved = User::find_or_fail(user.id).await?;
    assert_eq!(moved.email, "ada@example.com");
    assert!(moved.email_verified_at.is_none());
    assert_eq!(mail.queued::<VerificationEmail>().len(), 1);

    Ok(())
}

#[laravel::test]
async fn changing_the_password_needs_the_current_one(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/account/password")
        .acting_as(&user)
        .form([
            ("current_password", "wrong"),
            ("password", "brand-new-password"),
            ("password_confirmation", "brand-new-password"),
        ])
        .await
        .assert_invalid(&["current_password"]);
    app.put("/account/password")
        .acting_as(&user)
        .form([
            ("current_password", "password"),
            ("password", "brand-new-password"),
            ("password_confirmation", "brand-new-password"),
        ])
        .await
        .assert_redirect()
        .assert_valid(&["current_password"]);

    Ok(())
}

#[laravel::test]
async fn deleting_an_account_gives_up_its_seats(app: Application) -> laravel::Result<()> {
    let (ada, bob) = (User::factory().create().await?, User::factory().create().await?);
    let room = rooms::join(&rooms::open(&ada, &LobbyOptions::default(), false).await?, &bob).await?;

    app.delete("/account")
        .acting_as(&bob)
        .form([("password", "wrong")])
        .await
        .assert_invalid(&["password"]);
    app.delete("/account")
        .acting_as(&bob)
        .form([("password", "password")])
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.assert_model_missing(&bob).await;
    assert_eq!(Room::find_or_fail(room.id).await?.state.players.len(), 1);

    Ok(())
}
