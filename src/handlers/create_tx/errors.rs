use anyhow::Error;
use tonic::Status;

pub fn invalid_argument(err: Error) -> Error {
    Status::invalid_argument(err.to_string()).into()
}

pub fn internal(err: impl ToString) -> Error {
    Status::internal(err.to_string()).into()
}

