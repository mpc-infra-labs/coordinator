use anyhow::Result;
use lapin::{options::*, types::FieldTable, Channel, Connection, ConnectionProperties};
use serde::Serialize;
use std::sync::Arc;
use tracing::debug;

pub async fn connect(uri: &str) -> Result<Arc<lapin::Connection>> {
    let conn = Connection::connect(uri, ConnectionProperties::default()).await?;
    Ok(Arc::new(conn))
}

pub async fn create_channel_and_declare_queues(
    conn: &lapin::Connection,
    queue_tx_pending: &str,
    queue_tx_status: &str,
    queue_tx_notification: &str,
) -> Result<Channel> {
    let channel = conn.create_channel().await?;

    channel
        .queue_declare(
            queue_tx_pending,
            QueueDeclareOptions::default(),
            FieldTable::default(),
        )
        .await?;

    channel
        .queue_declare(
            queue_tx_status,
            QueueDeclareOptions::default(),
            FieldTable::default(),
        )
        .await?;

    channel
        .queue_declare(
            queue_tx_notification,
            QueueDeclareOptions::default(),
            FieldTable::default(),
        )
        .await?;

    Ok(channel)
}

pub async fn create_consumer_channel(
    conn: &lapin::Connection,
    queue_tx_pending: &str,
    queue_tx_status: &str,
    queue_tx_notification: &str,
) -> Result<Channel> {
    create_channel_and_declare_queues(
        conn,
        queue_tx_pending,
        queue_tx_status,
        queue_tx_notification,
    )
    .await
}

#[derive(Serialize)]
struct PendingTxMessage {
    tx_id: String,
}

pub async fn publish_pending_tx(
    channel: &Channel,
    queue_tx_pending: &str,
    tx_id: &str,
) -> Result<()> {
    let payload = serde_json::to_vec(&PendingTxMessage {
        tx_id: tx_id.to_string(),
    })?;

    debug!(
        "rabbitmq publish_pending_tx tx_id={} queue={}",
        tx_id, queue_tx_pending
    );
    channel
        .basic_publish(
            "",
            queue_tx_pending,
            BasicPublishOptions::default(),
            &payload,
            lapin::BasicProperties::default(),
        )
        .await?;
    debug!("rabbitmq publish_pending_tx done tx_id={}", tx_id);

    Ok(())
}
