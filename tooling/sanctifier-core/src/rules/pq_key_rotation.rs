//! PQ003 — ML-DSA public key stored or rotated without authorisation, or
//! rotated with immediate effect.
//!
//! The post-quantum key is the root of trust once a contract adopts ML-DSA.
//! Writing it without `require_auth` (or a signature from the current ML-DSA
//! key) lets anyone replace it. Replacing it with immediate effect removes the
//! window in which a compromised classical admin key could be noticed and the
//! rotation cancelled. Initialisers (`__constructor`, `init`, `initialize`)
//! are not checked; `auth_gap` covers unprotected initialisation.

use crate::rules::pq_common::{is_initializer, lower_tokens, peel, sizes_for, FileFacts};
use crate::rules::{Rule, RuleViolation, Severity};
use syn::visit::Visit;

/// Identifier fragments that name a post-quantum key (lower-cased tokens).
const PQ_KEY_MARKERS: [&str; 12] = [
    "ml_dsa",
    "mldsa",
    "dilithium",
    "pq_key",
    "pqkey",
    "pq_pub",
    "pqpub",
    "pq_pk",
    "pqpk",
    "pq_signer",
    "pqsigner",
    "quantum",
];

/// Text that shows a rotation is delayed or staged.
const DELAY_MARKERS: [&str; 8] = [
    "timestamp",
    "sequence",
    "delay",
    "timelock",
    "pending",
    "activat",
    "effective",
    "not_before",
];

pub struct PqKeyRotationRule;

impl PqKeyRotationRule {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PqKeyRotationRule {
    fn default() -> Self {
        Self::new()
    }
}

/// Finds `<..storage()..>.set(key, value)` calls whose key or value names a
/// post-quantum key or one of `pq_params` (parameters typed `BytesN<1312 |
/// 1952 | 2592>`).
struct PqStoreFinder<'p> {
    pq_params: &'p [String],
    hits: Vec<usize>,
}

impl<'a> Visit<'a> for PqStoreFinder<'_> {
    fn visit_expr_method_call(&mut self, m: &'a syn::ExprMethodCall) {
        if m.method == "set" && lower_tokens(&m.receiver).contains("storage") {
            let args = lower_tokens(&m.args);
            let named = PQ_KEY_MARKERS.iter().any(|k| args.contains(k));
            let param = m.args.iter().any(|a| {
                matches!(peel(a), syn::Expr::Path(p)
                    if p.path.get_ident().is_some_and(|i| self.pq_params.contains(&i.to_string())))
            });
            if named || param {
                self.hits.push(m.method.span().start().line);
            }
        }
        syn::visit::visit_expr_method_call(self, m);
    }
}

fn pq_key_params(sig: &syn::Signature) -> Vec<String> {
    let pk_sizes: Vec<String> = [44u16, 65, 87]
        .iter()
        .map(|l| sizes_for(*l).0.to_string())
        .collect();
    sig.inputs
        .iter()
        .filter_map(|a| match a {
            syn::FnArg::Typed(pt) => Some(pt),
            _ => None,
        })
        .filter(|pt| {
            let ty = lower_tokens(&pt.ty).replace(' ', "");
            pk_sizes
                .iter()
                .any(|n| ty.contains(&format!("bytesn<{n}>")))
        })
        .filter_map(|pt| match &*pt.pat {
            syn::Pat::Ident(i) => Some(i.ident.to_string()),
            _ => None,
        })
        .collect()
}

impl Rule for PqKeyRotationRule {
    fn name(&self) -> &str {
        "pq_key_rotation"
    }

    fn description(&self) -> &str {
        "PQ003: ML-DSA public key written to storage without authorisation, or rotated with no delay"
    }

    fn check(&self, source: &str) -> Vec<RuleViolation> {
        let Ok(file) = syn::parse_str::<syn::File>(source) else {
            return vec![];
        };
        let facts = FileFacts::new(&file);
        let mut out = Vec::new();
        for f in &facts.fns {
            if is_initializer(&f.name) {
                continue;
            }
            let params = pq_key_params(f.sig);
            let mut finder = PqStoreFinder {
                pq_params: &params,
                hits: vec![],
            };
            finder.visit_block(f.block);
            let Some(line) = finder.hits.first().copied() else {
                continue;
            };
            let r = facts.reach(&f.name);
            let location = format!("{}:{}", f.name, line);
            if !r.require_auth && !r.ml_dsa {
                out.push(
                    RuleViolation::new(
                        self.name(),
                        Severity::High,
                        format!(
                            "PQ003: '{}' writes a post-quantum (ML-DSA) public key to storage \
                            without require_auth or a signature from the current key. Anyone \
                            can replace the key.",
                            f.name
                        ),
                        location,
                    )
                    .with_suggestion(
                        "Require the admin's authorisation (admin.require_auth()) or a \
                        signature by the current ML-DSA key over the new key before storing it."
                            .to_string(),
                    ),
                );
                continue;
            }
            let body = lower_tokens(f.block);
            if !DELAY_MARKERS.iter().any(|m| body.contains(m)) {
                out.push(
                    RuleViolation::new(
                        self.name(),
                        Severity::Warning,
                        format!(
                            "PQ003: '{}' rotates the post-quantum (ML-DSA) key with immediate \
                            effect. A stolen admin key can swap it before anyone can react.",
                            f.name
                        ),
                        location,
                    )
                    .with_suggestion(
                        "Stage the new key as pending with an activation ledger or timestamp, \
                        and let the current key holder cancel it during the delay."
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
    fn flags_unauthorised_key_write() {
        let src = r#"
            impl Guard {
                pub fn set_pq_key(env: Env, key: BytesN<1952>) {
                    env.storage().instance().set(&DataKey::PqKey, &key);
                }
            }
        "#;
        let v = PqKeyRotationRule::new().check(src);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].severity, Severity::High);
    }

    #[test]
    fn flags_param_typed_as_ml_dsa_key() {
        let src = r#"
            impl Guard {
                pub fn update(env: Env, k: BytesN<2592>) {
                    env.storage().persistent().set(&KEY, &k);
                }
            }
        "#;
        assert_eq!(PqKeyRotationRule::new().check(src).len(), 1);
    }

    #[test]
    fn warns_on_immediate_rotation() {
        let src = r#"
            impl Guard {
                pub fn rotate_pq_key(env: Env, key: BytesN<1952>) {
                    admin(&env).require_auth();
                    env.storage().instance().set(&DataKey::PqKey, &key);
                }
            }
        "#;
        let v = PqKeyRotationRule::new().check(src);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].severity, Severity::Warning);
    }

    #[test]
    fn staged_rotation_is_clean() {
        let src = r#"
            impl Guard {
                pub fn propose_pq_key(env: Env, key: BytesN<1952>) {
                    admin(&env).require_auth();
                    let eta = env.ledger().sequence() + DELAY;
                    env.storage().instance().set(&DataKey::PendingPqKey, &(key, eta));
                }
            }
        "#;
        assert!(PqKeyRotationRule::new().check(src).is_empty());
    }

    #[test]
    fn constructor_is_skipped() {
        let src = r#"
            impl Guard {
                pub fn __constructor(env: Env, key: BytesN<1952>) {
                    env.storage().instance().set(&DataKey::PqKey, &key);
                }
            }
        "#;
        assert!(PqKeyRotationRule::new().check(src).is_empty());
    }
}
