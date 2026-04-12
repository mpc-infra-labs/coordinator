use super::errors;
use crate::models::transaction::{self, CreateTransactionParams};
use crate::proto::chain_processor::assemble_evm_tx_response::Action;
use crate::proto::chain_processor::{AssembleEvmTxResponse, TxType as CpTxType};
use crate::types::TransactionStatus;
use anyhow::Result;
use sea_orm::DatabaseConnection;
use sea_orm::DbErr;

fn is_unique_violation(err: &DbErr) -> bool {
    let message = err.to_string();
    message.contains("duplicate key") || message.contains("23505")
}

fn cp_tx_type_to_db(t: CpTxType) -> &'static str {
    match t {
        CpTxType::NativeTransfer => "native_transfer",
        CpTxType::Erc20Transfer => "erc20_transfer",
        CpTxType::Erc20Approve => "erc20_approve",
        CpTxType::ContractCall => "contract_call",
        CpTxType::Unspecified => "native_transfer",
    }
}

pub async fn persist_tx(
    db: &DatabaseConnection,
    resp: &AssembleEvmTxResponse,
) -> Result<transaction::Model> {
    let status = TransactionStatus::from_str(&resp.status).unwrap_or(TransactionStatus::CREATED);
    let cp_ty = CpTxType::try_from(resp.r#type).unwrap_or(CpTxType::Unspecified);
    let tx_type = cp_tx_type_to_db(cp_ty).to_string();

    let mut recipient_address: Option<String> = None;
    let mut value: Option<String> = None;
    let mut spender_address: Option<String> = None;
    let mut token_address: Option<String> = None;
    let mut token_amount: Option<String> = None;
    let mut token_decimals: Option<i32> = None;
    let mut data: Option<String> = None;

    if let Some(action) = resp.action.as_ref() {
        match action {
            Action::NativeTransfer(a) => {
                recipient_address = Some(a.to_address.clone());
                value = Some(a.amount_wei.clone());
            }
            Action::Erc20Transfer(a) => {
                token_address = Some(a.token_address.clone());
                recipient_address = Some(a.to_address.clone());
                token_amount = Some(a.amount.clone());
                token_decimals = a.token_decimals.map(|d| d as i32);
            }
            Action::Erc20Approve(a) => {
                token_address = Some(a.token_address.clone());
                spender_address = Some(a.spender_address.clone());
                token_amount = Some(a.amount.clone());
                token_decimals = a.token_decimals.map(|d| d as i32);
            }
            Action::ContractCall(a) => {
                recipient_address = Some(a.to_address.clone());
                data = Some(a.data.clone());
                value = Some(a.value_wei.clone());
            }
        }
    }

    let params = CreateTransactionParams {
        order_no: resp.order_no.clone(),
        tx_id: resp.tx_id.clone(),
        status: status.as_str().to_string(),
        chain_id: resp.chain_id.to_string(),
        from_address: Some(resp.from_address.clone()),
        tx_type,
        recipient_address,
        value,
        gas_limit: None,
        spender_address,
        token_address,
        token_amount,
        token_decimals,
        data,
        meta: None,
        max_fee_per_gas: resp.max_fee_per_gas.clone(),
        max_priority_fee_per_gas: resp.max_priority_fee_per_gas.clone(),
        payload_hash: Some(resp.payload_hash.clone()).filter(|s| !s.is_empty()),
    };

    match transaction::Entity::insert_record(db, params).await {
        Ok(model) => Ok(model),
        Err(e) if is_unique_violation(&e) => {
            transaction::Entity::get_by_order_no(db, &resp.order_no)
                .await
                .map_err(errors::internal)?
                .ok_or_else(|| errors::internal("transaction not found after duplicate conflict"))
        }
        Err(e) => Err(errors::internal(e)),
    }
}

