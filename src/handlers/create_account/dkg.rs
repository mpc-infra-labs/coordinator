use crate::common::address::key_result_from_key_info;
use crate::proto::cosigner::CreateKeyRequest;
use crate::proto::cosigner_client::CosignerClient;
use crate::types::{ChainCryptoConfig, KeyResult};
use anyhow::Result;
use chrono::Utc;
use tracing::{info, warn};

fn new_execution_id_base(order_no: &str) -> String {
    let ts = Utc::now().timestamp_millis();
    format!("{}-{}", order_no, ts)
}

pub fn new_execution_id_key(order_no: &str) -> String {
    new_execution_id_base(order_no)
}

pub fn new_execution_id_aux(order_no: &str) -> String {
    new_execution_id_base(order_no)
}

/// TODO: PUT IN CONFIG
const MAX_DKG_ATTEMPTS: u32 = 5;
const MAX_AUX_GEN_ATTEMPTS: u32 = 3;

pub async fn create_key(
    cosigner: &CosignerClient,
    config: &ChainCryptoConfig,
    account_id: &str,
    execution_id_key: &str,
) -> Result<KeyResult> {
    let curve = config.curve.as_str().to_string();
    let scheme = config.algorithm.as_str().to_string();
    let protocol = config.protocol.as_str().to_string();

    let execution_id = execution_id_key.to_string();

    info!(
        account_id,
        execution_id = execution_id.as_str(),
        curve = curve.as_str(),
        scheme = scheme.as_str(),
        protocol = protocol.as_str(),
        "dkg create_key start"
    );

    let get_results = tokio::join!(
        cosigner.get_key_by_id(0, account_id.to_string()),
        cosigner.get_key_by_id(1, account_id.to_string()),
        cosigner.get_key_by_id(2, account_id.to_string()),
    );

    if let (Ok(k0), Ok(k1), Ok(k2)) = get_results {
        if k0.id == k1.id && k1.id == k2.id && !k0.id.is_empty() {
            if k0.pub_key != k1.pub_key || k1.pub_key != k2.pub_key {
                anyhow::bail!("cosigner get_key_by_id pub_key mismatch");
            }
            info!(
                account_id,
                execution_id = execution_id.as_str(),
                "dkg create_key reused existing key"
            );
            return key_result_from_key_info(&k0, execution_id, config.curve, config.algorithm);
        }
    } else {
        let (r0, r1, r2) = get_results;
        warn!(
            account_id,
            execution_id = execution_id.as_str(),
            e0 = r0.as_ref().err().map(|e| e.to_string()).unwrap_or_default(),
            e1 = r1.as_ref().err().map(|e| e.to_string()).unwrap_or_default(),
            e2 = r2.as_ref().err().map(|e| e.to_string()).unwrap_or_default(),
            "dkg get_key_by_id had errors"
        );
    }

    // 未查到则 create，失败则重试
    for attempt in 1..=MAX_DKG_ATTEMPTS {
        let create_request = CreateKeyRequest {
            id: account_id.to_string(),
            execution_id: execution_id.clone(),
            curve: curve.clone(),
            scheme: scheme.clone(),
            protocol: protocol.clone(),
        };

        let (r0, r1, r2) = tokio::join!(
            cosigner.create_key(0, create_request.clone()),
            cosigner.create_key(1, create_request.clone()),
            cosigner.create_key(2, create_request),
        );

        match (r0, r1, r2) {
            (Ok(k0), Ok(k1), Ok(k2)) => {
                if k0.pub_key != k1.pub_key || k1.pub_key != k2.pub_key {
                    anyhow::bail!("cosigner pub_key mismatch");
                }
                info!(
                    account_id,
                    execution_id = execution_id.as_str(),
                    attempt,
                    "dkg create_key ok"
                );
                return key_result_from_key_info(&k0, execution_id, config.curve, config.algorithm);
            }
            (r0, r1, r2) => {
                warn!(
                    account_id,
                    execution_id = execution_id.as_str(),
                    attempt,
                    e0 = r0.err().map(|e| e.to_string()).unwrap_or_default(),
                    e1 = r1.err().map(|e| e.to_string()).unwrap_or_default(),
                    e2 = r2.err().map(|e| e.to_string()).unwrap_or_default(),
                    "dkg create_key attempt failed"
                );
                continue;
            }
        }
    }

    anyhow::bail!("create_key failed after {} attempts", MAX_DKG_ATTEMPTS)
}

pub async fn run_aux_gen(
    cosigner: &CosignerClient,
    account_id: &str,
    execution_id_aux: &str,
) -> Result<()> {
    let execution_id_aux = execution_id_aux.to_string();

    info!(
        account_id,
        execution_id = execution_id_aux.as_str(),
        "dkg aux_gen start"
    );

    for attempt in 1..=MAX_AUX_GEN_ATTEMPTS {
        let (r0, r1, r2) = tokio::join!(
            cosigner.create_key_aux(0, account_id.to_string(), execution_id_aux.clone()),
            cosigner.create_key_aux(1, account_id.to_string(), execution_id_aux.clone()),
            cosigner.create_key_aux(2, account_id.to_string(), execution_id_aux.clone()),
        );

        if r0.is_ok() && r1.is_ok() && r2.is_ok() {
            info!(
                account_id,
                execution_id = execution_id_aux.as_str(),
                attempt,
                "dkg aux_gen ok"
            );
            return Ok(());
        }

        warn!(
            account_id,
            execution_id = execution_id_aux.as_str(),
            attempt,
            e0 = r0.err().map(|e| e.to_string()).unwrap_or_default(),
            e1 = r1.err().map(|e| e.to_string()).unwrap_or_default(),
            e2 = r2.err().map(|e| e.to_string()).unwrap_or_default(),
            "dkg aux_gen attempt failed"
        );
    }

    anyhow::bail!(
        "create_key_aux failed after {} attempts",
        MAX_AUX_GEN_ATTEMPTS
    )
}
