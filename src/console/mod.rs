mod inspire;

use laravel::schedule::{self, Schedule};

use crate::actions::rooms;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .call(sweep_rooms)
        .name("sweep-rooms")
        .every_minute()
        .without_overlapping();
}

pub async fn sweep_rooms() -> laravel::Result<()> {
    rooms::sweep().await
}
