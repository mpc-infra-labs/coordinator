mod pending_retry;

use crate::proto::ChainProcessorClient;
use anyhow::Result;
use lapin::Channel;
use sea_orm::DatabaseConnection;
use std::sync::Arc;

pub async fn spawn(
    db: DatabaseConnection,
    mq_channel: Arc<Channel>,
    queue_tx_pending: String,
    chain_processor_url: String,
    queue_tx_notification: String,
    pending_retry_interval_secs: u64,
) -> Result<()> {
    let chain_processor = ChainProcessorClient::connect(&chain_processor_url).await?;
    tokio::spawn(async move {
        if let Err(e) = pending_retry::run_loop(
            db,
            mq_channel,
            queue_tx_pending,
            chain_processor,
            queue_tx_notification,
            pending_retry_interval_secs,
        )
        .await
        {
            tracing::error!("scheduler pending_retry error: {}", e);
        }
    });
    Ok(())
}
