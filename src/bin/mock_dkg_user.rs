//! Run: cargo run --bin mock_dkg_user
//! Calls coordinator CreateAccount to trigger cosigner DKG, prints result then exits.

mod coordinator {
    tonic::include_proto!("coordinator");
}

use coordinator::coordinator_service_client::CoordinatorServiceClient;
use coordinator::CreateAccountRequest;
use std::env;
use tracing::info;
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(env_filter).init();

    let coordinator_url =
        env::var("COORDINATOR_GRPC_URL").unwrap_or_else(|_| "http://127.0.0.1:50052".to_string());

    let order_no = env::var("ORDER_NO").unwrap_or_else(|_| Uuid::now_v7().to_string());
    info!("mock_dkg_user calling CreateAccount order_no={}", order_no);

    let mut client = CoordinatorServiceClient::connect(coordinator_url.clone()).await?;
    let resp = client
        .create_account(CreateAccountRequest {
            order_no: order_no.clone(),
        })
        .await?;

    let inner = resp.into_inner();
    info!(
        "CreateAccount ok order_no={} account_id={} address={} public_key={}",
        inner.order_no, inner.account_id, inner.address, inner.public_key
    );

    Ok(())
}
