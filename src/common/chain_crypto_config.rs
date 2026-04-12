use anyhow::Result;

use crate::types::{Algorithm, Chain, ChainCryptoConfig, Curve, Protocol};

pub fn resolve_chain_config(chain_id: u64) -> Result<ChainCryptoConfig> {
    let chain = Chain::try_from_id(chain_id)
        .ok_or_else(|| anyhow::anyhow!("unsupported chain_id: {chain_id}"))?;
    Ok(ChainCryptoConfig {
        chain,
        curve: Curve::Secp256k1,
        algorithm: Algorithm::Ecdsa,
        protocol: Protocol::Synedrion,
    })
}

#[cfg(test)]
mod tests {
    use super::resolve_chain_config;
    use crate::types::{Algorithm, Chain, Curve, Protocol};

    #[test]
    fn resolves_supported_chain() {
        let config = resolve_chain_config(1).expect("must resolve");
        assert_eq!(config.chain, Chain::Ethereum);
        assert_eq!(config.curve, Curve::Secp256k1);
        assert_eq!(config.algorithm, Algorithm::Ecdsa);
        assert_eq!(config.protocol, Protocol::Synedrion);
    }

    #[test]
    fn rejects_unsupported_chain() {
        let err = resolve_chain_config(999999).expect_err("must reject");
        assert!(err.to_string().contains("unsupported chain_id"));
    }
}
