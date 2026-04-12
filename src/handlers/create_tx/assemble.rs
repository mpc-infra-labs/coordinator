use crate::models::account::Model as Account;
use crate::proto::chain_processor::assemble_evm_tx_request::Action as CpAction;
use crate::proto::chain_processor::{
    self, AssembleEvmTxRequest, AssembleEvmTxResponse, ContractCallAction as CpContractCall,
    Erc20ApproveAction as CpErc20Approve, Erc20TransferAction as CpErc20Transfer,
    NativeTransferAction as CpNativeTransfer,
};
use crate::proto::chain_processor_client::ChainProcessorClient;
use crate::proto::coordinator::create_tx_request::Action as CoordAction;
use crate::proto::coordinator::{CreateTxRequest, TxType as CoordTxType};
use anyhow::Result;
use tokio::sync::Mutex;

fn coord_tx_type_to_cp(t: CoordTxType) -> chain_processor::TxType {
    match t {
        CoordTxType::Unspecified => chain_processor::TxType::Unspecified,
        CoordTxType::NativeTransfer => chain_processor::TxType::NativeTransfer,
        CoordTxType::Erc20Transfer => chain_processor::TxType::Erc20Transfer,
        CoordTxType::Erc20Approve => chain_processor::TxType::Erc20Approve,
        CoordTxType::ContractCall => chain_processor::TxType::ContractCall,
    }
}

fn map_action(action: &Option<CoordAction>) -> Option<CpAction> {
    let a = action.as_ref()?;
    Some(match a {
        CoordAction::NativeTransfer(x) => CpAction::NativeTransfer(CpNativeTransfer {
            to_address: x.to_address.clone(),
            amount_wei: x.amount_wei.clone(),
        }),
        CoordAction::Erc20Transfer(x) => CpAction::Erc20Transfer(CpErc20Transfer {
            token_address: x.token_address.clone(),
            to_address: x.to_address.clone(),
            amount: x.amount.clone(),
            token_decimals: x.token_decimals,
        }),
        CoordAction::Erc20Approve(x) => CpAction::Erc20Approve(CpErc20Approve {
            token_address: x.token_address.clone(),
            spender_address: x.spender_address.clone(),
            amount: x.amount.clone(),
            token_decimals: x.token_decimals,
        }),
        CoordAction::ContractCall(x) => CpAction::ContractCall(CpContractCall {
            to_address: x.to_address.clone(),
            data: x.data.clone(),
            value_wei: x.value_wei.clone(),
        }),
    })
}

pub async fn assemble_tx(
    chain_processor: &std::sync::Arc<Mutex<ChainProcessorClient>>,
    request: &CreateTxRequest,
    account: &Account,
) -> Result<AssembleEvmTxResponse> {
    let coord_ty = CoordTxType::try_from(request.r#type).unwrap_or(CoordTxType::Unspecified);
    let assemble_req = AssembleEvmTxRequest {
        order_no: request.order_no.clone(),
        chain_id: request.chain_id,
        from_address: account.address.clone(),
        max_fee_per_gas: request.max_fee_per_gas.clone(),
        max_priority_fee_per_gas: request.max_priority_fee_per_gas.clone(),
        r#type: coord_tx_type_to_cp(coord_ty).into(),
        action: map_action(&request.action),
    };

    let mut client = chain_processor.lock().await;
    let resp = client
        .assemble_evm_tx(assemble_req)
        .await
        .map_err(|e| tonic::Status::internal(e.to_string()))?;

    Ok(resp)
}

