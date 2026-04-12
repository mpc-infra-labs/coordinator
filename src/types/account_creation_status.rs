#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountCreationStatus {
    KeyCreated,
    Completed,
}

impl AccountCreationStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            AccountCreationStatus::KeyCreated => "key_created",
            AccountCreationStatus::Completed => "completed",
        }
    }
}
