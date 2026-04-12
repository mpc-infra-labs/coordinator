#![allow(dead_code)]

use super::chain_processor::chain_processor_service_client::ChainProcessorServiceClient;
use super::chain_processor::{
    AssembleEvmTxRequest, AssembleEvmTxResponse, BroadcastEvmTxRequest, BroadcastEvmTxResponse,
    GetEvmTxByOrderNoRequest, GetEvmTxRequest, GetEvmTxResponse, PingRequest, PingResponse,
};
use tonic::transport::Channel;
use tracing::instrument;

#[derive(Clone)]
pub struct ChainProcessorClient {
    inner: ChainProcessorServiceClient<Channel>,
}

impl ChainProcessorClient {
    pub async fn connect(endpoint: &str) -> Result<Self, tonic::transport::Error> {
        let client = ChainProcessorServiceClient::connect(endpoint.to_string()).await?;
        Ok(Self { inner: client })
    }

    #[instrument(skip(self))]
    pub async fn ping(&mut self) -> Result<PingResponse, tonic::Status> {
        self.inner
            .ping(PingRequest {})
            .await
            .map(|r| r.into_inner())
    }

    #[instrument(skip(self))]
    pub async fn assemble_evm_tx(
        &mut self,
        request: AssembleEvmTxRequest,
    ) -> Result<AssembleEvmTxResponse, tonic::Status> {
        self.inner
            .assemble_evm_tx(request)
            .await
            .map(|r| r.into_inner())
    }

    #[instrument(skip(self))]
    pub async fn broadcast_evm_tx(
        &mut self,
        request: BroadcastEvmTxRequest,
    ) -> Result<BroadcastEvmTxResponse, tonic::Status> {
        self.inner
            .broadcast_evm_tx(request)
            .await
            .map(|r| r.into_inner())
    }

    #[instrument(skip(self))]
    pub async fn get_evm_tx(
        &mut self,
        request: GetEvmTxRequest,
    ) -> Result<GetEvmTxResponse, tonic::Status> {
        self.inner.get_evm_tx(request).await.map(|r| r.into_inner())
    }

    #[instrument(skip(self))]
    pub async fn get_evm_tx_by_order_no(
        &mut self,
        request: GetEvmTxByOrderNoRequest,
    ) -> Result<GetEvmTxResponse, tonic::Status> {
        self.inner
            .get_evm_tx_by_order_no(request)
            .await
            .map(|r| r.into_inner())
    }
}
