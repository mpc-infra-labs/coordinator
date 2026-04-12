mod dkg;
mod errors;
mod idempotency;
mod persist;
mod validate;

use crate::common::chain_crypto_config::resolve_chain_config;
use crate::models::account::Model as Account;
use crate::models::account::Entity as AccountEntity;
use crate::proto::coordinator::{CreateAccountRequest, CreateAccountResponse};
use crate::proto::cosigner_client::CosignerClient;
use crate::types::{AccountCreationStatus, Chain};
use sea_orm::DatabaseConnection;
use tracing::{info, warn};
use uuid::Uuid;

fn to_response(account: &Account) -> CreateAccountResponse {
    CreateAccountResponse {
        order_no: account.order_no.clone(),
        account_id: account.id.to_string(),
        address: account.address.clone(),
        public_key: account.public_key.clone(),
    }
}

const MAX_ROUNDS: u32 = 3;

/// 当前account创建核心逻辑：
/// 1. 数据库中不存在account，则创建key，并创建aux，然后更新account状态为completed
///    1.1 如果创建key失败，则返回错误, 且不创建account
///    1.2 如果创建aux失败，则返回错误, 创建account，状态为key_created，下次只会重试创建aux
/// 2. 数据库中存在account，则判断account状态为key_created，创建aux，然后更新account状态为completed
///    2.1 aux: 优先复用 DB 中的 execution_id_aux；轮内耗尽才开新轮, 最多尝试3轮
/// 3. 数据库中存在account，则判断account状态为completed，则直接返回
pub async fn create_account(
    db: &DatabaseConnection,
    cosigner: &CosignerClient,
    request: CreateAccountRequest,
) -> Result<CreateAccountResponse, anyhow::Error> {
    validate::validate_request(&request)?;
    info!(order_no = request.order_no.as_str(), "create_account start");

    let config =
        resolve_chain_config(Chain::Sepolia.id()).map_err(errors::invalid_argument)?;

    if let Some(existing) = idempotency::find_existing_account(db, &request.order_no).await? {
        if existing.creation_status == AccountCreationStatus::KeyCreated.as_str() {
            // aux: 优先复用 DB 中的 execution_id_aux；轮内耗尽才开新轮
            let mut execution_id_aux = existing
                .execution_id_aux
                .clone()
                .unwrap_or_else(|| dkg::new_execution_id_aux(&request.order_no));
            if existing.execution_id_aux.is_none() {
                let _ = AccountEntity::update_execution_id_aux(
                    db,
                    &request.order_no,
                    execution_id_aux.clone(),
                )
                .await?;
            }

            let mut round = 0;
            loop {
                match dkg::run_aux_gen(cosigner, &existing.key_id, &execution_id_aux).await {
                    Ok(()) => break,
                    Err(e) => {
                        round += 1;
                        if round >= MAX_ROUNDS {
                            warn!(
                                order_no = request.order_no.as_str(),
                                error = e.to_string(),
                                "create_account aux_gen failed"
                            );
                            return Err(e);
                        }
                        execution_id_aux = dkg::new_execution_id_aux(&request.order_no);
                        let _ = AccountEntity::update_execution_id_aux(
                            db,
                            &request.order_no,
                            execution_id_aux.clone(),
                        )
                        .await?;
                    }
                }
            }
            let account =
                persist::update_account_to_completed(db, &request.order_no).await?;
            info!(
                order_no = request.order_no.as_str(),
                account_id = account.id.to_string(),
                "create_account completed (aux retried)"
            );
            return Ok(to_response(&account));
        }
        info!(
            order_no = request.order_no.as_str(),
            account_id = existing.id.to_string(),
            status = existing.creation_status.as_str(),
            "create_account reused existing"
        );
        return Ok(to_response(&existing));
    }

    let account_id = Uuid::now_v7();
    let account_id_str = account_id.to_string();
    let mut key_round = 0;
    let mut execution_id_key = dkg::new_execution_id_key(&request.order_no);
    let key_result = loop {
        match dkg::create_key(cosigner, &config, &account_id_str, &execution_id_key).await {
            Ok(r) => break r,
            Err(e) => {
                key_round += 1;
                if key_round >= MAX_ROUNDS {
                    warn!(
                        order_no = request.order_no.as_str(),
                        account_id = account_id_str.as_str(),
                        error = e.to_string(),
                        "create_account create_key failed"
                    );
                    return Err(e);
                }
                execution_id_key = dkg::new_execution_id_key(&request.order_no);
            }
        }
    };

    let execution_id_aux = dkg::new_execution_id_aux(&request.order_no);

    let _ = persist::persist_account(
        db,
        &request,
        account_id,
        &config,
        &key_result,
        Some(execution_id_aux.clone()),
        AccountCreationStatus::KeyCreated.as_str(),
    )
    .await?;

    let mut execution_id_aux_round = execution_id_aux;
    let mut aux_round = 0;
    loop {
        match dkg::run_aux_gen(cosigner, &key_result.key_id, &execution_id_aux_round).await {
            Ok(()) => break,
            Err(e) => {
                aux_round += 1;
                if aux_round >= MAX_ROUNDS {
                    warn!(
                        order_no = request.order_no.as_str(),
                        account_id = account_id_str.as_str(),
                        error = e.to_string(),
                        "create_account aux_gen failed (new account)"
                    );
                    return Err(e);
                }
                execution_id_aux_round = dkg::new_execution_id_aux(&request.order_no);
                let _ = AccountEntity::update_execution_id_aux(
                    db,
                    &request.order_no,
                    execution_id_aux_round.clone(),
                )
                .await?;
            }
        }
    }

    let account = persist::update_account_to_completed(db, &request.order_no).await?;
    info!(
        order_no = request.order_no.as_str(),
        account_id = account.id.to_string(),
        "create_account completed"
    );

    Ok(to_response(&account))
}
