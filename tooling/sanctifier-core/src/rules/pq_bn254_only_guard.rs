//! PQ005 — value-moving function guarded only by a BN254 (Groth16-style) proof.
//!
//! Pairing-based proofs over BN254 rest on discrete-log assumptions that a
//! large quantum computer breaks: proofs could then be forged. When a proof is
//! the *only* thing between a caller and a transfer, the contract has no
//! post-quantum fallback. Informational: BN254 is the right tool on Soroban
//! today; this prompts a recovery or rate-limit plan.

use crate::rules::pq_common::FileFacts;
use crate::rules::{Rule, RuleViolation, Severity};

pub struct PqBn254OnlyGuardRule;

impl PqBn254OnlyGuardRule {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PqBn254OnlyGuardRule {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PqBn254OnlyGuardRule {
    fn name(&self) -> &str {
        "pq_bn254_only_guard"
    }

    fn description(&self) -> &str {
        "PQ005: value transfer authorised only by a BN254 pairing proof, which is not post-quantum secure"
    }

    fn check(&self, source: &str) -> Vec<RuleViolation> {
        let Ok(file) = syn::parse_str::<syn::File>(source) else {
            return vec![];
        };
        let facts = FileFacts::new(&file);
        facts
            .fns
            .iter()
            .filter(|f| f.direct.value_move)
            .filter(|f| {
                let r = facts.reach(&f.name);
                r.bn254 && !r.ml_dsa && !r.classical && !r.require_auth
            })
            .map(|f| {
                RuleViolation::new(
                    self.name(),
                    Severity::Info,
                    format!(
                        "PQ005: '{}' moves value on the strength of a BN254 pairing proof \
                        alone. BN254 is not post-quantum secure; a future quantum adversary \
                        could forge proofs.",
                        f.name
                    ),
                    format!("{}:{}", f.name, f.line),
                )
                .with_suggestion(
                    "Document the assumption and add a fallback: withdrawal limits per \
                    ledger window, an ML-DSA-signed pause/recovery path, or a migration plan \
                    to a hash-based (post-quantum) proof system."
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
    fn flags_proof_only_withdrawal() {
        let src = r#"
            impl Pool {
                pub fn withdraw(env: Env, to: Address, amount: i128, proof: Proof) {
                    Self::verify(&env, &proof);
                    token(&env).transfer(&env.current_contract_address(), &to, &amount);
                }
                fn verify(env: &Env, p: &Proof) {
                    assert!(env.crypto().bn254().pairing_check(p.g1(), p.g2()));
                }
            }
        "#;
        let v = PqBn254OnlyGuardRule::new().check(src);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].severity, Severity::Info);
        assert!(v[0].location.starts_with("withdraw:"));
    }

    #[test]
    fn proof_plus_auth_is_clean() {
        let src = r#"
            impl Pool {
                pub fn withdraw(env: Env, to: Address, amount: i128, proof: Proof) {
                    to.require_auth();
                    assert!(env.crypto().bn254().pairing_check(proof.g1(), proof.g2()));
                    token(&env).transfer(&env.current_contract_address(), &to, &amount);
                }
            }
        "#;
        assert!(PqBn254OnlyGuardRule::new().check(src).is_empty());
    }

    #[test]
    fn no_transfer_is_clean() {
        let src = r#"
            impl Registry {
                pub fn attest(env: Env, proof: Proof) {
                    assert!(env.crypto().bn254().pairing_check(proof.g1(), proof.g2()));
                    env.storage().persistent().set(&proof.id(), &true);
                }
            }
        "#;
        assert!(PqBn254OnlyGuardRule::new().check(src).is_empty());
    }
}
