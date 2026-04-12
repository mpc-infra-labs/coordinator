use anyhow::{Context, Result};
use std::env;

#[derive(Debug, Clone)]
pub struct Constants {
    pub database_url: String,
    pub grpc_bind_addr: String,
    pub cosigner_urls: Vec<String>,
    pub chain_processor_url: String,
    pub rabbitmq_url: String,

    /// coordinator 发布交易待签名和广播的队列名
    pub rabbitmq_queue_tx_pending: String,
    /// coordinator 发布交易终态、通知 end user 的队列名
    pub rabbitmq_queue_tx_notification: String,
    /// chain_processor 发布交易状态的队列名
    pub rabbitmq_queue_tx_status: String,

    /// scheduler：pending_retry 扫描与补偿的间隔秒数
    pub pending_retry_interval_secs: u64,
}

impl Constants {
    pub fn from_env() -> Result<Self> {
        let database_url =
            env::var("DATABASE_URL").context("DATABASE_URL is required for coordinator")?;

        let grpc_bind_addr =
            env::var("COORDINATOR_GRPC_BIND_ADDR").unwrap_or_else(|_| "[::]:50052".to_string());

        let cosigner_urls: Vec<String> = env::var("COSIGNER_URLS")
            .context("COSIGNER_URLS is required, format: url1,url2,url3")?
            .split(',')
            .map(|s| s.trim().to_string())
            .collect();

        if cosigner_urls.len() != 3 {
            anyhow::bail!("COSIGNER_URLS must have exactly 3 URLs");
        }

        let chain_processor_url =
            env::var("CHAIN_PROCESSOR_URL").unwrap_or_else(|_| "http://[::1]:50051".to_string());

        let rabbitmq_url = env::var("RABBITMQ_URL")
            .unwrap_or_else(|_| "amqp://guest:guest@localhost:5672/%2f".to_string());

        let rabbitmq_queue_tx_pending = env::var("RABBITMQ_QUEUE_TX_PENDING")
            .unwrap_or_else(|_| "coordinator.tx_pending".to_string());

        let rabbitmq_queue_tx_notification = env::var("RABBITMQ_QUEUE_TX_NOTIFICATION")
            .unwrap_or_else(|_| "coordinator.tx_notification".to_string());

        let rabbitmq_queue_tx_status = env::var("RABBITMQ_QUEUE_TX_STATUS")
            .unwrap_or_else(|_| "chain_processor.tx_status_queue".to_string());

        let pending_retry_interval_secs = match env::var("PENDING_RETRY_INTERVAL_SECS") {
            Ok(v) => match v.parse::<u64>() {
                Ok(secs) if secs > 0 => secs,
                _ => {
                    tracing::warn!(
                        "invalid PENDING_RETRY_INTERVAL_SECS={}, fallback to 60",
                        v
                    );
                    60
                }
            },
            Err(_) => 60,
        };

        Ok(Self {
            database_url,
            grpc_bind_addr,
            cosigner_urls,
            chain_processor_url,
            rabbitmq_url,
            rabbitmq_queue_tx_pending,
            rabbitmq_queue_tx_notification,
            rabbitmq_queue_tx_status,
            pending_retry_interval_secs,
        })
    }
}
