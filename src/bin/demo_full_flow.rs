//! Run: cargo run --bin demo_full_flow
//! Demo full flow via remote coordinator:
//! 1) CreateAccount (DKG)
//! 2) Fund new address from a known-funded account (CreateTx)
//! 3) Poll GetTx until final
//! 4) Send from new account to TO_ADDRESS (CreateTx)
//! 5) Poll GetTx until final

mod coordinator {
    tonic::include_proto!("coordinator");
}

use coordinator::coordinator_service_client::CoordinatorServiceClient;
use coordinator::create_tx_request::Action;
use coordinator::{
    CreateAccountRequest, CreateTxRequest, GetTxRequest, NativeTransferAction, TxStatus, TxType,
};
use std::time::Duration;
use uuid::Uuid;

// ===== 固定配置（不读 env）=====
const COORDINATOR_GRPC_URL: &str = "https://coordinator.mpc-poc.redhill.top:443";
const CHAIN_ID: u64 = 11155111; // Sepolia

// 已知有钱账户（用来给新地址打款）
const FUNDED_ACCOUNT_ID: &str = "019cfb4f-f415-71d0-90ef-d0e3e9fe6daa";

// 新地址收到钱后，再转出到该地址
const TO_ADDRESS: &str = "0x5444659d7a506831B7329A900A187eabce80bDC7";

// demo 金额
const FUND_AMOUNT_WEI: &str = "1000000000000000"; // 0.001 ETH
const SEND_AMOUNT_WEI: &str = "100000000000000"; // 0.0001 ETH

const POLL_INTERVAL_SECS: u64 = 2;
const POLL_TIMEOUT_SECS: u64 = 180;

fn print_banner() {
    println!("============================================================");
    println!("Native ETH Transaction Full Demo Flow (Sepolia)");
    println!("============================================================");
}

fn print_step(step: usize, title: &str) {
    println!();
    println!("Step {}: {}", step, title);
}

fn status_name(status_i32: i32) -> String {
    TxStatus::try_from(status_i32)
        .map(|v| format!("{:?}", v))
        .unwrap_or_else(|_| "UNKNOWN".to_string())
}

async fn poll_tx(
    client: &mut CoordinatorServiceClient<tonic::transport::Channel>,
    tx_id: &str,
) -> Result<coordinator::GetTxResponse, Box<dyn std::error::Error>> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(POLL_TIMEOUT_SECS);
    let mut last_status: Option<i32> = None;
    let mut last_tx_hash: Option<Option<String>> = None;
    let mut last_error: Option<Option<String>> = None;
    loop {
        if tokio::time::Instant::now() >= deadline {
            return Err(format!("GetTx timed out tx_id={}", tx_id).into());
        }

        let resp = client
            .get_tx(GetTxRequest {
                tx_id: tx_id.to_string(),
            })
            .await?;
        let s = resp.into_inner();

        let should_print = last_status != Some(s.status)
            || last_tx_hash.as_ref() != Some(&s.tx_hash)
            || last_error.as_ref() != Some(&s.error_message);
        if should_print {
            println!(
                "  poll.status   : {} ({}) tx_hash={:?} error={:?}",
                s.status,
                status_name(s.status),
                s.tx_hash,
                s.error_message
            );
            last_status = Some(s.status);
            last_tx_hash = Some(s.tx_hash.clone());
            last_error = Some(s.error_message.clone());
        }

        let is_final = matches!(
            TxStatus::try_from(s.status).ok(),
            Some(TxStatus::Succeeded)
                | Some(TxStatus::OffChainFailed)
                | Some(TxStatus::MempoolFailed)
                | Some(TxStatus::OnChainFailed)
        );
        if is_final {
            return Ok(s);
        }

        tokio::time::sleep(Duration::from_secs(POLL_INTERVAL_SECS)).await;
    }
}

async fn create_tx(
    client: &mut CoordinatorServiceClient<tonic::transport::Channel>,
    account_id: &str,
    to: &str,
    amount_wei: &str,
) -> Result<coordinator::CreateTxResponse, Box<dyn std::error::Error>> {
    let order_no = format!("{}", Uuid::now_v7());
    println!("  order_no      : {}", order_no);
    println!("  account_id    : {}", account_id);
    println!("  to            : {}", to);
    println!("  amount_wei    : {}", amount_wei);
    println!("  chain_id      : {}", CHAIN_ID);

    let resp = client
        .create_tx(CreateTxRequest {
            order_no: order_no.clone(),
            account_id: account_id.to_string(),
            chain_id: CHAIN_ID,
            max_fee_per_gas: None,
            max_priority_fee_per_gas: None,
            r#type: TxType::NativeTransfer.into(),
            action: Some(Action::NativeTransfer(NativeTransferAction {
                to_address: to.to_string(),
                amount_wei: amount_wei.to_string(),
            })),
        })
        .await?;

    let inner = resp.into_inner();
    println!("  tx_id         : {}", inner.tx_id);
    println!(
        "  tx.status     : {} ({})",
        inner.status,
        status_name(inner.status)
    );
    Ok(inner)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 仅用于 demo 输出：不依赖 env，但允许 RUST_LOG 覆盖
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(env_filter).init();

    print_banner();
    let mut step = 1usize;

    print_step(step, "script configuration");
    step += 1;
    println!("  coordinator   : {}", COORDINATOR_GRPC_URL);
    println!("  chain_id      : {}", CHAIN_ID);
    println!("  funded_account: {}", FUNDED_ACCOUNT_ID);
    println!("  to_address    : {}", TO_ADDRESS);
    println!("  fund.amount   : {} wei", FUND_AMOUNT_WEI);
    println!("  send.amount   : {} wei", SEND_AMOUNT_WEI);
    println!("  poll.interval : {}s", POLL_INTERVAL_SECS);
    println!("  poll.timeout  : {}s", POLL_TIMEOUT_SECS);

    print_step(step, "connect to coordinator");
    step += 1;
    let mut client = CoordinatorServiceClient::connect(COORDINATOR_GRPC_URL.to_string()).await?;
    println!("  connected     : ok");

    print_step(step, "create new account (DKG)");
    step += 1;
    let create_order_no = format!("{}", Uuid::now_v7());
    println!("  order_no      : {}", create_order_no);
    let account_resp = client
        .create_account(CreateAccountRequest {
            order_no: create_order_no.clone(),
        })
        .await?
        .into_inner();
    println!("  account_id    : {}", account_resp.account_id);
    println!("  address       : {}", account_resp.address);
    println!("  public_key    : {}", account_resp.public_key);

    print_step(step, "fund new address from funded account");
    step += 1;
    let fund_tx = create_tx(
        &mut client,
        FUNDED_ACCOUNT_ID,
        account_resp.address.as_str(),
        FUND_AMOUNT_WEI,
    )
    .await?;

    print_step(step, "wait funding tx final status");
    step += 1;
    let final_fund = poll_tx(&mut client, &fund_tx.tx_id).await?;
    println!(
        "  final.status  : {} ({})",
        final_fund.status,
        status_name(final_fund.status)
    );
    println!("  final.tx_hash : {:?}", final_fund.tx_hash);

    print_step(step, "send from new account to TO_ADDRESS");
    step += 1;
    let send_tx = create_tx(
        &mut client,
        account_resp.account_id.as_str(),
        TO_ADDRESS,
        SEND_AMOUNT_WEI,
    )
    .await?;

    print_step(step, "wait send tx final status");
    let final_send = poll_tx(&mut client, &send_tx.tx_id).await?;
    println!(
        "  final.status  : {} ({})",
        final_send.status,
        status_name(final_send.status)
    );
    println!("  final.tx_hash : {:?}", final_send.tx_hash);

    println!();
    println!("============================================================");
    println!("Demo complete");
    println!("============================================================");

    Ok(())
}
