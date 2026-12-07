mod inspire;

use laravel::schedule::{self, Schedule};

use crate::actions::{accounts, rooms};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .call(sweep_rooms)
        .name("sweep-rooms")
        .every_minute()
        .without_overlapping();

    schedule
        .call(prune_guests)
        .name("prune-guests")
        .daily()
        .without_overlapping();
}

pub async fn sweep_rooms() -> laravel::Result<()> {
    rooms::sweep().await
}

pub async fn prune_guests() -> laravel::Result<()> {
    accounts::prune_guests().await
}
