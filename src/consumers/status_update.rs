use crate::models::transaction::Entity as TransactionEntity;
use crate::services::notification::{publish_tx_notification, TxNotificationMessage};
use crate::types::{NotifyStatus, TransactionStatus};
use anyhow::Result;
use futures::StreamExt;
use lapin::{options::*, types::FieldTable, Channel};
use sea_orm::{ActiveModelTrait, DatabaseConnection};
use tracing::warn;

#[derive(serde::Deserialize)]
struct TxStatusMessage {
    #[serde(default)]
    tx_id: Option<String>,
    pub order_no: Option<String>,
    status: String,
    #[serde(default)]
    tx_hash: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    chain_id: Option<String>,
    #[serde(default)]
    error_message: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

pub async fn run_consume_loop(
    channel: Channel,
    db: DatabaseConnection,
    queue_name: &str,
    queue_tx_notification: &str,
) -> Result<()> {
    tracing::info!(queue = %queue_name, "status_update consumer started");

    let mut consumer = channel
        .basic_consume(
            queue_name,
            "status_update_consumer",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await?;

    while let Some(delivery) = consumer.next().await {
        let delivery = delivery?;
        let msg = match parse_message(&delivery.data) {
            Ok(m) => m,
            Err(e) => {
                warn!("invalid tx_status message: {}", e);
                let _ = delivery.ack(BasicAckOptions::default()).await;
                continue;
            }
        };

        match process_message(&db, &channel, queue_tx_notification, &msg).await {
            Ok(()) => {
                let _ = delivery.ack(BasicAckOptions::default()).await;
            }
            Err(e) => {
                warn!("process tx_status failed: {}", e);
                // ack 而非 nack，这个mq是由chain_processor发布的
                // 如果没有处理成功则放弃，通过scheduler拉取
                // 1. 状态为brodcasted但一直没有最终状态的
                // 2. 到达了最终态但是notified为pending的
                let _ = delivery.ack(BasicAckOptions::default()).await;
            }
        }
    }

    Ok(())
}

fn parse_message(data: &[u8]) -> Result<TxStatusMessage> {
    Ok(serde_json::from_slice(data)?)
}

async fn process_message(
    db: &DatabaseConnection,
    channel: &Channel,
    queue_tx_notification: &str,
    msg: &TxStatusMessage,
) -> Result<()> {
    let tx = match (&msg.tx_id, &msg.order_no) {
        (Some(tx_id), _) => TransactionEntity::get_by_tx_id(db, tx_id).await?,
        (_, Some(order_no)) => TransactionEntity::get_by_order_no(db, order_no).await?,
        _ => None,
    }
    .ok_or_else(|| {
        anyhow::anyhow!(
            "tx not found: tx_id={:?} order_no={:?}",
            msg.tx_id,
            msg.order_no
        )
    })?;

    if NotifyStatus::from_str(&tx.notify_status) == Some(NotifyStatus::SUCCEEDED) {
        return Ok(());
    }

    let status = TransactionStatus::from_str(&msg.status)
        .map(|s| s.as_str().to_string())
        .unwrap_or_else(|| msg.status.clone());

    TransactionEntity::update_final_status(db, &tx.tx_id, &status, msg.tx_hash.clone()).await?;

    let error = msg.error_message.as_ref().or(msg.error.as_ref()).cloned();
    let notification = TxNotificationMessage {
        order_no: tx.order_no.clone(),
        tx_id: tx.tx_id.clone(),
        status,
        tx_hash: msg.tx_hash.clone(),
        error,
    };

    publish_tx_notification(channel, queue_tx_notification, notification).await?;

    // 通知成功后将 notify_status 标记为 succeeded
    let mut active: crate::models::transaction::ActiveModel = tx.into();
    active.notify_status = sea_orm::Set(NotifyStatus::SUCCEEDED.as_str().to_string());
    active.update_time = sea_orm::Set(chrono::Utc::now().into());
    active.update(db).await?;

    Ok(())
}
