use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, ImageType, OgImage, OgType, Robots, TwitterCard};
use laravel::inertia::props;
use laravel::prelude::*;
use laravel::rate_limit::TooManyAttempts;
use laravel::{Application, inertia, model};
use sentry::integrations::tracing::{ErrorLayer, LogLayer};
use sentry::protocol::Context;
use sentry::{ClientInitGuard, ClientOptions, IntoDsn};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::LevelFilter;

use crate::config::services::{Mailpit, Sentry};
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
        .with_logging(|logging, _| {
            logging.layer(ErrorLayer::new().with_filter(LevelFilter::ERROR));
            logging.layer(LogLayer::new().with_filter(LevelFilter::INFO));
        })
        .with_services(|app| {
            app.singleton(|app| async move {
                let config = app.config();
                let mut options = ClientOptions::new()
                    .environment(config.app.env.as_str().to_owned())
                    .maybe_release(sentry::release_name!())
                    .before_send(|event| (!is_logged_panic(&event)).then_some(event));
                options.dsn = config.section::<Sentry>().dsn.as_deref().into_dsn()?;

                Ok(sentry::init(options))
            });
            app.mail().extend("mailpit", async |app, _mailer| {
                let url = app.config().section::<Mailpit>().url.clone();

                Ok(MailpitTransport { url })
            });
        })
        .with_head(|head, config| {
            // Pages behind a login stay out of search results; the public ones opt in on their routes.
            head.defaults(
                Head::new()
                    .description(
                        "Open7 is a free push-your-luck card game. Draw cards, stay before you bust, and play online \
                         with friends or bots, right in your browser.",
                    )
                    .canonical()
                    .robots([Robots::NoIndex, Robots::Follow])
                    .og_type(OgType::Website)
                    .og_site_name(&config.app.name)
                    .og_locale("en_US")
                    .og_image(
                        OgImage::new("/assets/share.jpg")
                            .mime(ImageType::Jpeg)
                            .size(1200, 630)
                            .alt("Open7: a fanned hand of cards next to the game's name"),
                    )
                    .twitter_card(TwitterCard::SummaryLargeImage),
            );
            head.errors(Head::new().robots([Robots::NoIndex, Robots::Follow]));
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
        // Sentry is set up here rather than in `main` so it reads `.env` and catches panics in handlers.
        .booted(|app| async move { app.resolve::<ClientInitGuard>().await.map(drop) })
}

/// Sentry's panic hook already reports panics with a stack trace, so drop the copy Laravel logs at `error`.
fn is_logged_panic(event: &sentry::protocol::Event) -> bool {
    let Some(Context::Other(fields)) = event.contexts.get("Rust Tracing Fields") else {
        return false;
    };

    event.logger.as_deref() == Some("laravel::errors")
        && fields.get("type").and_then(|kind| kind.as_str()) == Some("laravel::errors::panic::Panic")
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
