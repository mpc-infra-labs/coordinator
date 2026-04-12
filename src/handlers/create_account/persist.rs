use super::errors;
use crate::models::account::{self, CreateAccountRecordParams, Model as AccountModel};
use crate::models::account_chain;
use crate::proto::coordinator::CreateAccountRequest;
use crate::types::{ChainCryptoConfig, KeyResult};
use anyhow::Result;
use sea_orm::DatabaseConnection;
use uuid::Uuid;

pub async fn persist_account(
    db: &DatabaseConnection,
    request: &CreateAccountRequest,
    account_id: Uuid,
    config: &ChainCryptoConfig,
    key_result: &KeyResult,
    execution_id_aux: Option<String>,
    creation_status: &str,
) -> Result<AccountModel> {
    let params = CreateAccountRecordParams {
        id: account_id,
        order_no: request.order_no.clone(),
        curve: config.curve.as_str().to_string(),
        algorithm: config.algorithm.as_str().to_string(),
        key_id: key_result.key_id.clone(),
        execution_id: key_result.execution_id.clone(),
        execution_id_aux,
        creation_status: creation_status.to_string(),
        address: key_result.address.clone(),
        public_key: key_result.public_key.clone(),
    };

    let existed = account::Entity::get_by_order_no(db, &request.order_no)
        .await
        .map_err(errors::map_database_error)?;

    let model = account::Entity::upsert_record(db, params)
        .await
        .map_err(errors::map_database_error)?;

    if existed.is_none() {
        account_chain::Entity::insert_default_enabled_chains(db, model.id)
            .await
            .map_err(errors::map_database_error)?;
    }

    Ok(model)
}

pub async fn update_account_to_completed(
    db: &DatabaseConnection,
    order_no: &str,
) -> Result<AccountModel> {
    account::Entity::update_creation_status_to_completed(db, order_no)
        .await
        .map_err(errors::map_database_error)
}
