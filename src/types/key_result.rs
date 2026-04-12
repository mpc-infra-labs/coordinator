#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyResult {
    pub execution_id: String,
    pub key_id: String,
    pub address: String,
    pub public_key: String,
}
