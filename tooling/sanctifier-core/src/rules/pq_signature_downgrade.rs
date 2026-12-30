//! PQ004 — signature downgrade: a branch accepts a classical signature where
//! another branch requires ML-DSA.
//!
//! A hybrid scheme is only as strong as its weakest accepted path. If an
//! `if`/`else` or `match` verifies ML-DSA on one side and only Ed25519/ECDSA on
//! the other, an attacker who can break the classical scheme picks that side.
//! Requiring both (verify one, then the other) is not flagged.

use crate::rules::pq_common::FileFacts;
use crate::rules::{Rule, RuleViolation, Severity};
use syn::spanned::Spanned;
use syn::visit::Visit;

pub struct PqSignatureDowngradeRule;

impl PqSignatureDowngradeRule {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PqSignatureDowngradeRule {
    fn default() -> Self {
        Self::new()
    }
}

struct BranchFinder<'f, 'a> {
    facts: &'f FileFacts<'a>,
    lines: Vec<usize>,
}

impl BranchFinder<'_, '_> {
    /// (ML-DSA only, classical only) for one branch.
    fn kind(&self, node: &impl crate::rules::pq_common::ToTokensVisit) -> (bool, bool) {
        let r = self.facts.expr_reach(node);
        (r.ml_dsa && !r.classical, r.classical && !r.ml_dsa)
    }
}

impl<'a> Visit<'a> for BranchFinder<'_, '_> {
    fn visit_expr_if(&mut self, e: &'a syn::ExprIf) {
        if let Some((_, else_branch)) = &e.else_branch {
            let (then_pq, then_classic) = self.kind(&e.then_branch);
            let (else_pq, else_classic) = self.kind(&**else_branch);
            if (then_pq && else_classic) || (then_classic && else_pq) {
                self.lines.push(e.if_token.span().start().line);
            }
        }
        syn::visit::visit_expr_if(self, e);
    }

    fn visit_expr_match(&mut self, e: &'a syn::ExprMatch) {
        let kinds: Vec<(bool, bool)> = e.arms.iter().map(|a| self.kind(&*a.body)).collect();
        if kinds.iter().any(|k| k.0) && kinds.iter().any(|k| k.1) {
            self.lines.push(e.match_token.span().start().line);
        }
        syn::visit::visit_expr_match(self, e);
    }
}

impl Rule for PqSignatureDowngradeRule {
    fn name(&self) -> &str {
        "pq_signature_downgrade"
    }

    fn description(&self) -> &str {
        "PQ004: a branch accepts a classical (Ed25519/ECDSA) signature as an alternative to a required ML-DSA signature"
    }

    fn check(&self, source: &str) -> Vec<RuleViolation> {
        let Ok(file) = syn::parse_str::<syn::File>(source) else {
            return vec![];
        };
        let facts = FileFacts::new(&file);
        let mut out = Vec::new();
        for f in &facts.fns {
            let mut finder = BranchFinder {
                facts: &facts,
                lines: vec![],
            };
            finder.visit_block(f.block);
            // Nested branches report the outermost one only.
            if let Some(line) = finder.lines.first() {
                out.push(
                    RuleViolation::new(
                        self.name(),
                        Severity::High,
                        format!(
                            "PQ004: '{}' accepts either an ML-DSA signature or a classical \
                            (Ed25519/ECDSA) one for the same action. An attacker who can \
                            break the classical scheme takes the classical branch, so the \
                            post-quantum check adds no protection.",
                            f.name
                        ),
                        format!("{}:{}", f.name, line),
                    )
                    .with_suggestion(
                        "Require the ML-DSA signature on every path (hybrid: verify both), or \
                        gate the classical-only path behind a separate, time-limited \
                        migration flag that the admin can switch off."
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
    fn flags_if_else_downgrade() {
        let src = r#"
            impl Wallet {
                pub fn execute(env: Env, msg: Bytes, pq: Option<BytesN<3309>>, ed: BytesN<64>) {
                    if let Some(sig) = pq {
                        env.crypto().ml_dsa_65_verify(&pqk(&env), &msg, &sig, &ctx(&env));
                    } else {
                        env.crypto().ed25519_verify(&edk(&env), &msg, &ed);
                    }
                }
            }
        "#;
        let v = PqSignatureDowngradeRule::new().check(src);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].severity, Severity::High);
    }

    #[test]
    fn flags_match_downgrade_through_helpers() {
        let src = r#"
            impl Wallet {
                pub fn execute(env: Env, s: Sig) {
                    match s {
                        Sig::Pq(sig) => Self::check_pq(&env, &sig),
                        Sig::Ed(sig) => Self::check_ed(&env, &sig),
                    }
                }
                fn check_pq(env: &Env, s: &BytesN<2420>) {
                    env.crypto().ml_dsa_44_verify(&k(env), &m(env), s, &c(env));
                }
                fn check_ed(env: &Env, s: &BytesN<64>) {
                    env.crypto().ed25519_verify(&e(env), &m(env), s);
                }
            }
        "#;
        assert_eq!(PqSignatureDowngradeRule::new().check(src).len(), 1);
    }

    #[test]
    fn hybrid_both_required_is_clean() {
        let src = r#"
            impl Wallet {
                pub fn execute(env: Env, msg: Bytes, pq: BytesN<3309>, ed: BytesN<64>) {
                    env.crypto().ed25519_verify(&edk(&env), &msg, &ed);
                    env.crypto().ml_dsa_65_verify(&pqk(&env), &msg, &pq, &ctx(&env));
                }
            }
        "#;
        assert!(PqSignatureDowngradeRule::new().check(src).is_empty());
    }

    #[test]
    fn pq_only_branches_are_clean() {
        let src = r#"
            impl Wallet {
                pub fn execute(env: Env, level: u32, msg: Bytes, s: Bytes) {
                    if level == 44 {
                        env.crypto().ml_dsa_44_verify(&a(&env), &msg, &s.try_into().unwrap(), &c(&env));
                    } else {
                        env.crypto().ml_dsa_87_verify(&b(&env), &msg, &s.try_into().unwrap(), &c(&env));
                    }
                }
            }
        "#;
        assert!(PqSignatureDowngradeRule::new().check(src).is_empty());
    }
}
