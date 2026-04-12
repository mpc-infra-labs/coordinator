use anyhow::Result;
use lapin::Channel;
use serde::Serialize;

#[derive(Serialize)]
pub struct TxNotificationMessage {
    pub order_no: String,
    pub tx_id: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// 发布交易通知到 tx_notification 队列，对 coordinator 而言发布即成功
pub async fn publish_tx_notification(
    channel: &Channel,
    queue_tx_notification: &str,
    msg: TxNotificationMessage,
) -> Result<()> {
    let payload = serde_json::to_vec(&msg)?;

    channel
        .basic_publish(
            "",
            queue_tx_notification,
            lapin::options::BasicPublishOptions::default(),
            &payload,
            lapin::BasicProperties::default(),
        )
        .await?;

    Ok(())
}
