mod common;
mod constants;
mod consumers;
mod handlers;
mod models;
mod proto;
mod scheduler;
mod services;
mod types;

use crate::constants::Constants;
use crate::consumers::{pending_tx, status_update};
use crate::proto::coordinator_grpc_server;
use crate::proto::{ChainProcessorClient, CosignerClient};
use crate::services::rabbitmq;
use sea_orm::Database;
use std::sync::Arc;
use tonic::transport::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("coordinator=info"));
    tracing_subscriber::fmt().with_env_filter(env_filter).init();

    let config = Constants::from_env()?;

    let db = Database::connect(&config.database_url).await?;

    let cosigner = Arc::new(
        CosignerClient::connect(&config.cosigner_urls)
            .await
            .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?,
    );

    let chain_processor = Arc::new(tokio::sync::Mutex::new(
        ChainProcessorClient::connect(&config.chain_processor_url)
            .await
            .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?,
    ));

    let mq_conn = rabbitmq::connect(&config.rabbitmq_url).await?;
    let mq_channel = Arc::new(
        rabbitmq::create_channel_and_declare_queues(
            mq_conn.as_ref(),
            &config.rabbitmq_queue_tx_pending,
            &config.rabbitmq_queue_tx_status,
            &config.rabbitmq_queue_tx_notification,
        )
        .await?,
    );

    let queue_tx_pending = config.rabbitmq_queue_tx_pending.clone();
    let queue_tx_status = config.rabbitmq_queue_tx_status.clone();
    let queue_tx_notification = config.rabbitmq_queue_tx_notification.clone();

    let queue_tx_pending_for_consumer = queue_tx_pending.clone();
    let queue_tx_status_for_consumer = queue_tx_status.clone();
    let queue_tx_notification_for_consumer = queue_tx_notification.clone();

    let cosigner_for_consumer = cosigner.clone();
    let chain_processor_for_consumer = chain_processor.clone();
    let db_for_pending = db.clone();
    let mq_conn_clone = mq_conn.clone();
    tokio::spawn(async move {
        let ch = rabbitmq::create_consumer_channel(
            mq_conn_clone.as_ref(),
            &queue_tx_pending_for_consumer,
            &queue_tx_status_for_consumer,
            &queue_tx_notification_for_consumer,
        )
        .await
        .expect("create pending_tx channel");
        if let Err(e) = pending_tx::run_consume_loop(
            ch,
            db_for_pending,
            cosigner_for_consumer,
            chain_processor_for_consumer,
            &queue_tx_pending_for_consumer,
        )
        .await
        {
            tracing::error!("pending_tx consumer error: {}", e);
        }
    });

    scheduler::spawn(
        db.clone(),
        mq_channel.clone(),
        queue_tx_pending.clone(),
        config.chain_processor_url.clone(),
        queue_tx_notification.clone(),
        config.pending_retry_interval_secs,
    )
    .await?;

    let db_for_status = db.clone();
    let mq_channel_status = rabbitmq::create_consumer_channel(
        mq_conn.as_ref(),
        &queue_tx_pending,
        &queue_tx_status,
        &queue_tx_notification,
    )
    .await?;
    let tx_status_queue = queue_tx_status.clone();
    let tx_notification_queue = queue_tx_notification.clone();
    tokio::spawn(async move {
        if let Err(e) = status_update::run_consume_loop(
            mq_channel_status,
            db_for_status,
            &tx_status_queue,
            &tx_notification_queue,
        )
        .await
        {
            tracing::error!("status_update consumer error: {}", e);
        }
    });

    let addr = config.grpc_bind_addr.parse()?;
    tracing::info!("coordinator gRPC server listening on {}", addr);

    Server::builder()
        .add_service(coordinator_grpc_server(
            db,
            cosigner,
            chain_processor,
            mq_channel,
            queue_tx_pending,
        ))
        .serve(addr)
        .await?;

    Ok(())
}
