use laravel::inertia::{self, Page};

/// Games against bots and pass-and-play games, which run in the browser so they work offline.
pub async fn show() -> Page {
    inertia::render("Play", ())
}
