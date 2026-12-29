//! PQ002 — ML-DSA signature with no domain separation (replayable).
//!
//! `ml_dsa_*_verify(public_key, message, signature, context)` proves only that
//! the key holder signed `message` under `context`. When the context is empty
//! and the message carries no contract address, network id, nonce or expiry,
//! the same signature is valid on every contract and every network that trusts
//! that key, and can be submitted again later.
//!
//! `__check_auth` is skipped: its `signature_payload` is the Soroban
//! authorisation hash, which already binds the network, contract and nonce.

use crate::rules::pq_common::{lower_tokens, peel, FileFacts};
use crate::rules::{Rule, RuleViolation, Severity};
use std::collections::HashMap;
use syn::visit::Visit;

/// Text that shows the message (or the function building it) is bound to a
/// contract, a network, or a one-time value.
const BINDING_MARKERS: [&str; 9] = [
    "current_contract_address",
    "network_id",
    "nonce",
    "expir",
    "deadline",
    "valid_until",
    "sequence",
    "signature_payload",
    "replay",
];

pub struct PqMlDsaReplayRule;

impl PqMlDsaReplayRule {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PqMlDsaReplayRule {
    fn default() -> Self {
        Self::new()
    }
}

/// `let name = <expr>;` bindings in a body, last one wins.
#[derive(Default)]
struct Lets {
    map: HashMap<String, syn::Expr>,
}

impl<'a> Visit<'a> for Lets {
    fn visit_local(&mut self, l: &'a syn::Local) {
        let ident = match &l.pat {
            syn::Pat::Ident(p) => Some(p.ident.to_string()),
            syn::Pat::Type(t) => match &*t.pat {
                syn::Pat::Ident(p) => Some(p.ident.to_string()),
                _ => None,
            },
            _ => None,
        };
        if let (Some(name), Some(init)) = (ident, &l.init) {
            self.map.insert(name, (*init.expr).clone());
        }
        syn::visit::visit_local(self, l);
    }
}

/// `Bytes::new(&env)`, `bytes!(&env)`, `Bytes::from_slice(&env, b"")`,
/// `Bytes::from_array(&env, &[])`, or a local bound to one of them.
fn is_empty_context(expr: &syn::Expr, lets: &Lets, depth: u8) -> bool {
    match peel(expr) {
        syn::Expr::Call(c) => {
            let syn::Expr::Path(p) = &*c.func else {
                return false;
            };
            let segs: Vec<String> = p
                .path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect();
            let tail: Vec<&str> = segs.iter().rev().take(2).map(String::as_str).collect();
            match tail.as_slice() {
                ["new", "Bytes"] => true,
                ["from_slice", "Bytes"] | ["from_array", "Bytes"] => {
                    c.args.iter().nth(1).is_some_and(is_empty_literal)
                }
                _ => false,
            }
        }
        syn::Expr::Macro(m) => {
            m.mac.path.is_ident("bytes") && !m.mac.tokens.to_string().contains(',')
        }
        syn::Expr::Path(p) if depth < 4 => p
            .path
            .get_ident()
            .and_then(|i| lets.map.get(&i.to_string()))
            .is_some_and(|e| is_empty_context(e, lets, depth + 1)),
        _ => false,
    }
}

fn is_empty_literal(expr: &syn::Expr) -> bool {
    match peel(expr) {
        syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::ByteStr(b),
            ..
        }) => b.value().is_empty(),
        syn::Expr::Array(a) => a.elems.is_empty(),
        _ => false,
    }
}

impl Rule for PqMlDsaReplayRule {
    fn name(&self) -> &str {
        "pq_ml_dsa_replay"
    }

    fn description(&self) -> &str {
        "PQ002: ML-DSA verification with an empty context and a message bound to no contract, network, nonce or expiry, so signatures replay across contracts and networks"
    }

    fn check(&self, source: &str) -> Vec<RuleViolation> {
        let Ok(file) = syn::parse_str::<syn::File>(source) else {
            return vec![];
        };
        let facts = FileFacts::new(&file);
        let mut out = Vec::new();
        for f in &facts.fns {
            if f.name == "__check_auth" || f.direct.ml_dsa_calls.is_empty() {
                continue;
            }
            let block = f.block;
            let body = lower_tokens(block);
            if BINDING_MARKERS.iter().any(|m| body.contains(m)) {
                continue;
            }
            let mut lets = Lets::default();
            lets.visit_block(block);
            for call in &f.direct.ml_dsa_calls {
                let Some(ctx) = call.args.get(3) else {
                    continue;
                };
                if !is_empty_context(ctx, &lets, 0) {
                    continue;
                }
                out.push(
                    RuleViolation::new(
                        self.name(),
                        Severity::High,
                        format!(
                            "PQ002: '{}' verifies an ML-DSA-{} signature with an empty context \
                            over a message that includes no contract address, network id, \
                            nonce or expiry. The signature can be replayed on other contracts, \
                            other networks, or again on this one.",
                            f.name, call.level
                        ),
                        format!("{}:{}", f.name, call.line),
                    )
                    .with_suggestion(
                        "Pass a non-empty, contract-specific context (≤255 bytes, e.g. \
                        \"<protocol>:<action>:v1\"), and include \
                        env.current_contract_address(), the network id and a stored nonce or \
                        expiry ledger in the signed message."
                            .to_string(),
                    ),
                );
            }
        }
        out
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_empty_context_unbound_message() {
        let src = r#"
            impl Vault {
                pub fn withdraw(env: Env, to: Address, amount: i128, sig: BytesN<3309>) {
                    let pk: BytesN<1952> = env.storage().instance().get(&PK).unwrap();
                    let msg = (to.clone(), amount).to_xdr(&env);
                    env.crypto().ml_dsa_65_verify(&pk, &msg, &sig, &Bytes::new(&env));
                    token(&env).transfer(&vault(&env), &to, &amount);
                }
            }
        "#;
        let v = PqMlDsaReplayRule::new().check(src);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].severity, Severity::High);
        assert!(v[0].message.contains("ML-DSA-65"));
    }

    #[test]
    fn flags_empty_context_through_let() {
        let src = r#"
            impl Vault {
                pub fn act(env: Env, msg: Bytes, sig: BytesN<2420>) {
                    let ctx = bytes!(&env);
                    env.crypto().ml_dsa_44_verify(&pk(&env), &msg, &sig, &ctx);
                }
            }
        "#;
        assert_eq!(PqMlDsaReplayRule::new().check(src).len(), 1);
    }

    #[test]
    fn non_empty_context_is_clean() {
        let src = r#"
            impl Vault {
                pub fn act(env: Env, msg: Bytes, sig: BytesN<2420>) {
                    let ctx = Bytes::from_slice(&env, b"vault:act:v1");
                    env.crypto().ml_dsa_44_verify(&pk(&env), &msg, &sig, &ctx);
                }
            }
        "#;
        assert!(PqMlDsaReplayRule::new().check(src).is_empty());
    }

    #[test]
    fn bound_message_is_clean() {
        let src = r#"
            impl Vault {
                pub fn act(env: Env, sig: BytesN<2420>) {
                    let nonce: u64 = env.storage().instance().get(&NONCE).unwrap_or(0);
                    let msg = (env.current_contract_address(), nonce).to_xdr(&env);
                    env.crypto().ml_dsa_44_verify(&pk(&env), &msg, &sig, &Bytes::new(&env));
                }
            }
        "#;
        assert!(PqMlDsaReplayRule::new().check(src).is_empty());
    }

    #[test]
    fn check_auth_is_skipped() {
        let src = r#"
            impl Account {
                pub fn __check_auth(env: Env, payload: Hash<32>, sig: BytesN<3309>, _c: Vec<Context>) {
                    env.crypto().ml_dsa_65_verify(&pk(&env), &payload.into(), &sig, &Bytes::new(&env));
                }
            }
        "#;
        assert!(PqMlDsaReplayRule::new().check(src).is_empty());
    }
}
