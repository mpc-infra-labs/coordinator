mod assemble;
mod errors;
mod idempotency;
mod persist;
mod response;
mod validate;

use crate::common::chain_crypto_config::resolve_chain_config;
use crate::models::account;
use crate::models::account_chain;
use crate::proto::chain_processor_client::ChainProcessorClient;
use crate::proto::coordinator::{CreateTxRequest, CreateTxResponse};
use crate::services::rabbitmq;

use anyhow::Result;
use lapin::Channel;
use sea_orm::DatabaseConnection;
use std::str::FromStr;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::debug;
use uuid::Uuid;

pub async fn create_tx(
    db: &DatabaseConnection,
    chain_processor: Arc<Mutex<ChainProcessorClient>>,
    mq_channel: &Channel,
    queue_tx_pending: &str,
    request: CreateTxRequest,
) -> Result<CreateTxResponse> {
    validate::validate_request(&request)?;
    debug!(
        "CreateTx validated request: order_no={}, account_id={}",
        request.order_no, request.account_id
    );

    if let Some(existing) = idempotency::find_existing_tx(db, &request.order_no).await? {
        debug!(
            "CreateTx idempotent hit, returning existing tx for order_no={}",
            request.order_no
        );
        return Ok(existing);
    }
    debug!(
        "CreateTx idempotent miss, no existing tx for order_no={}",
        request.order_no
    );

    let account_id = Uuid::from_str(request.account_id.trim())
        .map_err(|_| tonic::Status::invalid_argument("account_id must be a valid UUID"))?;
    debug!("CreateTx parsed account_id={}", account_id);

    let account = account::Entity::get_by_id(db, account_id)
        .await
        .map_err(errors::internal)?
        .ok_or_else(|| tonic::Status::invalid_argument("account not found"))?;
    debug!("CreateTx loaded account: id={}", account.id);

    let chain_id = i64::try_from(request.chain_id)
        .map_err(|_| tonic::Status::invalid_argument("chain_id is out of range for BIGINT"))?;
    let enabled = account_chain::Entity::is_enabled(db, account.id, chain_id)
        .await
        .map_err(errors::internal)?;
    if !enabled {
        return Err(
            tonic::Status::failed_precondition("account not enabled for this chain").into(),
        );
    }

    resolve_chain_config(request.chain_id).map_err(errors::invalid_argument)?;
    debug!(
        "CreateTx resolved chain config for chain_id={}",
        request.chain_id
    );

    let assemble_resp = assemble::assemble_tx(&chain_processor, &request, &account).await?;
    debug!(
        "CreateTx assembled tx from chain_processor: tx_id={}, order_no={}",
        assemble_resp.tx_id, assemble_resp.order_no
    );
    let tx = persist::persist_tx(db, &assemble_resp).await?;
    debug!(
        "CreateTx persisted transaction: tx_id={}, order_no={}",
        tx.tx_id, tx.order_no
    );

    rabbitmq::publish_pending_tx(mq_channel, queue_tx_pending, &tx.tx_id).await?;
    debug!(
        "CreateTx published tx to pending queue: tx_id={}",
        tx.tx_id
    );

    Ok(response::from_model(&tx))
}

