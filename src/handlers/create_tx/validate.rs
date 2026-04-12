use crate::proto::coordinator::create_tx_request::Action;
use crate::proto::coordinator::{CreateTxRequest, TxType};
use anyhow::Result;
use std::str::FromStr;
use tonic::Status;
use uuid::Uuid;

pub fn validate_request(request: &CreateTxRequest) -> Result<()> {
    let order_no = request.order_no.trim();
    if order_no.is_empty() {
        return Err(Status::invalid_argument("order_no must not be empty").into());
    }
    if order_no.len() > 128 {
        return Err(Status::invalid_argument("order_no is too long").into());
    }
    if request.account_id.trim().is_empty() {
        return Err(Status::invalid_argument("account_id must not be empty").into());
    }
    Uuid::from_str(request.account_id.trim())
        .map_err(|_| Status::invalid_argument("account_id must be a valid UUID"))?;
    if request.chain_id == 0 {
        return Err(Status::invalid_argument("chain_id must be greater than 0").into());
    }

    let ty = TxType::try_from(request.r#type).unwrap_or(TxType::Unspecified);
    if ty == TxType::Unspecified {
        return Err(Status::invalid_argument("type must be set").into());
    }

    let Some(action) = request.action.as_ref() else {
        return Err(Status::invalid_argument("action must be set").into());
    };

    let matches = matches!(
        (ty, action),
        (TxType::NativeTransfer, Action::NativeTransfer(_))
            | (TxType::Erc20Transfer, Action::Erc20Transfer(_))
            | (TxType::Erc20Approve, Action::Erc20Approve(_))
            | (TxType::ContractCall, Action::ContractCall(_))
    );
    if !matches {
        return Err(Status::invalid_argument("type and action do not match").into());
    }

    match action {
        Action::NativeTransfer(a) => {
            if a.to_address.trim().is_empty() {
                return Err(Status::invalid_argument("native_transfer.to_address must not be empty")
                    .into());
            }
            if a.amount_wei.trim().is_empty() {
                return Err(
                    Status::invalid_argument("native_transfer.amount_wei must not be empty").into(),
                );
            }
        }
        Action::Erc20Transfer(a) => {
            if a.token_address.trim().is_empty() {
                return Err(
                    Status::invalid_argument("erc20_transfer.token_address must not be empty")
                        .into(),
                );
            }
            if a.to_address.trim().is_empty() {
                return Err(Status::invalid_argument("erc20_transfer.to_address must not be empty")
                    .into());
            }
            if a.amount.trim().is_empty() {
                return Err(Status::invalid_argument("erc20_transfer.amount must not be empty")
                    .into());
            }
        }
        Action::Erc20Approve(a) => {
            if a.token_address.trim().is_empty() {
                return Err(
                    Status::invalid_argument("erc20_approve.token_address must not be empty")
                        .into(),
                );
            }
            if a.spender_address.trim().is_empty() {
                return Err(
                    Status::invalid_argument("erc20_approve.spender_address must not be empty")
                        .into(),
                );
            }
            if a.amount.trim().is_empty() {
                return Err(Status::invalid_argument("erc20_approve.amount must not be empty")
                    .into());
            }
        }
        Action::ContractCall(a) => {
            if a.to_address.trim().is_empty() {
                return Err(
                    Status::invalid_argument("contract_call.to_address must not be empty").into(),
                );
            }
            if a.data.trim().is_empty() {
                return Err(Status::invalid_argument("contract_call.data must not be empty").into());
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_request;
    use crate::proto::coordinator::create_tx_request::Action;
    use crate::proto::coordinator::{CreateTxRequest, NativeTransferAction, TxType};
    use crate::types::Chain;

    fn valid_request() -> CreateTxRequest {
        CreateTxRequest {
            order_no: "ord-tx-1".to_string(),
            account_id: "01932f8e-f567-7000-8000-000000000001".to_string(),
            chain_id: Chain::Sepolia.id(),
            max_fee_per_gas: None,
            max_priority_fee_per_gas: None,
            r#type: TxType::NativeTransfer.into(),
            action: Some(Action::NativeTransfer(NativeTransferAction {
                to_address: "0x742d35Cc6634C0532925a3b844Bc454e4438f44e".to_string(),
                amount_wei: "1000000000000000000".to_string(),
            })),
        }
    }

    #[test]
    fn rejects_empty_order_no() {
        let mut req = valid_request();
        req.order_no = "  ".to_string();
        assert!(validate_request(&req).is_err());
    }

    #[test]
    fn rejects_invalid_account_id() {
        let mut req = valid_request();
        req.account_id = "not-a-uuid".to_string();
        assert!(validate_request(&req).is_err());
    }

    #[test]
    fn rejects_empty_native_to_address() {
        let mut req = valid_request();
        if let Some(Action::NativeTransfer(ref mut a)) = req.action {
            a.to_address = "".to_string();
        }
        assert!(validate_request(&req).is_err());
    }

    #[test]
    fn rejects_empty_native_amount_wei() {
        let mut req = valid_request();
        if let Some(Action::NativeTransfer(ref mut a)) = req.action {
            a.amount_wei = "  ".to_string();
        }
        assert!(validate_request(&req).is_err());
    }

    #[test]
    fn accepts_valid_request() {
        assert!(validate_request(&valid_request()).is_ok());
    }
}

