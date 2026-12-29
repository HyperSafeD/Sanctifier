# unchecked_external_call — Unchecked External Call Return Value

- **Category:** reliability / error-handling
- **Severity:** Warning
- **Rule name:** `unchecked_external_call`

## What it detects

`unchecked_external_call` flags any external cross-contract call whose `Result` return value is **discarded** — that is, the call result is never bound to a variable and never processed with `match`, `?`, `.unwrap()`, `.unwrap_or()`, or any other error-handling construct.

Specifically, the rule inspects every statement in `impl` function bodies and flags:

- Direct calls to `invoke_contract` or `try_invoke_contract` whose return value is dropped.
- Method calls on a receiver whose type name ends in `Client` or `_client` (Soroban cross-contract client pattern) where the return value is not stored or propagated, **unless** the method name is a recognized read-only accessor (`balance`, `paused`, `allowance`, `decimals`, `name`, `symbol`, or anything starting with `get_`, `is_`, or `has_`).

## Why it matters

Cross-contract calls in Soroban return a `Result<T, E>`. If the result is silently discarded, a **failed external call goes unnoticed** — the calling contract continues executing as if the call succeeded. This can lead to:

- **Funds lost** — a token transfer that failed is treated as successful; accounting diverges from reality.
- **Broken invariants** — a downstream contract update that never happened leaves your contract in a corrupt state.
- **Silent exploits** — an attacker can craft conditions where the external call deliberately fails, allowing them to bypass guard logic that depends on its side-effects.

## Vulnerable example

```rust
#![no_std]
use soroban_sdk::{contract, contractimpl, Address, Env};
use crate::token::TokenClient;

#[contract]
pub struct Vault;

#[contractimpl]
impl Vault {
    pub fn withdraw(env: Env, token: Address, to: Address, amount: i128) {
        // unchecked_external_call: the Result from transfer() is dropped.
        // If the transfer fails the vault still marks the withdrawal as done.
        TokenClient::new(&env, &token).transfer(&env.current_contract_address(), &to, &amount);
    }
}
```

## Safe example

```rust
#![no_std]
use soroban_sdk::{contract, contractimpl, Address, Env};
use crate::token::TokenClient;

#[contract]
pub struct Vault;

#[contractimpl]
impl Vault {
    pub fn withdraw(env: Env, token: Address, to: Address, amount: i128) {
        // Store and propagate the result — the transaction panics on failure,
        // rolling back all state changes atomically.
        TokenClient::new(&env, &token)
            .transfer(&env.current_contract_address(), &to, &amount);
        // Alternatively, use try_transfer and handle the Err branch explicitly:
        // TokenClient::new(&env, &token)
        //     .try_transfer(&env.current_contract_address(), &to, &amount)
        //     .unwrap_or_else(|_| panic!("transfer failed"));
    }
}
```

> **Note:** In standard Soroban generated clients, calling `transfer()` (non-`try_` variant) already panics on failure, which is the safest default. The rule flags cases where you use `try_invoke_contract` / `try_*` variants and then drop the `Result`, or where you use a custom client wrapper that returns a `Result` without panicking.

## CVSS-style risk rating

- **Vector:** `CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:H/A:H`
- **Base score:** 7.5 (High)
- **Rating:** High

A remote attacker who can cause the external call to fail gains the ability to corrupt the contract's state or drain assets, with no authentication required.

## How to fix

1. **Prefer panicking variants** (`transfer`, `invoke_contract`) over `try_` variants when you have no meaningful recovery path — a panic rolls back the entire transaction atomically.
2. **Handle the `Result` explicitly** when you need custom error propagation:
   - Use `match result { Ok(v) => …, Err(e) => panic!("…") }`, or
   - Propagate with `result?` if your function returns `Result`.
3. **Never use `.unwrap()` in production Soroban contracts** — prefer `.unwrap_or_else(|_| panic!("…"))` with a descriptive message.
4. Re-run `sanctifier` to confirm the finding clears.

## Related rules

- [S001](S001.md) — Missing Authorization Guard (also concerns external calls)
- [S003](S003.md) — Unchecked Arithmetic

## References

- [Soroban cross-contract calls](https://developers.stellar.org/docs/build/smart-contracts/example-contracts/cross-contract-call)
- [CWE-252: Unchecked Return Value](https://cwe.mitre.org/data/definitions/252.html)
- [CWE-391: Unchecked Error Condition](https://cwe.mitre.org/data/definitions/391.html)
