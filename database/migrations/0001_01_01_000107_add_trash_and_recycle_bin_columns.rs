use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("assets", |table| {
            table
                .foreign_uuid("deleted_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.timestamp("purge_after").nullable();
            table.index("deleted_at");
            table.index(["workspace_id", "deleted_at"]);
        })
        .await?;

    tx.schema()
        .alter("datasets", |table| {
            table.timestamp("deleted_at").nullable();
            table
                .foreign_uuid("deleted_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.timestamp("purge_after").nullable();
            table.index("deleted_at");
        })
        .await?;

    tx.schema()
        .create("trash_policies", |table| {
            table.foreign_uuid("workspace_id").primary().constrained().cascade_on_delete();
            table.boolean("auto_purge").default(false);
            table.integer("retention_days").default(30);
            table.timestamp("updated_at").use_current();
            table
                .foreign_uuid("updated_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
        })
        .await
}
