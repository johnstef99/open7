use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Bots {
    /// How long a bot pauses before its move, so people can follow the table. Zero plays bots instantly.
    #[env("BOT_THINKING_MS", default = 900)]
    pub thinking_ms: u64,
}
