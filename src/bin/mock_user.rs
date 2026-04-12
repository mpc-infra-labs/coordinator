//! Run: cargo run --bin mock_user
//! Calls *remote* coordinator CreateTx to send tx, then polls GetTx until final.

mod coordinator {
    tonic::include_proto!("coordinator");
}

use coordinator::coordinator_service_client::CoordinatorServiceClient;
use coordinator::create_tx_request::Action;
use coordinator::CreateTxRequest;
use coordinator::GetTxRequest;
use coordinator::NativeTransferAction;
use coordinator::TxStatus;
use coordinator::TxType;
use std::time::Duration;
use tracing::info;
use uuid::Uuid;

// ===== 固定配置：直连远端 coordinator + 远端 cp-rabbitmq（不读 env）=====
const COORDINATOR_GRPC_URL: &str = "https://coordinator.mpc-poc.redhill.top:443";

const ACCOUNT_ID: &str = "019cfb4f-f415-71d0-90ef-d0e3e9fe6daa";
const TO_ADDRESS: &str = "0x5444659d7a506831B7329A900A187eabce80bDC7";
const AMOUNT_WEI: &str = "1000000000000000";

const POLL_INTERVAL_SECS: u64 = 2;
const POLL_TIMEOUT_SECS: u64 = 180;

// 对齐 `src/types/chain.rs` 中的 `Chain::Sepolia`（mock_user 作为独立 bin 不直接依赖该模块）
const SEPOLIA_CHAIN_ID: u64 = 11155111;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(env_filter).init();

    let order_no = Uuid::now_v7().to_string();

    info!(
        "mock_user sending tx order_no={} account_id={} to={} amount_wei={}",
        order_no, ACCOUNT_ID, TO_ADDRESS, AMOUNT_WEI
    );

    let mut client = CoordinatorServiceClient::connect(COORDINATOR_GRPC_URL.to_string()).await?;
    let req = CreateTxRequest {
        order_no: order_no.clone(),
        account_id: ACCOUNT_ID.to_string(),
        chain_id: SEPOLIA_CHAIN_ID,
        max_fee_per_gas: None,
        max_priority_fee_per_gas: None,
        r#type: TxType::NativeTransfer.into(),
        action: Some(Action::NativeTransfer(NativeTransferAction {
            to_address: TO_ADDRESS.to_string(),
            amount_wei: AMOUNT_WEI.to_string(),
        })),
    };

    let resp = client.create_tx(req).await?;
    let inner = resp.into_inner();
    info!(
        "CreateTx ok tx_id={} order_no={}",
        inner.tx_id, inner.order_no
    );

    info!(
        "polling GetTx every {}s (timeout {}s) ...",
        POLL_INTERVAL_SECS, POLL_TIMEOUT_SECS
    );

    let deadline = tokio::time::Instant::now() + Duration::from_secs(POLL_TIMEOUT_SECS);
    loop {
        if tokio::time::Instant::now() >= deadline {
            return Err(format!("GetTx timed out tx_id={}", inner.tx_id).into());
        }

        let resp = client
            .get_tx(GetTxRequest {
                tx_id: inner.tx_id.clone(),
            })
            .await?;
        let s = resp.into_inner();

        let status_i32 = s.status;
        let status_name = TxStatus::try_from(status_i32)
            .map(|v| format!("{:?}", v))
            .unwrap_or_else(|_| "UNKNOWN".to_string());
        let is_final = matches!(
            TxStatus::try_from(status_i32).ok(),
            Some(TxStatus::Succeeded)
                | Some(TxStatus::OffChainFailed)
                | Some(TxStatus::MempoolFailed)
                | Some(TxStatus::OnChainFailed)
        );

        info!(
            "GetTx tx_id={} status={}({}) tx_hash={:?} error={:?}",
            s.tx_id, status_i32, status_name, s.tx_hash, s.error_message
        );
        if is_final {
            break;
        }

        tokio::time::sleep(Duration::from_secs(POLL_INTERVAL_SECS)).await;
    }

    Ok(())
}
