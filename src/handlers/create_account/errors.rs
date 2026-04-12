use anyhow::Error;
use sea_orm::DbErr;
use tonic::Status;

pub fn invalid_argument(err: Error) -> Error {
    Status::invalid_argument(err.to_string()).into()
}

pub fn map_database_error(err: DbErr) -> Error {
    let message = err.to_string();
    if message.contains("duplicate key") || message.contains("23505") {
        return Status::already_exists("account already exists").into();
    }
    Status::internal(message).into()
}
