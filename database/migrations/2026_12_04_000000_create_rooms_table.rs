use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rooms", |table| {
            table.id();
            table.string("code").length(4).unique();
            table.jsonb("state");
            table.big_integer("version").default(0);
            table.jsonb("last_events").default("[]");
            table.jsonb("waitlist").default("[]");
            table.timestamp("deadline_at").nullable();
            table.timestamps();

            table.index(["updated_at"]);
        })
        .await
}
