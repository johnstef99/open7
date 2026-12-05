use app::models::User;
use laravel::auth::VerificationEmail;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn anyone_can_register_and_is_asked_to_verify_their_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.post("/register")
        .form([
            ("name", "Ada"),
            ("email", "Ada@Example.com"),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "correct-horse-battery"),
        ])
        .await
        .assert_redirect_to("/verify-email")
        .assert_authenticated();

    app.assert_database_has("users", json!({ "name": "Ada", "email": "ada@example.com" }))
        .await;
    assert_eq!(mail.queued::<VerificationEmail>().len(), 1);

    Ok(())
}

#[laravel::test]
async fn registration_rejects_a_taken_email(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/register")
        .form([
            ("name", "Ada"),
            ("email", user.email.as_str()),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "correct-horse-battery"),
        ])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn users_log_in_with_their_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "wrong")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn users_can_log_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn unverified_users_verify_their_email_before_playing(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    app.get("/").acting_as(&user).await.assert_redirect_to("/verify-email");
    app.post("/quick-match")
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");

    app.post("/verify-email").acting_as(&user).await.assert_redirect();
    let emails = mail.queued::<VerificationEmail>();
    let link = &emails[0].mailable().url;

    app.get(link).acting_as(&user).await.assert_redirect_to("/");
    let user = User::find_or_fail(user.id).await?;
    app.get("/").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn too_many_sign_ups_say_how_long_to_wait(app: Application) {
    for _ in 0..10 {
        app.post("/register").form([("name", "")]).await;
    }

    app.post("/register")
        .form([("name", "")])
        .await
        .assert_status(429)
        .assert_inertia()
        .component("Error")
        .equals("error.status", 429)
        .equals(
            "error.message",
            "Too many tries from this network. Try again in 6 minutes.",
        );
}
