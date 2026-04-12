use crate::types::{NotifyStatus, TransactionStatus};
use chrono::Utc;
use sea_orm::entity::prelude::*;
use sea_orm::{ActiveValue::NotSet, Set};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(schema_name = "transaction", table_name = "transaction")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    #[sea_orm(version)]
    pub generation: i64,
    #[sea_orm(unique)]
    pub order_no: String,
    #[sea_orm(unique)]
    pub tx_id: String,
    pub status: String,
    pub notify_status: String,
    pub payload: Option<String>,
    pub chain_id: String,
    pub from_address: Option<String>,
    #[sea_orm(column_name = "type")]
    pub tx_type: String,
    pub recipient_address: Option<String>,
    pub value: Option<String>,
    pub gas_limit: Option<i64>,
    pub spender_address: Option<String>,
    pub token_address: Option<String>,
    pub token_amount: Option<String>,
    pub token_decimals: Option<i32>,
    pub data: Option<String>,
    pub meta: Option<String>,
    pub max_fee_per_gas: Option<String>,
    pub max_priority_fee_per_gas: Option<String>,
    pub payload_hash: Option<String>,
    pub sign_execution_id: Option<String>,
    pub signature_r: Option<String>,
    pub signature_s: Option<String>,
    pub signature_v: Option<i64>,
    pub tx_hash: Option<String>,
    pub create_time: DateTimeWithTimeZone,
    pub update_time: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

pub struct CreateTransactionParams {
    pub order_no: String,
    pub tx_id: String,
    pub status: String,
    pub chain_id: String,
    pub from_address: Option<String>,
    pub tx_type: String,
    pub recipient_address: Option<String>,
    pub value: Option<String>,
    pub gas_limit: Option<i64>,
    pub spender_address: Option<String>,
    pub token_address: Option<String>,
    pub token_amount: Option<String>,
    pub token_decimals: Option<i32>,
    pub data: Option<String>,
    pub meta: Option<String>,
    pub max_fee_per_gas: Option<String>,
    pub max_priority_fee_per_gas: Option<String>,
    pub payload_hash: Option<String>,
}

impl Entity {
    pub async fn get_by_order_no(
        db: &DatabaseConnection,
        order_no: &str,
    ) -> Result<Option<Model>, DbErr> {
        Entity::find()
            .filter(Column::OrderNo.eq(order_no))
            .one(db)
            .await
    }

    pub async fn get_by_tx_id(
        db: &DatabaseConnection,
        tx_id: &str,
    ) -> Result<Option<Model>, DbErr> {
        Entity::find().filter(Column::TxId.eq(tx_id)).one(db).await
    }

    pub async fn get_pending_tx_ids(db: &DatabaseConnection) -> Result<Vec<String>, DbErr> {
        let rows = Entity::find()
            .filter(Column::Status.is_in([
                TransactionStatus::CREATED.as_str(),
                TransactionStatus::SIGNED.as_str(),
            ]))
            .all(db)
            .await?;
        Ok(rows.into_iter().map(|m| m.tx_id).collect())
    }

    pub async fn get_final_with_pending_notify(
        db: &DatabaseConnection,
    ) -> Result<Vec<Model>, DbErr> {
        let final_statuses: Vec<&str> = [
            TransactionStatus::SUCCEEDED,
            TransactionStatus::OFF_CHAIN_FAILED,
            TransactionStatus::MEMPOOL_FAILED,
            TransactionStatus::ON_CHAIN_FAILED,
        ]
        .iter()
        .map(|s| s.as_str())
        .collect();

        Entity::find()
            .filter(Column::Status.is_in(final_statuses))
            .filter(Column::NotifyStatus.eq(NotifyStatus::PENDING.as_str()))
            .all(db)
            .await
    }

    pub async fn get_broadcasted(db: &DatabaseConnection) -> Result<Vec<Model>, DbErr> {
        Entity::find()
            .filter(Column::Status.eq(TransactionStatus::BROADCASTED.as_str()))
            .all(db)
            .await
    }

    pub async fn update_sign_execution_id(
        db: &DatabaseConnection,
        tx_id: &str,
        sign_execution_id: String,
    ) -> Result<Model, DbErr> {
        let tx = Entity::find()
            .filter(Column::TxId.eq(tx_id))
            .one(db)
            .await?
            .ok_or_else(|| DbErr::RecordNotFound("transaction not found".to_string()))?;

        let mut active: ActiveModel = tx.into();
        active.sign_execution_id = Set(Some(sign_execution_id));
        active.update_time = Set(Utc::now().into());
        active.update(db).await
    }

    pub async fn update_signature_and_status(
        db: &DatabaseConnection,
        tx_id: &str,
        signature_r: String,
        signature_s: String,
        signature_v: i64,
        status: &str,
    ) -> Result<Model, DbErr> {
        let tx = Entity::find()
            .filter(Column::TxId.eq(tx_id))
            .one(db)
            .await?
            .ok_or_else(|| DbErr::RecordNotFound("transaction not found".to_string()))?;

        let mut active: ActiveModel = tx.into();
        active.signature_r = Set(Some(signature_r));
        active.signature_s = Set(Some(signature_s));
        active.signature_v = Set(Some(signature_v));
        active.status = Set(status.to_string());
        active.update_time = Set(Utc::now().into());

        active.update(db).await
    }

    pub async fn update_final_status(
        db: &DatabaseConnection,
        tx_id: &str,
        status: &str,
        tx_hash: Option<String>,
    ) -> Result<Model, DbErr> {
        let tx = Entity::find()
            .filter(Column::TxId.eq(tx_id))
            .one(db)
            .await?
            .ok_or_else(|| DbErr::RecordNotFound("transaction not found".to_string()))?;

        let mut active: ActiveModel = tx.into();
        active.status = Set(status.to_string());
        active.tx_hash = Set(tx_hash);
        active.update_time = Set(Utc::now().into());

        active.update(db).await
    }

    pub async fn insert_record(
        db: &DatabaseConnection,
        params: CreateTransactionParams,
    ) -> Result<Model, DbErr> {
        let now = Utc::now();
        let active_model = ActiveModel {
            id: Set(Uuid::now_v7()),
            generation: NotSet,
            order_no: Set(params.order_no),
            tx_id: Set(params.tx_id),
            status: Set(params.status),
            notify_status: Set(NotifyStatus::PENDING.as_str().to_string()),
            payload: Set(None),
            chain_id: Set(params.chain_id),
            from_address: Set(params.from_address),
            tx_type: Set(params.tx_type),
            recipient_address: Set(params.recipient_address),
            value: Set(params.value),
            gas_limit: Set(params.gas_limit),
            spender_address: Set(params.spender_address),
            token_address: Set(params.token_address),
            token_amount: Set(params.token_amount),
            token_decimals: Set(params.token_decimals),
            data: Set(params.data),
            meta: Set(params.meta),
            max_fee_per_gas: Set(params.max_fee_per_gas),
            max_priority_fee_per_gas: Set(params.max_priority_fee_per_gas),
            payload_hash: Set(params.payload_hash),
            sign_execution_id: Set(None),
            signature_r: Set(None),
            signature_s: Set(None),
            signature_v: Set(None),
            tx_hash: Set(None),
            create_time: Set(now.into()),
            update_time: Set(now.into()),
        };

        Entity::insert(active_model).exec_with_returning(db).await
    }
}
