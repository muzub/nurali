use laravel::db::{Driver, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("issued_documents", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("asset_id")
                .references("assets")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("submission_id")
                .references("submissions")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("document_template_id")
                .nullable()
                .references("document_templates")
                .column("id")
                .null_on_delete();
            table.text("template_name");
            table.text("letter_number");
            table.text("letter_date");
            table.text("issue_city").default("");
            table.text("signer_name").default("");
            table.text("signer_nip").default("");
            table.text("signer_title").default("");
            table.string("format").length(16);
            table
                .foreign_uuid("issued_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.text("issued_by_name");
            table.timestamp("issued_at").use_current();
            table.jsonb("metadata").default("{}");
        })
        .await?;

    tx.query(
        "CREATE INDEX idx_issued_documents_ws_submission
         ON issued_documents (workspace_id, submission_id, issued_at DESC)",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE INDEX idx_issued_documents_ws_asset
         ON issued_documents (workspace_id, asset_id, issued_at DESC)",
    )
    .statement()
    .await?;

    let sql = match tx.driver() {
        Driver::Postgres => {
            "CREATE UNIQUE INDEX uq_issued_documents_workspace_letter_number ON issued_documents (workspace_id, lower(btrim(letter_number)))"
        }
        Driver::Sqlite => {
            "CREATE UNIQUE INDEX uq_issued_documents_workspace_letter_number ON issued_documents (workspace_id, lower(trim(letter_number)))"
        }
        _ => {
            "CREATE UNIQUE INDEX uq_issued_documents_workspace_letter_number ON issued_documents (workspace_id, letter_number)"
        }
    };
    tx.query(sql).statement().await?;

    Ok(())
}
