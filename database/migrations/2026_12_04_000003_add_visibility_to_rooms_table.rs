use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("rooms", |table| {
            table.boolean("is_public").default(false);
            table.timestamp("starts_at").nullable();

            table.index(["is_public"]);
        })
        .await
}
