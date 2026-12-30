// A correct ML-DSA-65 guardian: hybrid admin, bound messages, a non-empty
// context, staged key rotation and consistent sizes. Every PQ rule must stay
// silent on it. Used by tests/pq_rules_fixture_test.rs. Not compiled.
#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, xdr::ToXdr, Address, Bytes, BytesN, Env};

#[contracttype]
pub enum DataKey {
    Admin,
    PqKey,
    PendingPqKey,
    Nonce,
}

const PK_LEN: u32 = 1952;
const ROTATION_DELAY_LEDGERS: u32 = 17_280;

#[contract]
pub struct PqGuardian;

#[contractimpl]
impl PqGuardian {
    pub fn __constructor(env: Env, admin: Address, pq_key: BytesN<1952>) {
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::PqKey, &pq_key);
    }

    /// Hybrid: the admin address and the ML-DSA key must both sign.
    pub fn upgrade(env: Env, wasm: BytesN<32>, sig: BytesN<3309>) {
        let admin: Address = env.storage().instance().get(&DataKey::Admin).unwrap();
        admin.require_auth();
        Self::verify_pq(&env, wasm.clone().into(), &sig);
        env.deployer().update_current_contract_wasm(wasm);
    }

    pub fn withdraw(env: Env, to: Address, amount: i128, sig: BytesN<3309>) {
        let msg = (to.clone(), amount).to_xdr(&env);
        Self::verify_pq(&env, msg, &sig);
        token(&env).transfer(&env.current_contract_address(), &to, &amount);
    }

    /// Stage a new key; it takes effect after a delay.
    pub fn propose_pq_key(env: Env, key: Bytes) {
        let admin: Address = env.storage().instance().get(&DataKey::Admin).unwrap();
        admin.require_auth();
        assert!(key.len() == PK_LEN, "ML-DSA-65 key is 1952 bytes");
        let key: BytesN<1952> = key.try_into().unwrap();
        let activate_at = env.ledger().sequence() + ROTATION_DELAY_LEDGERS;
        env.storage()
            .instance()
            .set(&DataKey::PendingPqKey, &(key, activate_at));
    }

    /// Message = contract address ‖ nonce ‖ payload; context is domain-specific.
    fn verify_pq(env: &Env, payload: Bytes, sig: &BytesN<3309>) {
        let nonce: u64 = env.storage().instance().get(&DataKey::Nonce).unwrap_or(0);
        env.storage().instance().set(&DataKey::Nonce, &(nonce + 1));
        let mut msg = env.current_contract_address().to_xdr(env);
        msg.append(&Bytes::from_array(env, &nonce.to_be_bytes()));
        msg.append(&payload);
        let pk: BytesN<1952> = env.storage().instance().get(&DataKey::PqKey).unwrap();
        let ctx = Bytes::from_slice(env, b"pqguardian:v1");
        env.crypto().ml_dsa_65_verify(&pk, &msg, sig, &ctx);
    }
}
