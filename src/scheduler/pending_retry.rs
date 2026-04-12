use crate::models::transaction::Entity as TransactionEntity;
use crate::proto::chain_processor::GetEvmTxRequest;
use crate::proto::chain_processor_client::ChainProcessorClient;
use crate::services::{notification, rabbitmq};
use crate::types::{NotifyStatus, TransactionStatus};
use anyhow::Result;
use lapin::Channel;
use sea_orm::{ActiveModelTrait, DatabaseConnection};
use std::sync::Arc;
use std::time::Duration;

/// 调度：定时扫描 DB 中 CREATED/SIGNED 的 tx，重新入队到 pending_tx，保证 sign/broadcast 失败或消息丢失后仍能重试
/// 同时在mq中，如果sign/broadcast失败，用nack显示将tx重新放回pending_tx队列，由下一次消费触发重试
pub async fn run_loop(
    db: DatabaseConnection,
    channel: Arc<Channel>,
    queue_tx_pending: String,
    mut chain_processor: ChainProcessorClient,
    queue_tx_notification: String,
    interval_secs: u64,
) -> Result<()> {
    let mut interval = tokio::time::interval(Duration::from_secs(interval_secs));
    loop {
        interval.tick().await;
        // 1. pending_tx 补偿：CREATED/SIGNED 重入 pending_tx
        match TransactionEntity::get_pending_tx_ids(&db).await {
            Ok(ids) => {
                for tx_id in ids {
                    if let Err(e) =
                        rabbitmq::publish_pending_tx(channel.as_ref(), &queue_tx_pending, &tx_id)
                            .await
                    {
                        tracing::warn!("scheduler pending_retry publish tx_id={} err={}", tx_id, e);
                    }
                }
            }
            Err(e) => tracing::warn!("scheduler pending_retry get_pending_tx_ids err={}", e),
        }

        // 2. 通知补偿：终态且 notify_status = pending
        match TransactionEntity::get_final_with_pending_notify(&db).await {
            Ok(txs) => {
                for tx in txs {
                    let tx_id_for_log = tx.tx_id.clone();
                    let notification = notification::TxNotificationMessage {
                        order_no: tx.order_no.clone(),
                        tx_id: tx.tx_id.clone(),
                        status: tx.status.clone(),
                        tx_hash: tx.tx_hash.clone(),
                        error: None,
                    };

                    if let Err(e) = notification::publish_tx_notification(
                        channel.as_ref(),
                        &queue_tx_notification,
                        notification,
                    )
                    .await
                    {
                        tracing::warn!(
                            "scheduler pending_retry notify retry tx_id={} err={}",
                            tx.tx_id,
                            e
                        );
                        continue;
                    }

                    let mut active: crate::models::transaction::ActiveModel = tx.into();
                    active.notify_status =
                        sea_orm::Set(NotifyStatus::SUCCEEDED.as_str().to_string());
                    active.update_time = sea_orm::Set(chrono::Utc::now().into());
                    if let Err(e) = active.update(&db).await {
                        tracing::warn!(
                            "scheduler pending_retry update notify_status tx_id={} err={}",
                            tx_id_for_log,
                            e
                        );
                    }
                }
            }
            Err(e) => tracing::warn!(
                "scheduler pending_retry get_final_with_pending_notify err={}",
                e
            ),
        }

        // 3. 主动拉取 broadcasted 终态并通知
        match TransactionEntity::get_broadcasted(&db).await {
            Ok(txs) => {
                for tx in txs {
                    let tx_id_for_log = tx.tx_id.clone();
                    let resp = match chain_processor
                        .get_evm_tx(GetEvmTxRequest {
                            tx_id: tx.tx_id.clone(),
                        })
                        .await
                    {
                        Ok(r) => r,
                        Err(e) => {
                            tracing::warn!(
                                "scheduler pending_retry get_evm_tx tx_id={} err={}",
                                tx.tx_id,
                                e
                            );
                            continue;
                        }
                    };

                    // 如果链上仍是 broadcasted，则继续等待
                    let chain_status = resp.status.to_lowercase();
                    if chain_status == TransactionStatus::BROADCASTED.as_str() {
                        continue;
                    }

                    // 链上已进入终态：更新本地状态和 tx_hash
                    if let Some(final_status) = TransactionStatus::from_str(&chain_status) {
                        if final_status.is_final() {
                            let mut active: crate::models::transaction::ActiveModel = tx.into();
                            active.status = sea_orm::Set(final_status.as_str().to_string());
                            active.tx_hash = sea_orm::Set(Some(resp.tx_hash.clone()));
                            active.update_time = sea_orm::Set(chrono::Utc::now().into());

                            let updated = match active.update(&db).await {
                                Ok(m) => m,
                                Err(e) => {
                                    tracing::warn!(
                                        "scheduler pending_retry update broadcasted tx_id={} err={}",
                                    tx_id_for_log,
                                        e
                                    );
                                    continue;
                                }
                            };

                            // 直接通知一次，并尝试将 notify_status 标记为 succeeded
                            let notification = notification::TxNotificationMessage {
                                order_no: updated.order_no.clone(),
                                tx_id: updated.tx_id.clone(),
                                status: updated.status.clone(),
                                tx_hash: updated.tx_hash.clone(),
                                error: (!resp.revert_reason.is_empty())
                                    .then(|| resp.revert_reason.clone()),
                            };

                            if let Err(e) = notification::publish_tx_notification(
                                channel.as_ref(),
                                &queue_tx_notification,
                                notification,
                            )
                            .await
                            {
                                tracing::warn!(
                                    "scheduler pending_retry notify from broadcasted tx_id={} err={}",
                                    updated.tx_id,
                                    e
                                );
                                continue;
                            }

                            let mut active: crate::models::transaction::ActiveModel =
                                updated.into();
                            active.notify_status =
                                sea_orm::Set(NotifyStatus::SUCCEEDED.as_str().to_string());
                            active.update_time = sea_orm::Set(chrono::Utc::now().into());
                            if let Err(e) = active.update(&db).await {
                                tracing::warn!(
                                    "scheduler pending_retry update notify_status (broadcasted) tx_id={} err={}",
                                    tx_id_for_log,
                                    e
                                );
                            }
                        }
                    }
                }
            }
            Err(e) => tracing::warn!("scheduler pending_retry get_broadcasted err={}", e),
        }
    }
}
