use crate::types::AccountCreationStatus;
use chrono::Utc;
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::OnConflict;
use sea_orm::{ActiveValue::NotSet, Set};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(schema_name = "account", table_name = "account")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    #[sea_orm(version)]
    pub generation: i64,
    #[sea_orm(unique)]
    pub order_no: String,
    pub curve: String,
    pub algorithm: String,
    pub key_id: String,
    pub execution_id: Option<String>,
    pub execution_id_aux: Option<String>,
    /// key_created = key 已生成、待 aux_gen；completed = 全部完成。迁移时建议 DEFAULT 'completed'。
    pub creation_status: String,
    pub address: String,
    pub public_key: String,
    pub create_time: DateTimeWithTimeZone,
    pub update_time: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

pub struct CreateAccountRecordParams {
    pub id: Uuid,
    pub order_no: String,
    pub curve: String,
    pub algorithm: String,
    pub key_id: String,
    pub execution_id: String,
    pub execution_id_aux: Option<String>,
    pub creation_status: String,
    pub address: String,
    pub public_key: String,
}

impl Entity {
    pub async fn get_by_id(db: &DatabaseConnection, id: Uuid) -> Result<Option<Model>, DbErr> {
        Entity::find_by_id(id).one(db).await
    }

    pub async fn get_by_address(
        db: &DatabaseConnection,
        address: &str,
    ) -> Result<Option<Model>, DbErr> {
        Entity::find()
            .filter(Column::Address.eq(address))
            .one(db)
            .await
    }

    pub async fn get_by_order_no(
        db: &DatabaseConnection,
        order_no: &str,
    ) -> Result<Option<Model>, DbErr> {
        Entity::find()
            .filter(Column::OrderNo.eq(order_no))
            .one(db)
            .await
    }

    pub async fn update_creation_status_to_completed(
        db: &DatabaseConnection,
        order_no: &str,
    ) -> Result<Model, DbErr> {
        let now = Utc::now();
        let target = Entity::find()
            .filter(Column::OrderNo.eq(order_no))
            .one(db)
            .await?
            .ok_or(DbErr::RecordNotFound("account not found".to_string()))?;
        let mut active: ActiveModel = target.into();
        active.creation_status = Set(AccountCreationStatus::Completed.as_str().to_string());
        if active.execution_id_aux.is_not_set() {
            active.execution_id_aux = Set(Some(format!("{}-aux", order_no)));
        }
        active.update_time = Set(now.into());
        active.update(db).await
    }

    #[allow(dead_code)]
    pub async fn update_execution_id_key(
        db: &DatabaseConnection,
        order_no: &str,
        execution_id: String,
    ) -> Result<Model, DbErr> {
        let now = Utc::now();
        let target = Entity::find()
            .filter(Column::OrderNo.eq(order_no))
            .one(db)
            .await?
            .ok_or(DbErr::RecordNotFound("account not found".to_string()))?;
        let mut active: ActiveModel = target.into();
        active.execution_id = Set(Some(execution_id));
        active.update_time = Set(now.into());
        active.update(db).await
    }

    pub async fn update_execution_id_aux(
        db: &DatabaseConnection,
        order_no: &str,
        execution_id_aux: String,
    ) -> Result<Model, DbErr> {
        let now = Utc::now();
        let target = Entity::find()
            .filter(Column::OrderNo.eq(order_no))
            .one(db)
            .await?
            .ok_or(DbErr::RecordNotFound("account not found".to_string()))?;
        let mut active: ActiveModel = target.into();
        active.execution_id_aux = Set(Some(execution_id_aux));
        active.update_time = Set(now.into());
        active.update(db).await
    }

    pub async fn upsert_record(
        db: &DatabaseConnection,
        params: CreateAccountRecordParams,
    ) -> Result<Model, DbErr> {
        let now = Utc::now();
        let active_model = ActiveModel {
            id: Set(params.id),
            generation: NotSet,
            order_no: Set(params.order_no),
            curve: Set(params.curve),
            algorithm: Set(params.algorithm),
            key_id: Set(params.key_id),
            execution_id: Set(Some(params.execution_id)),
            execution_id_aux: Set(params.execution_id_aux),
            creation_status: Set(params.creation_status),
            address: Set(params.address),
            public_key: Set(params.public_key),
            create_time: Set(now.into()),
            update_time: Set(now.into()),
        };

        let on_conflict = OnConflict::column(Column::OrderNo)
            .update_columns([
                Column::Curve,
                Column::Algorithm,
                Column::KeyId,
                Column::ExecutionId,
                Column::ExecutionIdAux,
                Column::CreationStatus,
                Column::Address,
                Column::PublicKey,
                Column::UpdateTime,
            ])
            .to_owned();

        Entity::insert(active_model)
            .on_conflict(on_conflict)
            .exec_with_returning(db)
            .await
    }
}
