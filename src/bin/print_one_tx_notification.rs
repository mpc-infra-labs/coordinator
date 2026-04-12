//! Run: cargo run --bin print_one_tx_notification
//! Connects to remote cp-rabbitmq and prints messages from coordinator.tx_notification until terminated.

use futures::StreamExt;
use lapin::{options::*, types::FieldTable, Connection, ConnectionProperties};
use std::env;

// 默认连本地端口（例如通过 ssh -L 5673:127.0.0.1:5672 转发到远端 cp-rabbitmq）
const DEFAULT_RABBITMQ_URL: &str = "amqp://guest:guest@127.0.0.1:5673/%2f";
const QUEUE_TX_NOTIFICATION: &str = "coordinator.tx_notification";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 不初始化 tracing：只输出消息内容
    let rabbitmq_url =
        env::var("RABBITMQ_URL").unwrap_or_else(|_| DEFAULT_RABBITMQ_URL.to_string());
    let conn = Connection::connect(&rabbitmq_url, ConnectionProperties::default()).await?;
    let channel = conn.create_channel().await?;

    channel
        .queue_declare(
            QUEUE_TX_NOTIFICATION,
            QueueDeclareOptions::default(),
            FieldTable::default(),
        )
        .await?;

    let mut consumer = channel
        .basic_consume(
            QUEUE_TX_NOTIFICATION,
            "print_one_tx_notification_consumer",
            BasicConsumeOptions::default(),
            FieldTable::default(),
        )
        .await?;

    while let Some(delivery) = consumer.next().await {
        let delivery = delivery?;
        let payload = String::from_utf8_lossy(&delivery.data);
        println!("{}", payload);
        let _ = delivery.ack(BasicAckOptions::default()).await;
    }

    Ok(())
}


