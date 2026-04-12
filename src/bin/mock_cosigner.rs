// 运行: cargo run --bin mock_cosigner
// 环境变量 DEV_PRIVATE_KEY: 0x 开头的 32 字节私钥十六进制，用于真实签名 payload

mod cosigner {
    tonic::include_proto!("cosigner.v1");
}

use cosigner::cosigner_coordinator_service_server::{
    CosignerCoordinatorService, CosignerCoordinatorServiceServer,
};
use cosigner::{
    CreateKeyAuxRequest, CreateKeyRequest, CreateSignatureRequest, GetKeyByIdRequest, KeyInfo,
    SignatureInfo,
};
use prost_types::Timestamp;
use secp256k1::{Message, Secp256k1, SecretKey};
use tonic::transport::Server;
use tonic::{Request, Response, Status};
use tracing::info;

fn now_timestamp() -> Option<Timestamp> {
    let t = chrono::Utc::now();
    Some(Timestamp {
        seconds: t.timestamp(),
        nanos: t.timestamp_subsec_nanos() as i32,
    })
}

fn key_info_mock(id: String, curve: String, scheme: String, protocol: String) -> KeyInfo {
    KeyInfo {
        id,
        create_time: now_timestamp(),
        update_time: now_timestamp(),
        etag: String::new(),
        curve,
        scheme,
        protocol,
        status: String::new(),
        pub_key: vec![0x04; 65],
    }
}

struct MockCosigner {
    /// 若设置，使用私钥对 payload 做真实 ECDSA 签名
    secret_key: Option<SecretKey>,
}

fn load_dev_private_key() -> Option<SecretKey> {
    let s = std::env::var("DEV_PRIVATE_KEY").ok()?;
    let hex_str = s.trim_start_matches("0x").trim();
    let bytes = hex::decode(hex_str).ok()?;
    let arr: [u8; 32] = bytes.try_into().ok()?;
    SecretKey::from_slice(&arr).ok()
}

#[tonic::async_trait]
impl CosignerCoordinatorService for MockCosigner {
    async fn create_key(
        &self,
        request: Request<CreateKeyRequest>,
    ) -> Result<Response<KeyInfo>, Status> {
        let req = request.into_inner();
        info!(
            "mock CreateKey id={} execution_id={}",
            req.id, req.execution_id
        );
        Ok(Response::new(key_info_mock(
            req.id,
            req.curve,
            req.scheme,
            req.protocol,
        )))
    }

    async fn create_key_aux(
        &self,
        request: Request<CreateKeyAuxRequest>,
    ) -> Result<Response<KeyInfo>, Status> {
        let req = request.into_inner();
        info!(
            "mock CreateKeyAux id={} execution_id={}",
            req.id, req.execution_id
        );
        Ok(Response::new(key_info_mock(
            req.id,
            "secp256k1".to_string(),
            "ecdsa".to_string(),
            "synedrion".to_string(),
        )))
    }

    async fn get_key_by_id(
        &self,
        request: Request<GetKeyByIdRequest>,
    ) -> Result<Response<KeyInfo>, Status> {
        let req = request.into_inner();
        info!("mock GetKeyById id={}", req.id);
        Ok(Response::new(key_info_mock(
            req.id,
            "secp256k1".to_string(),
            "ecdsa".to_string(),
            "synedrion".to_string(),
        )))
    }

    async fn create_signature(
        &self,
        request: Request<CreateSignatureRequest>,
    ) -> Result<Response<SignatureInfo>, Status> {
        let req = request.into_inner();
        info!(
            "mock CreateSignature execution_id={} key_id={} payload_len={}",
            req.execution_id,
            req.key_id,
            req.payload.len()
        );

        let signature = if let Some(sk) = &self.secret_key {
            if req.payload.len() != 32 {
                return Err(Status::invalid_argument(format!(
                    "payload must be 32-byte hash, got {} bytes",
                    req.payload.len()
                )));
            }
            let msg = Message::from_digest_slice(&req.payload)
                .map_err(|e| Status::invalid_argument(format!("invalid message digest: {}", e)))?;
            let secp = Secp256k1::new();
            let recoverable = secp.sign_ecdsa_recoverable(&msg, sk);
            let (recid, compact) = recoverable.serialize_compact();
            let v = (recid.to_i32() + 27) as u8;
            let mut sig = Vec::with_capacity(65);
            sig.extend_from_slice(&compact[..32]);
            sig.extend_from_slice(&compact[32..64]);
            sig.push(v);
            sig
        } else {
            let mut sig = vec![0u8; 65];
            let len = req.payload.len().min(64);
            if len > 0 {
                sig[..len].copy_from_slice(&req.payload[..len]);
            }
            sig[64] = 28;
            sig
        };

        Ok(Response::new(SignatureInfo {
            execution_id: req.execution_id,
            key_id: req.key_id,
            payload: req.payload,
            signature,
        }))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter("mock_cosigner=info")
        .init();

    let secret_key = load_dev_private_key();
    if secret_key.is_some() {
        info!("DEV_PRIVATE_KEY loaded, using real ECDSA signing");
    } else {
        info!("DEV_PRIVATE_KEY not set, using fake signatures");
    }
    let mock = MockCosigner { secret_key };
    let svc = CosignerCoordinatorServiceServer::new(mock);

    for port in [50053, 50054, 50055] {
        let addr = format!("127.0.0.1:{}", port).parse()?;
        let svc_clone = svc.clone();
        tokio::spawn(async move { Server::builder().add_service(svc_clone).serve(addr).await });
        info!("mock cosigner listening on {}", addr);
    }

    tokio::signal::ctrl_c().await?;
    Ok(())
}
