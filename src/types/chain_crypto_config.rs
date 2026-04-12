use super::{Algorithm, Chain, Curve, Protocol};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainCryptoConfig {
    pub chain: Chain,
    pub curve: Curve,
    pub algorithm: Algorithm,
    pub protocol: Protocol,
}
