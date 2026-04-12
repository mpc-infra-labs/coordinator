use thiserror::Error;

#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransactionStatus {
    CREATED,
    SIGNED,
    BROADCASTED,
    SUCCEEDED,
    OFF_CHAIN_FAILED,
    MEMPOOL_FAILED,
    ON_CHAIN_FAILED,
}

#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotifyStatus {
    PENDING,
    SUCCEEDED,
    FAILED,
}

#[derive(Debug, Error)]
#[error("invalid state transition: {from} -> {to}")]
#[allow(dead_code)]
pub struct InvalidTransition {
    pub from: String,
    pub to: String,
}

impl TransactionStatus {
    /// 终态：不再需要 pending_tx 处理，仅由 status_update 更新
    pub fn is_final(&self) -> bool {
        matches!(
            self,
            Self::SUCCEEDED | Self::OFF_CHAIN_FAILED | Self::MEMPOOL_FAILED | Self::ON_CHAIN_FAILED
        )
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::CREATED => "created",
            Self::SIGNED => "signed",
            Self::BROADCASTED => "broadcasted",
            Self::SUCCEEDED => "succeeded",
            Self::OFF_CHAIN_FAILED => "off_chain_failed",
            Self::MEMPOOL_FAILED => "mempool_failed",
            Self::ON_CHAIN_FAILED => "on_chain_failed",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "created" => Some(Self::CREATED),
            "signed" => Some(Self::SIGNED),
            "broadcasted" => Some(Self::BROADCASTED),
            "succeeded" => Some(Self::SUCCEEDED),
            "off_chain_failed" => Some(Self::OFF_CHAIN_FAILED),
            "mempool_failed" => Some(Self::MEMPOOL_FAILED),
            "on_chain_failed" => Some(Self::ON_CHAIN_FAILED),
            _ => None,
        }
    }
}

impl NotifyStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PENDING => "pending",
            Self::SUCCEEDED => "succeeded",
            Self::FAILED => "failed",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "pending" => Some(Self::PENDING),
            "succeeded" => Some(Self::SUCCEEDED),
            "failed" => Some(Self::FAILED),
            _ => None,
        }
    }
}

impl std::fmt::Display for TransactionStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
