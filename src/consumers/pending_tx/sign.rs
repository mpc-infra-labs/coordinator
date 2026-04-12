use crate::proto::cosigner_client::CosignerClient;
use anyhow::Result;
use num_bigint::BigUint;
use tracing::debug;

pub async fn create_signature(
    cosigner: &CosignerClient,
    execution_id: &str,
    key_id: &str,
    payload: Vec<u8>,
) -> Result<Vec<u8>> {
    debug!(
        "sign::create_signature execution_id={} key_id={}",
        execution_id, key_id
    );
    let (r0, r1, r2) = tokio::join!(
        cosigner.create_signature(
            0,
            execution_id.to_string(),
            key_id.to_string(),
            payload.clone()
        ),
        cosigner.create_signature(
            1,
            execution_id.to_string(),
            key_id.to_string(),
            payload.clone()
        ),
        cosigner.create_signature(2, execution_id.to_string(), key_id.to_string(), payload),
    );

    let i0 = r0?;
    let i1 = r1?;
    let i2 = r2?;

    if i0.signature.len() != 65 || i1.signature.len() != 65 || i2.signature.len() != 65 {
        anyhow::bail!(
            "unexpected signature length (need 65) len0={} len1={} len2={}",
            i0.signature.len(),
            i1.signature.len(),
            i2.signature.len()
        );
    }

    if i0.signature != i1.signature || i1.signature != i2.signature {
        anyhow::bail!("cosigner returned mismatched signatures");
    }
    debug!(
        "sign::create_signature done sig_len={}",
        i0.signature.len()
    );
    Ok(i0.signature)
}

pub fn parse_signature_to_r_s_v(sig: &[u8]) -> Result<(String, String, u32)> {
    if sig.len() != 65 {
        anyhow::bail!("expected 65-byte signature, got {}", sig.len());
    }
    let r = BigUint::from_bytes_be(&sig[0..32]).to_string();
    let s = BigUint::from_bytes_be(&sig[32..64]).to_string();
    let v = sig[64] as u32;
    Ok((r, s, v))
}
