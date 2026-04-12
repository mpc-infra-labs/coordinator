use crate::proto::coordinator::CreateAccountRequest;
use anyhow::Result;
use tonic::Status;

pub fn validate_request(request: &CreateAccountRequest) -> Result<()> {
    let order_no = request.order_no.trim();
    if order_no.is_empty() {
        return Err(Status::invalid_argument("order_no must not be empty").into());
    }
    if order_no.len() > 128 {
        return Err(Status::invalid_argument("order_no is too long").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_request;
    use crate::proto::coordinator::CreateAccountRequest;

    #[test]
    fn rejects_empty_order_no() {
        let request = CreateAccountRequest {
            order_no: "  ".to_string(),
        };
        assert!(validate_request(&request).is_err());
    }
}
