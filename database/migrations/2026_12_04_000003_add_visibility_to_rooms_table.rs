use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("rooms", |table| {
            table.boolean("is_public").default(false);
            table.timestamp("starts_at").nullable();

            table.index(["is_public"]);
        })
        .await
}
