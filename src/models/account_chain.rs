use chrono::Utc;
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::OnConflict;
use sea_orm::Set;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(schema_name = "account", table_name = "account_chain")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub account_id: Uuid,
    #[sea_orm(primary_key, auto_increment = false)]
    pub chain_id: i64,
    pub enabled: bool,
    pub create_time: DateTimeWithTimeZone,
    pub update_time: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Entity {
    pub async fn is_enabled(
        db: &DatabaseConnection,
        account_id: Uuid,
        chain_id: i64,
    ) -> Result<bool, DbErr> {
        let row = Entity::find()
            .filter(Column::AccountId.eq(account_id))
            .filter(Column::ChainId.eq(chain_id))
            .one(db)
            .await?;
        Ok(row.map(|m| m.enabled).unwrap_or(false))
    }

    pub async fn insert_default_enabled_chains(
        db: &DatabaseConnection,
        account_id: Uuid,
    ) -> Result<(), DbErr> {
        let now: DateTimeWithTimeZone = Utc::now().into();
        let models = [
            ActiveModel {
                account_id: Set(account_id),
                chain_id: Set(1), // Ethereum
                enabled: Set(true),
                create_time: Set(now),
                update_time: Set(now),
            },
            ActiveModel {
                account_id: Set(account_id),
                chain_id: Set(11155111), // Sepolia
                enabled: Set(true),
                create_time: Set(now),
                update_time: Set(now),
            },
        ];

        let on_conflict = OnConflict::columns([Column::AccountId, Column::ChainId])
            .do_nothing()
            .to_owned();

        Entity::insert_many(models)
            .on_conflict(on_conflict)
            .exec(db)
            .await?;

        Ok(())
    }
}
