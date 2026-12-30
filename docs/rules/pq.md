# PQ001–PQ006: post-quantum rules

- **Category:** cryptography / post-quantum readiness
- **Introduced in:** #2258
- **Needs:** contracts built against soroban-sdk 30 or later (Protocol 30) for the ML-DSA host functions. PQ001 and PQ005 apply to any SDK version.

## Background

Soroban transactions are signed with Ed25519, and contracts commonly verify Ed25519 or ECDSA (secp256k1, secp256r1) signatures and BN254 pairing proofs. A large enough quantum computer breaks all of these.

Protocol 30 added ML-DSA, the NIST post-quantum signature standard (FIPS 204), to the contract environment:

```rust
env.crypto().ml_dsa_65_verify(&public_key, &message, &signature, &context);
```

| Parameter set | Public key | Signature | NIST category |
|---|---|---|---|
| ML-DSA-44 | 1312 bytes | 2420 bytes | 2 |
| ML-DSA-65 | 1952 bytes | 3309 bytes | 3 |
| ML-DSA-87 | 2592 bytes | 4627 bytes | 5 |

Each verify call **panics** when verification fails, so a discarded result is not a risk. The `context` argument is a domain-separation string of at most 255 bytes, chosen by the signer. Source: soroban-sdk 30.1.0, `src/crypto.rs`.

The transaction envelope is still Ed25519. Contracts are the place where post-quantum protection can be added today, and they are what these rules check.

All six rules follow calls into other functions in the same file, so a verify call inside a private helper is found. They do not follow calls into other contracts.

| Code | Rule name | Severity | Detects |
|---|---|---|---|
| PQ001 | `pq_classical_only_authority` | Info | An admin, upgrade, recovery or `__check_auth` path that is authorised only by Ed25519/ECDSA |
| PQ002 | `pq_ml_dsa_replay` | High | ML-DSA verification with an empty context, over a message that is bound to no contract, network, nonce or expiry |
| PQ003 | `pq_key_rotation` | High / Warning | An ML-DSA key stored without authorisation (High), or rotated with immediate effect (Warning) |
| PQ004 | `pq_signature_downgrade` | High | One branch requires ML-DSA while another branch accepts a classical signature for the same action |
| PQ005 | `pq_bn254_only_guard` | Info | A value transfer whose only guard is a BN254 pairing proof |
| PQ006 | `pq_ml_dsa_size_mismatch` | Warning | A key or signature length that belongs to a different ML-DSA parameter set than the one being verified |

---

## PQ001: classical-only authority

**Fires when** a function named like an authority path (`__check_auth`, or a name containing `admin`, `owner`, `upgrade`, `recover`, `guardian`, `rotate`, `set_signer`, `set_key` or `migrate`), or any function that calls `update_current_contract_wasm`, reaches `ed25519_verify`, `secp256k1_recover` or `secp256r1_verify` but never reaches an ML-DSA verify.

It does not fire on plain `require_auth()`, because the account behind the address may already be a post-quantum custom account.

```rust
// Flagged
pub fn upgrade(env: Env, wasm: BytesN<32>, sig: BytesN<64>) {
    env.crypto().ed25519_verify(&ed_key(&env), &wasm.clone().into(), &sig);
    env.deployer().update_current_contract_wasm(wasm);
}

// Fix: hybrid, both signatures required
pub fn upgrade(env: Env, wasm: BytesN<32>, sig: BytesN<64>, pq_sig: BytesN<3309>) {
    let msg: Bytes = wasm.clone().into();
    env.crypto().ed25519_verify(&ed_key(&env), &msg, &sig);
    env.crypto().ml_dsa_65_verify(&pq_key(&env), &bound(&env, &msg), &pq_sig, &ctx(&env));
    env.deployer().update_current_contract_wasm(wasm);
}
```

## PQ002: replayable ML-DSA signature

**Fires when** an `ml_dsa_*_verify` call passes an empty context, and the function mentions none of `current_contract_address`, `network_id`, `nonce`, `expir…`, `deadline`, `valid_until`, `sequence` or `signature_payload`. An empty context is `Bytes::new(..)`, `bytes!(env)`, `Bytes::from_slice(env, b"")` or `Bytes::from_array(env, &[])`, written directly or through a `let`.

`__check_auth` is skipped. Its `signature_payload` is the Soroban authorisation hash, which already binds the network, the contract and a nonce.

Such a signature verifies on every contract and every network that trusts the key, and it verifies again after it has been used.

```rust
// Flagged
let msg = (to.clone(), amount).to_xdr(&env);
env.crypto().ml_dsa_65_verify(&pk, &msg, &sig, &Bytes::new(&env));

// Fix
let nonce = next_nonce(&env);
let msg = (env.current_contract_address(), nonce, to.clone(), amount).to_xdr(&env);
let ctx = Bytes::from_slice(&env, b"myvault:withdraw:v1");
env.crypto().ml_dsa_65_verify(&pk, &msg, &sig, &ctx);
```

## PQ003: unprotected or immediate key rotation

**Fires when** a function writes to `storage().….set(..)` a value or key that names a post-quantum key. That means an identifier containing `ml_dsa`, `dilithium`, `pq_key`, `pq_pub`, `pq_pk`, `pq_signer` or `quantum`, or a parameter typed `BytesN<1312|1952|2592>`.

- **High:** the function reaches neither `require_auth` nor an ML-DSA verify (a signature from the current key counts as authorisation).
- **Warning:** the function is authorised but shows no delay. A delay is recognised by `timestamp`, `sequence`, `delay`, `timelock`, `pending`, `activat…`, `effective` or `not_before`.

Initialisers (`__constructor`, `init`, `initialize`, `initialise`, `setup`) are skipped. Unprotected initialisation is reported by `auth_gap`.

```rust
// Fix: stage the key and activate it later
pub fn propose_pq_key(env: Env, key: BytesN<1952>) {
    admin(&env).require_auth();
    let activate_at = env.ledger().sequence() + ROTATION_DELAY_LEDGERS;
    env.storage().instance().set(&DataKey::PendingPqKey, &(key, activate_at));
}
```

## PQ004: signature downgrade

**Fires when** an `if`/`else` has an ML-DSA verify (and no classical verify) on one side and a classical verify (and no ML-DSA verify) on the other. It also fires when a `match` has one arm of each kind. An attacker who can break the classical scheme takes the classical branch.

Verifying both signatures one after the other (hybrid) is not flagged. Branches that choose between ML-DSA levels are not flagged either.

```rust
// Flagged
if let Some(sig) = pq_sig {
    env.crypto().ml_dsa_65_verify(&pq, &msg, &sig, &ctx);
} else {
    env.crypto().ed25519_verify(&ed, &msg, &ed_sig);
}
```

If a classical fallback is needed during migration, gate it behind an admin-controlled flag that expires, and switch it off once ML-DSA keys are registered.

## PQ005: BN254-only guard

**Fires when** a function calls `transfer`, `transfer_from`, `mint`, `burn` or `withdraw` and reaches a BN254 pairing check (`bn254()` / `pairing_check`), but reaches no `require_auth`, no classical verify and no ML-DSA verify.

This is informational. BN254 is the practical proof system on Soroban today, but its soundness rests on discrete-log hardness. Write down the assumption, and add withdrawal limits, an ML-DSA-signed pause or recovery path, or a migration plan to a hash-based proof system.

## PQ006: parameter-set size mismatch

soroban-sdk 30 types the verify arguments as `BytesN<..>`, so passing a `BytesN<1952>` key to `ml_dsa_44_verify` does not compile. Contracts that keep keys as `Bytes`, check lengths at runtime or declare size constants can still mix up levels.

**Fires when** the file verifies ML-DSA at some set of levels, and one of these is an ML-DSA size that belongs to none of those levels:

- a literal or a `const` used inside a function that verifies ML-DSA;
- a `BytesN<N>` anywhere in the file.

```rust
// Flagged: ML-DSA-87 signature length in an ML-DSA-65 contract
const PQ_SIG_LEN: u32 = 4627;
assert_eq!(sig.len(), PQ_SIG_LEN);
env.crypto().ml_dsa_65_verify(&pk, &msg, &sig.try_into().unwrap(), &ctx);
```

With the wrong length, every valid signature is rejected (a lock-out), or the contract registers keys that can never verify.

---

## Limits

- The rules match names and call shapes. A verifier that lives in another contract (`VerifierClient::new(..).verify(..)`) is not followed.
- PQ004 compares branches inside one function. Two separate entry points that do the same thing, one with ML-DSA and one with Ed25519, are not linked.
- PQ003 recognises a post-quantum key by its name or its `BytesN` length. A key stored under a generic name, such as `DataKey::Key`, as plain `Bytes` is not seen.

## Tests

- Unit tests: `tooling/sanctifier-core/src/rules/pq_*.rs`.
- Fixtures: `tooling/sanctifier-core/tests/fixtures/pq/pq_vault_vulnerable.rs` (each rule fires once, on its own function) and `pq_guardian_safe.rs` (a correct ML-DSA-65 contract on which no PQ rule fires), run by `tests/pq_rules_fixture_test.rs` through the default registry.

## References

- NIST FIPS 204, *Module-Lattice-Based Digital Signature Standard*: https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.204.pdf
- soroban-sdk 30, `Crypto::ml_dsa_44_verify` / `ml_dsa_65_verify` / `ml_dsa_87_verify`: https://docs.rs/soroban-sdk/latest/soroban_sdk/crypto/struct.Crypto.html
