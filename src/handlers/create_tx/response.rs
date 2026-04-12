use crate::models::transaction::Model as TransactionModel;
use crate::proto::coordinator::{CreateTxResponse, TxStatus};
use crate::types::TransactionStatus;
use prost_types::Timestamp;

fn status_to_proto(s: &str) -> i32 {
    TransactionStatus::from_str(s).map_or(TxStatus::Created as i32, |t| match t {
        TransactionStatus::CREATED => TxStatus::Created as i32,
        TransactionStatus::SIGNED => TxStatus::Signed as i32,
        TransactionStatus::BROADCASTED => TxStatus::Broadcasted as i32,
        TransactionStatus::SUCCEEDED => TxStatus::Succeeded as i32,
        TransactionStatus::OFF_CHAIN_FAILED => TxStatus::OffChainFailed as i32,
        TransactionStatus::MEMPOOL_FAILED => TxStatus::MempoolFailed as i32,
        TransactionStatus::ON_CHAIN_FAILED => TxStatus::OnChainFailed as i32,
    })
}

pub fn from_model(model: &TransactionModel) -> CreateTxResponse {
    let secs = model.create_time.timestamp();
    let create_time = Timestamp {
        seconds: secs,
        nanos: 0,
    };
    CreateTxResponse {
        tx_id: model.tx_id.clone(),
        order_no: model.order_no.clone(),
        status: status_to_proto(&model.status),
        create_time: Some(create_time),
    }
}

