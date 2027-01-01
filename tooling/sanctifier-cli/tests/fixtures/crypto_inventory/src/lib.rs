//! Test fixture for `sanctifier crypto-inventory`. Never built.
//! `docs/examples/cbom.json` is generated from this contract.
#![no_std]
use soroban_sdk::{contract, contractimpl, crypto::bls12_381::Bls12_381, Bytes, BytesN, Env, Vec};

#[contract]
pub struct HybridVault;

#[contractimpl]
impl HybridVault {
    /// Hybrid authorisation: a classical and a post-quantum signature.
    pub fn upgrade(env: Env, wasm: BytesN<32>, sig: BytesN<64>, pq_sig: BytesN<3309>) {
        let message: Bytes = env.crypto().sha256(&wasm.clone().into()).into();
        env.crypto()
            .ed25519_verify(&admin_key(&env), &message, &sig);
        env.crypto()
            .ml_dsa_65_verify(&admin_pq_key(&env), &message, &pq_sig, &context(&env));
        env.deployer().update_current_contract_wasm(wasm);
    }

    /// Withdraw against a Groth16 proof.
    pub fn withdraw(env: Env, proof: Proof, inputs: Vec<Fr>) {
        let bn = env.crypto().bn254();
        let vk_x = bn.g1_msm(ic(&env), inputs);
        assert!(bn.pairing_check(proof.g1(vk_x), proof.g2()), "bad proof");
    }

    pub fn committee_update(env: Env, message: Bytes, g1: Vec<G1>, g2: Vec<G2>) {
        verify_committee(&env.crypto().bls12_381(), message, g1, g2);
    }
}

/// BLS aggregate signature: BLS12-381 used for authorisation, not for a proof.
fn verify_committee(bls: &Bls12_381, message: Bytes, g1: Vec<G1>, mut g2: Vec<G2>) {
    g2.push_back(bls.hash_to_g2(&message, &dst(&message)));
    assert!(bls.pairing_check(g1, g2));
}

#[cfg(test)]
mod test {
    #[test]
    fn test_only_crypto_is_not_inventoried() {
        env.crypto().secp256k1_recover(&digest, &signature, 0);
    }
}
