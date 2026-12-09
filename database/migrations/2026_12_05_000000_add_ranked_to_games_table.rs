use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("games", |table| {
            table.boolean("ranked").default(false);

            table.index(["ranked", "created_at"]);
        })
        .await?;

    tx.query(
        "UPDATE games SET ranked = (SELECT count(*) >= 2 FROM game_results r WHERE r.game_id = games.id)",
    )
    .statement()
    .await?;

    Ok(())
}
