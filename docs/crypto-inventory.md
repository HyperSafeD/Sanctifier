# `sanctifier crypto-inventory`

Lists the cryptography a Soroban contract relies on: which signature schemes, hashes and proof-system curves it calls, where, and whether a quantum computer breaks them. This is the first step of a post-quantum migration. To find weaknesses in how the cryptography is used, see the [post-quantum rules](rules/pq.md).

```bash
sanctifier crypto-inventory contracts/vault                       # table
sanctifier crypto-inventory contracts/vault --format json         # JSON
sanctifier crypto-inventory contracts/vault --format cyclonedx    # CycloneDX 1.6 CBOM
```

The path can be a contract directory, a workspace, a `Cargo.toml` or a single `.rs` file. `ignore_paths` from `.sanctify.toml` applies.

## What is detected

| Algorithm | Host function | Purpose | Quantum status | NIST category |
|---|---|---|---|---|
| SHA-256 | `sha256` | hashing | safe | 2 |
| Keccak-256 | `keccak256` | hashing | safe | 2 |
| Ed25519 | `ed25519_verify` | auth | vulnerable | 0 |
| ECDSA-secp256k1 | `secp256k1_recover` | auth | vulnerable | 0 |
| ECDSA-secp256r1 | `secp256r1_verify` | auth | vulnerable | 0 |
| ML-DSA-44 / 65 / 87 | `ml_dsa_{44,65,87}_verify` | auth | safe | 2 / 3 / 5 |
| BN254 | any operation on `bn254()` | proof | vulnerable | 0 |
| BLS12-381 | any operation on `bls12_381()` | proof | vulnerable | 0 |
| Poseidon, Poseidon2 | `poseidon_permutation`, `poseidon2_permutation` | hashing | n/a | not rated |

- **Purpose** is a guess. Curve operations count as `auth` instead of `proof` inside `__check_auth`, and in a function that calls `hash_to_g1` or `hash_to_g2`, which is how BLS signatures start.
- **Poseidon** is `n/a` because the caller chooses its field, width, rounds and constants, so its strength cannot be judged from the call.
- **Classical strength** in the CBOM is approximate: about 100 bits for BN254 and 120 for BLS12-381.

Runtime dependencies on known cryptography crates (`k256`, `ark-groth16`, `soroban-poseidon`, `ml-dsa` and others) are listed from each `Cargo.toml`. The full list is in [`crypto_inventory.rs`](../tooling/sanctifier-core/src/crypto_inventory.rs).

## CBOM format

Output follows the [CycloneDX 1.6 JSON schema](https://cyclonedx.org/docs/1.6/json/). See [`examples/cbom.json`](examples/cbom.json).

- Each algorithm is one `cryptographic-asset` component. `evidence.occurrences` lists every call site.
- Each crate is one `library` component. It has no version, because a manifest states a requirement and not the resolved version; the requirement is in the occurrence.
- CycloneDX has no field for purpose or quantum status, so these are component properties: `sanctifier:crypto:purpose` and `sanctifier:crypto:quantumStatus`.
- Output is deterministic. There is no timestamp or serial number, so you can commit the file and review changes to it.

If a file cannot be parsed, the command still prints the rest, marks the CBOM `incomplete` under `compositions`, and exits with an error.

## GitHub Action

```yaml
- uses: HyperSafeD/Sanctifier@main
  with:
    path: contracts/vault
    crypto-inventory: "true"
```

This uploads the CBOM as the `sanctifier-cbom` artifact, even when the scan reports findings. Set `cbom-artifact-name` if the action runs more than once in a workflow. With `use-docker: "true"`, the image must be a version that includes this command.

## Limits

- Transaction signatures are not listed. An address that passes `require_auth()` is normally backed by Ed25519, but that is a property of the account, not of the contract.
- Calls into other contracts are not followed.
- Curve arithmetic written with operators (`point * scalar`) is not listed as a call. The `bn254()` or `bls12_381()` call that normally accompanies it is.
- Test code is skipped: `#[cfg(test)]`, `#[test]`, `test/`, `tests/`, `benches/`, `test.rs` and `tests.rs`.
