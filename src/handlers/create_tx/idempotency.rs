use super::response;
use crate::models::transaction::Entity as TransactionEntity;
use crate::proto::coordinator::CreateTxResponse;
use anyhow::Result;
use sea_orm::DatabaseConnection;

pub async fn find_existing_tx(
    db: &DatabaseConnection,
    order_no: &str,
) -> Result<Option<CreateTxResponse>> {
    let model = TransactionEntity::get_by_order_no(db, order_no)
        .await
        .map_err(anyhow::Error::from)?;
    Ok(model.map(|m| response::from_model(&m)))
}

