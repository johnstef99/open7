use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::head::{Head, Robots};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::routing::resource;

use crate::http::handlers::{
    account, blocks, cards, friends, guest_session, how_to_play, passwords, play, players, privacy, push_subscription,
    quick_match, rankings, registration, robots, rooms, session, sitemap, terms, verification,
};

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        // Signed-out visitors to `/` land here, so it doubles as the game's front page.
        route
            .get("/login", session::create)
            .with_head(public().title("Free push-your-luck card game online"));
        route.post("/login", session::store);
        route.get("/guest", guest_session::create).with_head(
            public()
                .title("Play as guest")
                .description("Jump into a game of Open7 without signing up. Pick a name and play."),
        );
        route
            .post("/guest", guest_session::store)
            .middleware(Throttle::per_hour(10).bucket("guest"));
        route.get("/register", registration::create).with_head(
            public()
                .title("Create an account")
                .description("Sign up for Open7 to keep your friends, rankings, and games across devices."),
        );
        route
            .post("/register", registration::store)
            .middleware(Throttle::per_hour(10).bucket("register"));

        route.get("/forgot-password", passwords::create);
        route
            .post("/forgot-password", passwords::store)
            .middleware(Throttle::per_minute(5).bucket("forgot-password"));
        route.get("/reset-password/{token}", passwords::edit);
        route
            .post("/reset-password", passwords::update)
            .middleware(Throttle::per_minute(10).bucket("reset-password"));
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", session::destroy);

        route.get("/verify-email", verification::notice);
        route
            .post("/verify-email", verification::resend)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", verification::verify)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));

        // Reachable before verifying, so a mistyped email can be fixed.
        resource!(account::{edit, update, destroy}).single();
        route
            .put("/account/password", account::password::update)
            .middleware(Throttle::per_minute(6).bucket("password"));
        route
            .post("/account/registration", account::registration::store)
            .middleware(Throttle::per_hour(10).bucket("register"));
    });

    route
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .group(|route| {
            route.get("/", rooms::index);

            resource!(quick_match::{store}).middleware(Throttle::per_minute(10).bucket("quick-match"));
            resource!(rooms::{store}).middleware(Throttle::per_minute(5).bucket("new-rooms"));
            resource!(rooms::{show});
            resource!(rooms::seat).single();
            resource!(rooms::settings).single();
            resource!(rooms::bots::{store, destroy});
            resource!(rooms::game).single();
            resource!(rooms::moves::{store}).middleware(Throttle::per_minute(120).bucket("moves"));
            // Like most games: a quick burst, then one every two seconds. The room page mirrors this as a cooldown.
            resource!(rooms::reactions::{store}).middleware(Throttle::per(3, 6.seconds()).bucket("reactions"));
            resource!(rooms::presence)
                .single()
                .middleware(Throttle::per_minute(20).bucket("presence"));
            resource!(rooms::voice)
                .single()
                .middleware(Throttle::per_minute(30).bucket("voice"));
            // Each call trickles a dozen or so network candidates, and a tab may call several friends at once.
            resource!(rooms::signals::{store}).middleware(Throttle::per_minute(600).bucket("voice-signals"));
            resource!(rooms::invitations::{store}).middleware(Throttle::per_minute(10).bucket("invitations"));

            resource!(friends::{index, store, update, destroy}).middleware(Throttle::per_minute(30).bucket("friends"));
            resource!(blocks::{store, destroy}).middleware(Throttle::per_minute(30).bucket("blocks"));
            resource!(players::{show});
            resource!(push_subscription).single();
            resource!(rankings::{index});
        });

    // Readable by anyone, signed in or not, since sign-up links to them.
    resource!(how_to_play::{show})
        .single()
        .with_head(public().title("How to play").description(
            "The rules of Open7: hit to draw a card, stay to bank your points, and bust if you draw a number twice. \
             Covers scoring, action cards, and the Classic, Vengeance, and Mixed decks.",
        ));
    // The service worker keeps a copy of this page, so it has to work signed out and without a connection.
    resource!(play::{show})
        .single()
        .with_head(public().title("Play offline").description(
            "Play Open7 against bots or pass one device around the table. Works without an internet connection.",
        ));
    resource!(privacy::{show})
        .single()
        .with_head(public().title("Privacy policy"));
    resource!(terms::{show}).single().with_head(public().title("Terms"));

    route.get("/robots.txt", robots::show);
    route.get("/sitemap.xml", sitemap::show);

    // A local-only test sheet of the card art.
    resource!(cards::{index});

    route.fallback(async || laravel::abort(404));
}

/// Search engines may list these pages; every other page defaults to `noindex`.
fn public() -> Head {
    Head::new().robots([Robots::Index, Robots::Follow])
}
