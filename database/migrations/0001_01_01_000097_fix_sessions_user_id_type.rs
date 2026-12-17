use laravel::db::{Driver, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.driver() == Driver::Postgres {
        tx.query("ALTER TABLE sessions ALTER COLUMN user_id TYPE uuid USING NULL::uuid")
            .statement()
            .await?;
    }
    Ok(())
}
