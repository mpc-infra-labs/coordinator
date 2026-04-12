use anyhow::{bail, Result};
use secp256k1::PublicKey;
use sha3::{Digest, Keccak256};

use crate::proto::cosigner::KeyInfo;
use crate::types::{Algorithm, Curve, KeyResult};

pub fn pub_key_to_address(pub_key: &[u8], curve: Curve, algorithm: Algorithm) -> Result<String> {
    match (curve, algorithm) {
        (Curve::Secp256k1, Algorithm::Ecdsa) => secp256k1_ecdsa_to_eth_address(pub_key),
    }
}

fn secp256k1_ecdsa_to_eth_address(pub_key: &[u8]) -> Result<String> {
    let uncompressed_xy: [u8; 64] = match pub_key.len() {
        // Uncompressed SEC1: 0x04 || X(32) || Y(32)
        65 if pub_key[0] == 0x04 => pub_key[1..65].try_into().expect("slice length checked"),
        // Raw X(32) || Y(32)
        64 => pub_key.try_into().expect("slice length checked"),
        // Compressed SEC1: 0x02/0x03 || X(32)
        33 => {
            let pk = PublicKey::from_slice(pub_key)?;
            let uncompressed = pk.serialize_uncompressed(); // 65 bytes, starts with 0x04
            uncompressed[1..65]
                .try_into()
                .expect("slice length checked")
        }
        _ => bail!("unsupported secp256k1 pub_key length: {}", pub_key.len()),
    };
    let digest = Keccak256::digest(uncompressed_xy);
    Ok(format!("0x{}", hex::encode(&digest[12..32])))
}

pub fn key_result_from_key_info(
    info: &KeyInfo,
    execution_id: String,
    curve: Curve,
    algorithm: Algorithm,
) -> Result<KeyResult> {
    let address = pub_key_to_address(&info.pub_key, curve, algorithm)?;
    Ok(KeyResult {
        execution_id,
        key_id: info.id.clone(),
        address,
        public_key: hex::encode(&info.pub_key),
    })
}
