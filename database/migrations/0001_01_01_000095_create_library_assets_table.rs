use laravel::db::Transaction;
use laravel::str::Uuid;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("library_assets", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table.uuid("project_id").default(Uuid::nil());
            table
                .foreign_uuid("uploaded_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.string("name").length(255);
            table.string("original_name").length(255);
            table.string("mime_type").length(127);
            table.big_integer("size_bytes");
            table.string("sha256").length(64);
            table.text("storage_path");
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();
            table.timestamp("deleted_at").nullable();

            table.index(["workspace_id", "deleted_at"]);
            table.index(["workspace_id", "project_id"]);
        })
        .await
}
