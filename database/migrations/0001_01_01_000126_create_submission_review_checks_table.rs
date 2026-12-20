use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submission_review_checks", |table| {
            table
                .foreign_uuid("submission_id")
                .references("submissions")
                .column("id")
                .cascade_on_delete();
            table.string("criterion_id").length(64);
            table.string("result").length(32).default("unverified");
            table.jsonb("evidence").default("[]");
            table.text("note").default("");
            table
                .foreign_uuid("checked_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.timestamp("checked_at").use_current();
            table.big_integer("evidence_revision").default(0);
            table.boolean("invalidated").default(false);

            table.primary(["submission_id", "criterion_id"]);
        })
        .await
}
