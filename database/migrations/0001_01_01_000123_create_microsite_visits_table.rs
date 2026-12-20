use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("microsite_visits", |table| {
            table
                .foreign_uuid("microsite_id")
                .references("microsites")
                .column("id")
                .cascade_on_delete();
            table.integer("version");
            table.big_integer("views").default(0);
            table.timestamp("updated_at").use_current();

            table.primary(["microsite_id", "version"]);
        })
        .await
}
