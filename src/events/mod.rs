use laravel::event::Event;

/// Tells everyone in a room to refresh their view of the game.
#[derive(Event)]
#[event(broadcast(presence = "rooms.{code}", immediately))]
pub struct RoomUpdated {
    pub code: String,
}

/// Tells lobby browsers the list of open rooms changed.
#[derive(Event)]
#[event(broadcast(private = "lobby", immediately))]
pub struct LobbyUpdated;
