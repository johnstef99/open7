use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::inertia::props;
use laravel::prelude::*;
use laravel::rate_limit::TooManyAttempts;
use laravel::{Application, inertia, model};

use crate::config::services::Mailpit;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::mail::MailpitTransport;
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, _| {
            config.mail.add_mailer("mailpit", MailerConfig::custom("mailpit"));
        })
        .with_services(|app| {
            app.mail().extend("mailpit", async |app, _mailer| {
                let url = app.config().section::<Mailpit>().url.clone();

                Ok(MailpitTransport { url })
            });
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_errors(|errors, _| {
            // Players hit limits like the sign-up one from a shared network, so the page says how long to wait.
            errors.render(|error: &TooManyAttempts, request, status| {
                let page = request.inertia()?.render(
                    "Error",
                    props! { error => props! { status => status.as_u16(), message => wait_message(error) } },
                );

                Some((status, page).into_response())
            });
        })
        .with_middleware(|middleware, _| {
            // In production the app is reachable only through the nginx on the same host.
            middleware.trust_proxies(["*"]);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

fn wait_message(error: &TooManyAttempts) -> String {
    let seconds = error.retry_after().as_secs().max(1);
    let wait = match seconds {
        1 => "a second".to_owned(),
        2..60 => format!("{seconds} seconds"),
        _ => match seconds.div_ceil(60) {
            1 => "a minute".to_owned(),
            minutes => format!("{minutes} minutes"),
        },
    };

    format!("Too many tries from this network. Try again in {wait}.")
}

pub fn create() -> Application {
    configure().create()
}
