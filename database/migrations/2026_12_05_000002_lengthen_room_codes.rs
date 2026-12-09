use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("rooms", |table| {
            table.string("code").length(8).change();
        })
        .await?;

    tx.schema()
        .alter("games", |table| {
            table.string("room_code").length(8).change();
        })
        .await
}
