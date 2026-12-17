use laravel::db::{AssertSqlSafe, Transaction};
use laravel::str::Uuid;
use sha2::{Digest, Sha256};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("submissions", |table| {
            table.string("ticket_hash").length(64).nullable();
            table.timestamp("checked_in_at").nullable();
            table.timestamp("ticket_revoked_at").nullable();
            table.index("ticket_hash");
        })
        .await?;

    let rows = tx
        .query(
            "SELECT id, ticket_token FROM submissions
             WHERE ticket_token IS NOT NULL AND ticket_token <> '' AND ticket_hash IS NULL",
        )
        .select()
        .await?;
    for row in rows {
        let id = row.try_get::<Uuid>("id")?;
        let token = row.try_get::<String>("ticket_token")?;
        let ticket_hash = hex::encode(Sha256::digest(token.as_bytes()));
        // Raw transaction SQL is not placeholder-translated; both values are fixed-format safe literals.
        tx.query(AssertSqlSafe(format!(
            "UPDATE submissions SET ticket_hash = '{ticket_hash}' WHERE id = '{id}'"
        )))
        .statement()
        .await?;
    }

    Ok(())
}
