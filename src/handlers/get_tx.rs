use crate::models::transaction::Entity as TransactionEntity;
use crate::models::transaction::Model as TransactionModel;
use crate::proto::coordinator::get_tx_response::Action;
use crate::proto::coordinator::{
    ContractCallAction, Erc20ApproveAction, Erc20TransferAction, GetTxByOrderNoRequest,
    GetTxRequest, GetTxResponse, NativeTransferAction, TxStatus, TxType,
};
use anyhow::Result;
use prost_types::Timestamp;
use sea_orm::DatabaseConnection;

fn to_ts(dt: chrono::DateTime<chrono::FixedOffset>) -> Timestamp {
    Timestamp {
        seconds: dt.timestamp(),
        nanos: dt.timestamp_subsec_nanos() as i32,
    }
}

fn map_status(status: &str) -> i32 {
    match status.to_lowercase().as_str() {
        "created" => TxStatus::Created as i32,
        "signed" => TxStatus::Signed as i32,
        "broadcasted" => TxStatus::Broadcasted as i32,
        "succeeded" => TxStatus::Succeeded as i32,
        "off_chain_failed" => TxStatus::OffChainFailed as i32,
        "mempool_failed" => TxStatus::MempoolFailed as i32,
        "on_chain_failed" => TxStatus::OnChainFailed as i32,
        _ => TxStatus::Unspecified as i32,
    }
}

fn db_type_to_tx_type(s: &str) -> i32 {
    match s {
        "native_transfer" => TxType::NativeTransfer as i32,
        "erc20_transfer" => TxType::Erc20Transfer as i32,
        "erc20_approve" => TxType::Erc20Approve as i32,
        "contract_call" => TxType::ContractCall as i32,
        _ => TxType::Unspecified as i32,
    }
}

fn action_from_model(tx: &TransactionModel) -> Option<Action> {
    match tx.tx_type.as_str() {
        "native_transfer" => Some(Action::NativeTransfer(NativeTransferAction {
            to_address: tx.recipient_address.clone().unwrap_or_default(),
            amount_wei: tx.value.clone().unwrap_or_default(),
        })),
        "erc20_transfer" => Some(Action::Erc20Transfer(Erc20TransferAction {
            token_address: tx.token_address.clone().unwrap_or_default(),
            to_address: tx.recipient_address.clone().unwrap_or_default(),
            amount: tx.token_amount.clone().unwrap_or_default(),
            token_decimals: tx.token_decimals.map(|d| d as u32),
        })),
        "erc20_approve" => Some(Action::Erc20Approve(Erc20ApproveAction {
            token_address: tx.token_address.clone().unwrap_or_default(),
            spender_address: tx.spender_address.clone().unwrap_or_default(),
            amount: tx.token_amount.clone().unwrap_or_default(),
            token_decimals: tx.token_decimals.map(|d| d as u32),
        })),
        "contract_call" => Some(Action::ContractCall(ContractCallAction {
            to_address: tx.recipient_address.clone().unwrap_or_default(),
            data: tx.data.clone().unwrap_or_default(),
            value_wei: tx.value.clone().unwrap_or_default(),
        })),
        _ => None,
    }
}

fn model_to_get_tx_response(tx: TransactionModel) -> GetTxResponse {
    let action = action_from_model(&tx);
    let create_time = tx.create_time.fixed_offset();
    let update_time = tx.update_time.fixed_offset();
    GetTxResponse {
        tx_id: tx.tx_id,
        order_no: tx.order_no,
        status: map_status(&tx.status),
        tx_hash: tx.tx_hash,
        create_time: Some(to_ts(create_time)),
        update_time: Some(to_ts(update_time)),
        error_message: None,
        r#type: db_type_to_tx_type(&tx.tx_type),
        action,
    }
}

pub async fn get_tx(db: &DatabaseConnection, request: GetTxRequest) -> Result<GetTxResponse> {
    let tx = TransactionEntity::get_by_tx_id(db, &request.tx_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("tx not found tx_id={}", request.tx_id))?;
    Ok(model_to_get_tx_response(tx))
}

pub async fn get_tx_by_order_no(
    db: &DatabaseConnection,
    request: GetTxByOrderNoRequest,
) -> Result<GetTxResponse> {
    let tx = TransactionEntity::get_by_order_no(db, &request.order_no)
        .await?
        .ok_or_else(|| anyhow::anyhow!("tx not found order_no={}", request.order_no))?;
    Ok(model_to_get_tx_response(tx))
}

