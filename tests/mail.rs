use app::models::User;
use laravel::http::client;
use laravel::testing::prelude::*;

fn app_with_mailpit() -> Application {
    app::testing::configure()
        .with_envs([("MAIL_MAILER", "mailpit"), ("MAILPIT_URL", "http://mailpit.test")])
        .create()
}

#[laravel::test(app = app_with_mailpit)]
async fn development_email_is_delivered_to_mailpit(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("mailpit.test/*", json!({ "ID": "abc123" }));
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    http.assert_sent(|request| {
        let email = request.data();
        request.url() == "http://mailpit.test/api/v1/send"
            && email["To"][0]["Email"] == user.email.as_str()
            && email["Subject"].as_str().is_some_and(|subject| !subject.is_empty())
            && email["HTML"]
                .as_str()
                .is_some_and(|html| html.contains("reset-password") && html.contains("OPEN<span"))
    });

    Ok(())
}
