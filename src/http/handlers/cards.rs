use laravel::inertia::{self, Page, props};

/// A local test sheet of every card at the sizes the game draws them, for checking new art.
pub async fn index() -> laravel::Result<Page> {
    if !laravel::config().app.env.is_local() {
        laravel::abort!(404);
    }

    Ok(inertia::render("Cards", props! {}))
}
