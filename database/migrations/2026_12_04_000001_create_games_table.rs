use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("games", |table| {
            table.id();
            table.string("room_code").length(4);
            table.string("mode");
            table.integer("target_score");
            table.jsonb("variant_rules");
            table.foreign_id("winner_id").nullable().references("users").null_on_delete();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("game_results", |table| {
            table.id();
            table.foreign_id("game_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.integer("final_score");
            table.integer("placement");
            table.boolean("won");
            table.timestamps();

            table.index(["user_id", "won"]);
        })
        .await
}
