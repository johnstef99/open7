use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;
use laravel::routing::resource;

use crate::http::handlers::{
    account, blocks, cards, friends, guest_session, how_to_play, passwords, players, privacy, push_subscription,
    quick_match, rankings, registration, rooms, session, terms, verification,
};

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", session::create);
        route.post("/login", session::store);
        route.get("/guest", guest_session::create);
        route
            .post("/guest", guest_session::store)
            .middleware(Throttle::per_hour(10).bucket("guest"));
        route.get("/register", registration::create);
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
    resource!(how_to_play::{show}).single();
    resource!(privacy::{show}).single();
    resource!(terms::{show}).single();

    // A local-only test sheet of the card art.
    resource!(cards::{index});

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
