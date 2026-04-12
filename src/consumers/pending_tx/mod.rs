mod broadcast;
mod sign;
use crate::models::account::Entity as AccountEntity;
use crate::models::account_chain::Entity as AccountChainEntity;
use crate::models::transaction::Entity as TransactionEntity;
use crate::proto::chain_processor_client::ChainProcessorClient;
use crate::proto::cosigner_client::CosignerClient;
use crate::types::TransactionStatus;
use anyhow::Result;
use chrono::Utc;
use futures::StreamExt;
use lapin::{options::*, types::FieldTable, Channel};
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{debug, warn};

#[derive(serde::Deserialize)]
struct PendingTxMessage {
    tx_id: String,
}

pub async fn run_consume_loop(
    channel: Channel,
    db: DatabaseConnection,
    cosigner: Arc<CosignerClient>,
    chain_processor: Arc<Mutex<ChainProcessorClient>>,
    queue_tx_pending: &str,
) -> Result<()> {
    let mut consumer = channel
        .basic_consume(
            queue_tx_pending,
            "pending_tx_consumer",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await?;

    tracing::info!("pending_tx consumer started");

    while let Some(delivery) = consumer.next().await {
        let delivery = delivery?;
        debug!("pending_tx received message from queue");
        let tx_id = match parse_message(&delivery.data) {
            Ok(id) => id,
            Err(e) => {
                warn!("invalid pending_tx message: {}", e);
                let _ = delivery.ack(BasicAckOptions::default()).await;
                continue;
            }
        };
        debug!("pending_tx parsed tx_id={}", tx_id);

        match process_tx(&db, cosigner.as_ref(), &chain_processor, &tx_id).await {
            Ok(()) => {
                debug!(
                    "pending_tx process_tx success, acking message tx_id={}",
                    tx_id
                );
                let _ = delivery.ack(BasicAckOptions::default()).await;
            }
            Err(e) => {
                warn!("process tx {} failed: {}", tx_id, e);
                // requeue=true：消息回到队列，由下一次消费触发重试（sign 失败或 broadcast 失败都会重试）
                let _ = delivery
                    .nack(BasicNackOptions {
                        requeue: true,
                        ..BasicNackOptions::default()
                    })
                    .await;
            }
        }
    }

    Ok(())
}

fn parse_message(data: &[u8]) -> Result<String> {
    let msg: PendingTxMessage = serde_json::from_slice(data)?;
    Ok(msg.tx_id)
}

async fn process_tx(
    db: &DatabaseConnection,
    cosigner: &CosignerClient,
    chain_processor: &Arc<Mutex<ChainProcessorClient>>,
    tx_id: &str,
) -> Result<()> {
    debug!("pending_tx process_tx start tx_id={}", tx_id);

    let tx = TransactionEntity::get_by_tx_id(db, tx_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("tx not found: {}", tx_id))?;
    debug!(
        "pending_tx got tx status={} from_address={:?}",
        tx.status, tx.from_address
    );

    let status = TransactionStatus::from_str(&tx.status).unwrap_or(TransactionStatus::CREATED);
    if status.is_final() {
        debug!("pending_tx skip final status={}", tx.status);
        return Ok(());
    }
    if status == TransactionStatus::BROADCASTED {
        debug!("pending_tx skip waiting for chain status={}", tx.status);
        return Ok(());
    }

    // SIGNED：只重试广播（签名已落库）
    if status == TransactionStatus::SIGNED {
        let r = tx
            .signature_r
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("tx {} missing signature_r", tx_id))?;
        let s = tx
            .signature_s
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("tx {} missing signature_s", tx_id))?;
        let v = tx
            .signature_v
            .ok_or_else(|| anyhow::anyhow!("tx {} missing signature_v", tx_id))?;
        let v_u32 = u32::try_from(v).unwrap_or(27);
        debug!("pending_tx retry broadcast for SIGNED tx_id={}", tx_id);

        broadcast::broadcast(chain_processor, tx_id, r, s, v_u32).await?;

        TransactionEntity::update_final_status(
            db,
            tx_id,
            TransactionStatus::BROADCASTED.as_str(),
            None,
        )
        .await?;
        debug!("pending_tx broadcast retry complete tx_id={}", tx_id);
        return Ok(());
    }

    let from_address = tx
        .from_address
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("tx missing from_address"))?;
    let chain_id = tx
        .chain_id
        .parse::<i64>()
        .map_err(|_| anyhow::anyhow!("invalid chain_id"))?;
    debug!(
        "pending_tx lookup account from_address={} chain_id={}",
        from_address, chain_id
    );

    let account = AccountEntity::get_by_address(db, from_address)
        .await?
        .ok_or_else(|| anyhow::anyhow!("account not found for address={}", from_address))?;
    let enabled = AccountChainEntity::is_enabled(db, account.id, chain_id).await?;
    if !enabled {
        return Err(anyhow::anyhow!(
            "account {} not enabled for chain {}",
            account.id,
            chain_id
        ));
    }
    let key_id = account.key_id.clone();

    let payload_hash = tx
        .payload_hash
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("tx missing payload_hash"))?;
    let payload = hex::decode(payload_hash.trim_start_matches("0x"))
        .map_err(|e| anyhow::anyhow!("invalid payload_hash hex: {}", e))?;
    debug!(
        "pending_tx calling cosigner create_signature payload_len={}",
        payload.len()
    );

    let execution_id = match tx.sign_execution_id.as_ref() {
        Some(id) if !id.is_empty() => id.clone(),
        _ => {
            let ts = Utc::now().timestamp_millis();
            let id = format!("{}-{}", tx.order_no, ts);
            TransactionEntity::update_sign_execution_id(db, tx_id, id.clone()).await?;
            id
        }
    };

    let sig = sign::create_signature(cosigner, &execution_id, &key_id, payload).await?;
    let (r, s, v) = sign::parse_signature_to_r_s_v(&sig)?;
    debug!("pending_tx got signature, updating DB to SIGNED");

    TransactionEntity::update_signature_and_status(
        db,
        tx_id,
        r.clone(),
        s.clone(),
        v as i64,
        TransactionStatus::SIGNED.as_str(),
    )
    .await?;
    debug!("pending_tx calling chain_processor broadcast");

    broadcast::broadcast(chain_processor, tx_id, &r, &s, v).await?;
    debug!("pending_tx broadcast done, updating DB to BROADCASTED");

    TransactionEntity::update_final_status(
        db,
        tx_id,
        TransactionStatus::BROADCASTED.as_str(),
        None,
    )
    .await?;
    debug!("pending_tx process_tx complete tx_id={}", tx_id);

    Ok(())
}
