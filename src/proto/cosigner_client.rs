use anyhow::Result;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::proto::cosigner::cosigner_coordinator_service_client::CosignerCoordinatorServiceClient;
use crate::proto::cosigner::{
    CreateKeyAuxRequest, CreateKeyRequest, CreateSignatureRequest, GetKeyByIdRequest, KeyInfo,
    SignatureInfo,
};
use tonic::transport::{Channel, ClientTlsConfig, Endpoint};
use tonic::Request;

/// 连接 3 个 cosigner gRPC 的客户端，仅负责底层请求
#[derive(Clone)]
pub struct CosignerClient {
    clients: [Arc<Mutex<CosignerCoordinatorServiceClient<Channel>>>; 3],
}

impl CosignerClient {
    pub const CLIENT_COUNT: usize = 3;

    pub async fn connect(urls: &[String]) -> Result<Self> {
        if urls.len() != Self::CLIENT_COUNT {
            anyhow::bail!(
                "expected {} cosigner URLs, got {}",
                Self::CLIENT_COUNT,
                urls.len()
            );
        }

        let mut clients = Vec::with_capacity(Self::CLIENT_COUNT);
        for url in urls {
            let mut endpoint = Endpoint::from_shared(url.clone())
                .map_err(|e| anyhow::anyhow!("invalid cosigner url {}: {}", url, e))?;

            if url.starts_with("https://") {
                let tls = ClientTlsConfig::new().with_enabled_roots();
                endpoint = endpoint.tls_config(tls).map_err(|e| {
                    anyhow::anyhow!("failed to configure TLS for cosigner {}: {}", url, e)
                })?;
            }

            let channel: Channel = endpoint.connect().await.map_err(|e| {
                // tonic 的 Display 往往只有 "transport error"，Debug 才有根因链
                anyhow::anyhow!("failed to connect to cosigner {}: {:?}", url, e)
            })?;
            let client = CosignerCoordinatorServiceClient::new(channel);
            clients.push(Arc::new(Mutex::new(client)));
        }
        Ok(Self {
            clients: clients.try_into().unwrap(),
        })
    }

    pub async fn create_key(&self, idx: usize, request: CreateKeyRequest) -> Result<KeyInfo> {
        let client = self
            .clients
            .get(idx)
            .ok_or_else(|| anyhow::anyhow!("invalid cosigner index: {}", idx))?;
        let mut guard = client.lock().await;
        let resp = guard
            .create_key(Request::new(request))
            .await
            .map_err(|e| anyhow::anyhow!("cosigner create_key: {}", e))?;
        Ok(resp.into_inner())
    }

    #[allow(dead_code)]
    pub async fn get_key_by_id(&self, idx: usize, id: String) -> Result<KeyInfo> {
        let client = self
            .clients
            .get(idx)
            .ok_or_else(|| anyhow::anyhow!("invalid cosigner index: {}", idx))?;
        let mut guard = client.lock().await;
        let req = GetKeyByIdRequest { id };
        let resp = guard
            .get_key_by_id(Request::new(req))
            .await
            .map_err(|e| anyhow::anyhow!("cosigner get_key_by_id: {}", e))?;
        Ok(resp.into_inner())
    }

    pub async fn create_key_aux(
        &self,
        idx: usize,
        id: String,
        execution_id: String,
    ) -> Result<KeyInfo> {
        let client = self
            .clients
            .get(idx)
            .ok_or_else(|| anyhow::anyhow!("invalid cosigner index: {}", idx))?;
        let mut guard = client.lock().await;
        let req = CreateKeyAuxRequest { id, execution_id };
        let resp = guard
            .create_key_aux(Request::new(req))
            .await
            .map_err(|e| anyhow::anyhow!("cosigner create_key_aux: {}", e))?;
        Ok(resp.into_inner())
    }

    pub async fn create_signature(
        &self,
        idx: usize,
        execution_id: String,
        key_id: String,
        payload: Vec<u8>,
    ) -> Result<SignatureInfo> {
        let client = self
            .clients
            .get(idx)
            .ok_or_else(|| anyhow::anyhow!("invalid cosigner index: {}", idx))?;
        let mut guard = client.lock().await;
        let req = CreateSignatureRequest {
            execution_id,
            key_id,
            payload,
        };
        let resp = guard
            .create_signature(Request::new(req))
            .await
            .map_err(|e| anyhow::anyhow!("cosigner create_signature: {}", e))?;
        Ok(resp.into_inner())
    }
}
