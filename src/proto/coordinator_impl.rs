//! Coordinator gRPC 服务端实现

use super::coordinator::coordinator_service_server::{
    CoordinatorService, CoordinatorServiceServer,
};
use super::coordinator::{
    CreateAccountRequest, CreateAccountResponse, CreateTxRequest, CreateTxResponse,
    GetTxByOrderNoRequest, GetTxRequest, GetTxResponse,
};
use crate::handlers;
use crate::proto::chain_processor_client::ChainProcessorClient;
use crate::proto::cosigner_client::CosignerClient;
use lapin::Channel;
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use tokio::sync::Mutex;
use tonic::{Request, Response, Status};

pub struct CoordinatorServiceImpl {
    db: DatabaseConnection,
    cosigner: Arc<CosignerClient>,
    chain_processor: Arc<Mutex<ChainProcessorClient>>,
    mq_channel: Arc<Channel>,
    queue_tx_pending: String,
}

impl CoordinatorServiceImpl {
    pub fn new(
        db: DatabaseConnection,
        cosigner: Arc<CosignerClient>,
        chain_processor: Arc<Mutex<ChainProcessorClient>>,
        mq_channel: Arc<Channel>,
        queue_tx_pending: String,
    ) -> Self {
        Self {
            db,
            cosigner,
            chain_processor,
            mq_channel,
            queue_tx_pending,
        }
    }
}

fn map_handler_error(error: anyhow::Error) -> Status {
    if let Some(status) = error.downcast_ref::<Status>() {
        return status.clone();
    }
    Status::internal(error.to_string())
}

#[tonic::async_trait]
impl CoordinatorService for CoordinatorServiceImpl {
    async fn create_account(
        &self,
        request: Request<CreateAccountRequest>,
    ) -> Result<Response<CreateAccountResponse>, Status> {
        handlers::create_account::create_account(
            &self.db,
            self.cosigner.as_ref(),
            request.into_inner(),
        )
        .await
        .map(Response::new)
        .map_err(map_handler_error)
    }

    async fn create_tx(
        &self,
        request: Request<CreateTxRequest>,
    ) -> Result<Response<CreateTxResponse>, Status> {
        handlers::create_tx::create_tx(
            &self.db,
            self.chain_processor.clone(),
            self.mq_channel.as_ref(),
            &self.queue_tx_pending,
            request.into_inner(),
        )
        .await
        .map(Response::new)
        .map_err(map_handler_error)
    }

    async fn get_tx(
        &self,
        request: Request<GetTxRequest>,
    ) -> Result<Response<GetTxResponse>, Status> {
        handlers::get_tx::get_tx(&self.db, request.into_inner())
            .await
            .map(Response::new)
            .map_err(map_handler_error)
    }

    async fn get_tx_by_order_no(
        &self,
        request: Request<GetTxByOrderNoRequest>,
    ) -> Result<Response<GetTxResponse>, Status> {
        handlers::get_tx::get_tx_by_order_no(&self.db, request.into_inner())
            .await
            .map(Response::new)
            .map_err(map_handler_error)
    }
}

pub fn coordinator_grpc_server(
    db: DatabaseConnection,
    cosigner: Arc<CosignerClient>,
    chain_processor: Arc<Mutex<ChainProcessorClient>>,
    mq_channel: Arc<Channel>,
    queue_tx_pending: String,
) -> CoordinatorServiceServer<CoordinatorServiceImpl> {
    CoordinatorServiceServer::new(CoordinatorServiceImpl::new(
        db,
        cosigner,
        chain_processor,
        mq_channel,
        queue_tx_pending,
    ))
}
