use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("friendships", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("friend_id").references("users").cascade_on_delete();
            table.timestamp("accepted_at").nullable();
            table.timestamps();

            table.unique(["user_id", "friend_id"]);
            table.index(["friend_id"]);
        })
        .await
}
