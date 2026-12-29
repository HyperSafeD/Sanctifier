// Deliberately vulnerable post-quantum vault: one function per PQ rule.
// Used by tests/pq_rules_fixture_test.rs. Not compiled.
#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, Bytes, BytesN, Env};

#[contracttype]
pub enum DataKey {
    EdKey,
    PqKey,
}

const PQ_SIG_LEN: u32 = 4627;

#[contract]
pub struct PqVault;

#[contractimpl]
impl PqVault {
    // PQ001: upgrade authority is Ed25519 only.
    pub fn upgrade(env: Env, wasm: BytesN<32>, sig: BytesN<64>) {
        let ed: BytesN<32> = env.storage().instance().get(&DataKey::EdKey).unwrap();
        env.crypto().ed25519_verify(&ed, &wasm.clone().into(), &sig);
        env.deployer().update_current_contract_wasm(wasm);
    }

    // PQ002: empty context, message bound to nothing.
    pub fn withdraw(env: Env, to: Address, amount: i128, sig: BytesN<3309>) {
        let pk: BytesN<1952> = env.storage().instance().get(&DataKey::PqKey).unwrap();
        let msg = Bytes::from_array(&env, &amount.to_be_bytes());
        env.crypto().ml_dsa_65_verify(&pk, &msg, &sig, &Bytes::new(&env));
        token(&env).transfer(&vault(&env), &to, &amount);
    }

    // PQ003: anyone can replace the post-quantum key.
    pub fn set_pq_key(env: Env, key: BytesN<1952>) {
        env.storage().instance().set(&DataKey::PqKey, &key);
    }

    // PQ004: classical signature accepted instead of ML-DSA.
    pub fn execute(env: Env, msg: Bytes, pq_sig: Option<BytesN<3309>>, ed_sig: BytesN<64>) {
        if let Some(sig) = pq_sig {
            let ctx = Bytes::from_slice(&env, b"pqvault:execute:v1");
            env.crypto().ml_dsa_65_verify(&pq_key(&env), &msg, &sig, &ctx);
        } else {
            let ed: BytesN<32> = env.storage().instance().get(&DataKey::EdKey).unwrap();
            env.crypto().ed25519_verify(&ed, &msg, &ed_sig);
        }
    }

    // PQ005: value moves on a BN254 proof alone.
    pub fn claim(env: Env, to: Address, amount: i128, proof: Proof) {
        Self::check_proof(&env, &proof);
        token(&env).transfer(&vault(&env), &to, &amount);
    }

    // PQ006: signature length of ML-DSA-87 in an ML-DSA-65 contract.
    pub fn verify_raw(env: Env, msg: Bytes, sig: Bytes) {
        assert_eq!(sig.len(), PQ_SIG_LEN);
        let ctx = Bytes::from_slice(&env, b"pqvault:raw:v1");
        env.crypto().ml_dsa_65_verify(&pq_key(&env), &msg, &sig.try_into().unwrap(), &ctx);
    }

    fn check_proof(env: &Env, proof: &Proof) {
        assert!(env.crypto().bn254().pairing_check(proof.g1(env), proof.g2(env)));
    }
}
