use crate::models::account::{Entity as AccountEntity, Model as Account};
use anyhow::Result;
use sea_orm::DatabaseConnection;

pub async fn find_existing_account(
    db: &DatabaseConnection,
    order_no: &str,
) -> Result<Option<Account>> {
    AccountEntity::get_by_order_no(db, order_no)
        .await
        .map_err(Into::into)
}
