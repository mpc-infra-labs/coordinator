use crate::proto::chain_processor::BroadcastEvmTxRequest;
use crate::proto::chain_processor_client::ChainProcessorClient;
use anyhow::Result;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::debug;

pub async fn broadcast(
    chain_processor: &Arc<Mutex<ChainProcessorClient>>,
    tx_id: &str,
    r: &str,
    s: &str,
    v: u32,
) -> Result<()> {
    debug!("broadcast::broadcast tx_id={}", tx_id);
    let mut client = chain_processor.lock().await;
    let req = BroadcastEvmTxRequest {
        tx_id: tx_id.to_string(),
        r: r.to_string(),
        s: s.to_string(),
        v,
    };
    client
        .broadcast_evm_tx(req)
        .await
        .map_err(|e| anyhow::anyhow!("broadcast failed: {}", e))?;
    debug!("broadcast::broadcast done tx_id={}", tx_id);
    Ok(())
}
