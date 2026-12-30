//! PQ006 — ML-DSA key or signature size from a different parameter set.
//!
//! ML-DSA-44/65/87 keys are 1312/1952/2592 bytes and signatures 2420/3309/4627
//! bytes (FIPS 204). soroban-sdk 30 types the verify arguments as `BytesN<..>`,
//! so a direct mismatch fails to compile, but contracts that store keys as
//! `Bytes`, check lengths at runtime, or declare size constants can still pair
//! a key or signature length with the wrong level. Such a contract rejects
//! every valid signature (a lock-out) or registers keys nobody can use.

use crate::rules::pq_common::{is_ml_dsa_size, sizes_for, FileFacts};
use crate::rules::{Rule, RuleViolation, Severity};
use std::collections::BTreeSet;
use syn::visit::Visit;

pub struct PqMlDsaSizeMismatchRule;

impl PqMlDsaSizeMismatchRule {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PqMlDsaSizeMismatchRule {
    fn default() -> Self {
        Self::new()
    }
}

/// File-wide `BytesN<N>` lengths with their lines.
#[derive(Default)]
struct BytesNSizes {
    found: Vec<(u64, usize)>,
}

impl<'a> Visit<'a> for BytesNSizes {
    fn visit_path_segment(&mut self, s: &'a syn::PathSegment) {
        if s.ident == "BytesN" {
            if let syn::PathArguments::AngleBracketed(a) = &s.arguments {
                for arg in &a.args {
                    if let syn::GenericArgument::Const(syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Int(i),
                        ..
                    })) = arg
                    {
                        if let Ok(n) = i.base10_parse() {
                            self.found.push((n, i.span().start().line));
                        }
                    }
                }
            }
        }
        syn::visit::visit_path_segment(self, s);
    }
}

fn describe(levels: &BTreeSet<u16>) -> String {
    levels
        .iter()
        .map(|l| {
            let (pk, sig) = sizes_for(*l);
            format!("ML-DSA-{l} (key {pk}, signature {sig})")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn level_of_size(n: u64) -> Option<u16> {
    [44u16, 65, 87].into_iter().find(|l| {
        let (pk, sig) = sizes_for(*l);
        pk == n || sig == n
    })
}

impl Rule for PqMlDsaSizeMismatchRule {
    fn name(&self) -> &str {
        "pq_ml_dsa_size_mismatch"
    }

    fn description(&self) -> &str {
        "PQ006: an ML-DSA key or signature length that belongs to a different parameter set than the one verified"
    }

    fn check(&self, source: &str) -> Vec<RuleViolation> {
        let Ok(file) = syn::parse_str::<syn::File>(source) else {
            return vec![];
        };
        let facts = FileFacts::new(&file);
        let levels: BTreeSet<u16> = facts
            .fns
            .iter()
            .flat_map(|f| f.direct.ml_dsa_calls.iter().map(|c| c.level))
            .collect();
        if levels.is_empty() {
            return vec![];
        }
        let expected: BTreeSet<u64> = levels
            .iter()
            .flat_map(|l| {
                let (pk, sig) = sizes_for(*l);
                [pk, sig]
            })
            .collect();
        let wrong = |n: u64| is_ml_dsa_size(n) && !expected.contains(&n);

        // (where, size, line), deduplicated by (size, line).
        let mut hits: Vec<(String, u64, usize)> = Vec::new();
        let mut push = |who: String, n: u64, line: usize| {
            if !hits.iter().any(|(_, m, l)| *m == n && *l == line) {
                hits.push((who, n, line));
            }
        };

        // 1. Integer literals and size constants used inside functions that
        //    verify ML-DSA directly.
        for f in facts
            .fns
            .iter()
            .filter(|f| !f.direct.ml_dsa_calls.is_empty())
        {
            for (n, line) in &f.direct.int_literals {
                if wrong(*n) {
                    push(f.name.clone(), *n, *line);
                }
            }
            for ident in &f.direct.idents {
                if let Some(n) = facts.consts.get(ident).copied().filter(|n| wrong(*n)) {
                    push(f.name.clone(), n, f.line);
                }
            }
        }
        // 2. `BytesN<N>` anywhere in the file (params, fields, storage reads).
        let mut sizes = BytesNSizes::default();
        sizes.visit_file(&file);
        for (n, line) in sizes.found {
            if wrong(n) {
                push("file".to_string(), n, line);
            }
        }

        hits.into_iter()
            .map(|(who, n, line)| {
                let other = level_of_size(n).unwrap_or(0);
                RuleViolation::new(
                    self.name(),
                    Severity::Warning,
                    format!(
                        "PQ006: length {n} is an ML-DSA-{other} size, but this contract verifies \
                        {}. Keys or signatures of this length will never verify.",
                        describe(&levels)
                    ),
                    format!("{who}:{line}"),
                )
                .with_suggestion(
                    "Use one parameter set throughout: the same level in the verify call, the \
                    stored key type (BytesN<key size>) and every length check or constant."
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
    fn flags_runtime_length_check_for_other_level() {
        let src = r#"
            impl Guard {
                pub fn verify(env: Env, pk: Bytes, msg: Bytes, sig: BytesN<2420>) {
                    assert!(pk.len() == 1952, "bad key");
                    let pk: BytesN<1312> = pk.try_into().unwrap();
                    env.crypto().ml_dsa_44_verify(&pk, &msg, &sig, &ctx(&env));
                }
            }
        "#;
        let v = PqMlDsaSizeMismatchRule::new().check(src);
        assert_eq!(v.len(), 1, "{v:#?}");
        assert!(v[0].message.contains("1952"));
        assert_eq!(v[0].severity, Severity::Warning);
    }

    #[test]
    fn flags_size_constant() {
        let src = r#"
            const PQ_SIG_LEN: u32 = 4627;
            impl Guard {
                pub fn verify(env: Env, pk: BytesN<1952>, msg: Bytes, sig: Bytes) {
                    assert_eq!(sig.len(), PQ_SIG_LEN);
                    env.crypto().ml_dsa_65_verify(&pk, &msg, &sig.try_into().unwrap(), &ctx(&env));
                }
            }
        "#;
        assert_eq!(PqMlDsaSizeMismatchRule::new().check(src).len(), 1);
    }

    #[test]
    fn flags_stored_key_type_of_other_level() {
        let src = r#"
            impl Guard {
                pub fn register(env: Env, pk: BytesN<2592>) {
                    env.storage().instance().set(&KEY, &pk);
                }
                pub fn verify(env: Env, msg: Bytes, sig: BytesN<3309>) {
                    let pk: BytesN<1952> = env.storage().instance().get(&KEY).unwrap();
                    env.crypto().ml_dsa_65_verify(&pk, &msg, &sig, &ctx(&env));
                }
            }
        "#;
        let v = PqMlDsaSizeMismatchRule::new().check(src);
        assert_eq!(v.len(), 1);
        assert!(v[0].message.contains("2592"));
    }

    #[test]
    fn consistent_sizes_are_clean() {
        let src = r#"
            const PK_LEN: u32 = 1952;
            impl Guard {
                pub fn verify(env: Env, pk: Bytes, msg: Bytes, sig: BytesN<3309>) {
                    assert!(pk.len() == PK_LEN);
                    env.crypto().ml_dsa_65_verify(&pk.try_into().unwrap(), &msg, &sig, &ctx(&env));
                }
            }
        "#;
        assert!(PqMlDsaSizeMismatchRule::new().check(src).is_empty());
    }

    #[test]
    fn no_ml_dsa_means_no_findings() {
        let src = r#"
            impl Other {
                pub fn f(env: Env) -> u32 { 1952 }
            }
        "#;
        assert!(PqMlDsaSizeMismatchRule::new().check(src).is_empty());
    }
}
