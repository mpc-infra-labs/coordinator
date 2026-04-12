#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Chain {
    Ethereum = 1,
    Sepolia = 11155111,
}

impl Chain {
    pub fn id(self) -> u64 {
        self as u64
    }

    pub fn try_from_id(id: u64) -> Option<Self> {
        match id {
            1 => Some(Self::Ethereum),
            11155111 => Some(Self::Sepolia),
            _ => None,
        }
    }
}
