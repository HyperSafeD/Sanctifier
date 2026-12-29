//! PQ001 — long-lived authority checked only with a classical signature.
//!
//! Ed25519 and ECDSA (secp256k1 / secp256r1) fall to a large enough quantum
//! computer. A contract whose admin, upgrade, recovery or `__check_auth` path
//! is gated only by one of those primitives has no post-quantum fallback.
//! Since Protocol 30 a contract can verify ML-DSA (FIPS 204) signatures with
//! `env.crypto().ml_dsa_{44,65,87}_verify`. Informational: this is a migration
//! prompt, not a bug today.

use crate::rules::pq_common::{is_authority_fn, FileFacts};
use crate::rules::{Rule, RuleViolation, Severity};

pub struct PqClassicalOnlyAuthorityRule;

impl PqClassicalOnlyAuthorityRule {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PqClassicalOnlyAuthorityRule {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PqClassicalOnlyAuthorityRule {
    fn name(&self) -> &str {
        "pq_classical_only_authority"
    }

    fn description(&self) -> &str {
        "PQ001: admin, upgrade, recovery or __check_auth paths authorised only by Ed25519/ECDSA signatures, with no ML-DSA (post-quantum) option"
    }

    fn check(&self, source: &str) -> Vec<RuleViolation> {
        let Ok(file) = syn::parse_str::<syn::File>(source) else {
            return vec![];
        };
        let facts = FileFacts::new(&file);
        facts
            .fns
            .iter()
            .filter(|f| is_authority_fn(&f.name) || f.direct.upgrade)
            .filter(|f| {
                let r = facts.reach(&f.name);
                r.classical && !r.ml_dsa
            })
            .map(|f| {
                RuleViolation::new(
                    self.name(),
                    Severity::Info,
                    format!(
                        "PQ001: '{}' guards long-lived authority with a classical signature \
                        (Ed25519/ECDSA) only. These schemes are not post-quantum secure.",
                        f.name
                    ),
                    format!("{}:{}", f.name, f.line),
                )
                .with_suggestion(
                    "Plan a post-quantum path: add an ML-DSA key and verify it with \
                    env.crypto().ml_dsa_65_verify (soroban-sdk 30, Protocol 30), either \
                    alongside the classical check (hybrid) or as the recovery authority."
                        .to_string(),
                )
            })
            .collect()
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_ed25519_only_admin() {
        let src = r#"
            impl Vault {
                pub fn set_admin(env: Env, new_admin: BytesN<32>, sig: BytesN<64>) {
                    let pk: BytesN<32> = env.storage().instance().get(&KEY).unwrap();
                    env.crypto().ed25519_verify(&pk, &new_admin.into(), &sig);
                    env.storage().instance().set(&KEY, &new_admin);
                }
            }
        "#;
        let v = PqClassicalOnlyAuthorityRule::new().check(src);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].severity, Severity::Info);
        assert!(v[0].location.starts_with("set_admin:"));
    }

    #[test]
    fn flags_classical_check_auth_through_helper() {
        let src = r#"
            impl Account {
                pub fn __check_auth(env: Env, payload: Hash<32>, sig: BytesN<64>, _c: Vec<Context>) {
                    Self::verify(&env, &payload, &sig);
                }
                fn verify(env: &Env, payload: &Hash<32>, sig: &BytesN<64>) {
                    env.crypto().secp256r1_verify(&key(env), payload, sig);
                }
            }
        "#;
        let v = PqClassicalOnlyAuthorityRule::new().check(src);
        assert_eq!(v.len(), 1);
        assert!(v[0].location.starts_with("__check_auth:"));
    }

    #[test]
    fn hybrid_admin_is_clean() {
        let src = r#"
            impl Vault {
                pub fn set_admin(env: Env, m: Bytes, sig: BytesN<64>, pq_sig: BytesN<3309>) {
                    env.crypto().ed25519_verify(&ed(&env), &m, &sig);
                    env.crypto().ml_dsa_65_verify(&pq(&env), &m, &pq_sig, &ctx(&env));
                }
            }
        "#;
        assert!(PqClassicalOnlyAuthorityRule::new().check(src).is_empty());
    }

    #[test]
    fn non_authority_fn_is_ignored() {
        let src = r#"
            impl Board {
                pub fn post(env: Env, m: Bytes, pk: BytesN<32>, sig: BytesN<64>) {
                    env.crypto().ed25519_verify(&pk, &m, &sig);
                }
            }
        "#;
        assert!(PqClassicalOnlyAuthorityRule::new().check(src).is_empty());
    }
}
