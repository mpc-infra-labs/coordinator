pub mod chain_processor {
    tonic::include_proto!("chain_processor");
}

pub mod cosigner {
    tonic::include_proto!("cosigner.v1");
}

pub mod chain_processor_client;
pub mod coordinator_impl;
pub mod cosigner_client;

pub mod coordinator {
    tonic::include_proto!("coordinator");
}

#[allow(unused_imports)] // TODO: REMOVE THIS AFTER IMPLEMENTATION
pub use chain_processor_client::ChainProcessorClient;
pub use coordinator_impl::coordinator_grpc_server;
pub use cosigner_client::CosignerClient;
