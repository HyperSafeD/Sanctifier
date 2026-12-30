//! Shared analysis for the post-quantum rules (PQ001–PQ006).
//!
//! Protocol 30 added ML-DSA (NIST FIPS 204) signature verification to Soroban:
//! `env.crypto().ml_dsa_{44,65,87}_verify(public_key, message, signature, context)`.
//! Each verify call panics on failure (soroban-sdk 30, `src/crypto.rs`), so the
//! PQ rules care about *what* is verified and *which* paths skip it, not about
//! ignored return values.
//!
//! [`FileFacts`] records, for every function in a file, which signature and
//! proof primitives it reaches. Facts propagate through calls to other
//! functions defined in the same file (`helper(..)`, `Self::helper(..)`), so a
//! contract that wraps `ml_dsa_65_verify` in a private helper is still seen as
//! using ML-DSA.

use std::collections::{HashMap, HashSet};
use syn::visit::Visit;

/// (level, public-key bytes, signature bytes), from FIPS 204 and the
/// `BytesN<..>` types in soroban-sdk 30.
pub(crate) const ML_DSA_PARAMS: [(u16, u64, u64); 3] =
    [(44, 1312, 2420), (65, 1952, 3309), (87, 2592, 4627)];

/// Classical (quantum-vulnerable) signature primitives on `env.crypto()`.
pub(crate) const CLASSICAL_VERIFIERS: [&str; 3] =
    ["ed25519_verify", "secp256k1_recover", "secp256r1_verify"];

/// `ml_dsa_65_verify` → `Some(65)`.
pub(crate) fn ml_dsa_level(method: &str) -> Option<u16> {
    let rest = method.strip_prefix("ml_dsa_")?.strip_suffix("_verify")?;
    let level: u16 = rest.parse().ok()?;
    ML_DSA_PARAMS
        .iter()
        .any(|(l, _, _)| *l == level)
        .then_some(level)
}

pub(crate) fn is_classical_verifier(method: &str) -> bool {
    CLASSICAL_VERIFIERS.contains(&method)
}

/// Every ML-DSA key or signature size, for any level.
pub(crate) fn is_ml_dsa_size(n: u64) -> bool {
    ML_DSA_PARAMS
        .iter()
        .any(|(_, pk, sig)| *pk == n || *sig == n)
}

pub(crate) fn sizes_for(level: u16) -> (u64, u64) {
    ML_DSA_PARAMS
        .iter()
        .find(|(l, _, _)| *l == level)
        .map(|(_, pk, sig)| (*pk, *sig))
        .unwrap_or((0, 0))
}

/// One `ml_dsa_*_verify` call site.
#[derive(Clone)]
pub(crate) struct MlDsaCall {
    pub level: u16,
    pub line: usize,
    /// Arguments in order: public_key, message, signature, context.
    pub args: Vec<syn::Expr>,
}

/// What a single function does directly, before following calls.
#[derive(Default, Clone)]
pub(crate) struct DirectFacts {
    pub ml_dsa_calls: Vec<MlDsaCall>,
    pub classical: bool,
    pub bn254: bool,
    pub require_auth: bool,
    pub value_move: bool,
    pub upgrade: bool,
    /// Integer literals, including `BytesN<N>` lengths, with their lines.
    pub int_literals: Vec<(u64, usize)>,
    /// Bare identifiers used as values (for resolving `const` sizes).
    pub idents: HashSet<String>,
}

pub(crate) struct FnFacts<'a> {
    pub name: String,
    pub line: usize,
    pub block: &'a syn::Block,
    pub sig: &'a syn::Signature,
    pub direct: DirectFacts,
    pub callees: HashSet<String>,
}

/// Facts after following intra-file calls.
#[derive(Default, Clone, Copy)]
pub(crate) struct Reach {
    pub ml_dsa: bool,
    pub classical: bool,
    pub bn254: bool,
    pub require_auth: bool,
}

pub(crate) struct FileFacts<'a> {
    pub fns: Vec<FnFacts<'a>>,
    /// `const NAME: _ = <integer>;` items anywhere in the file.
    pub consts: HashMap<String, u64>,
    reach: HashMap<String, Reach>,
}

impl<'a> FileFacts<'a> {
    pub fn new(file: &'a syn::File) -> Self {
        let mut collector = FnCollector::default();
        collector.visit_file(file);
        let mut facts = FileFacts {
            fns: collector.fns,
            consts: collector.consts,
            reach: HashMap::new(),
        };
        facts.compute_reach();
        facts
    }

    fn compute_reach(&mut self) {
        // Names can repeat across impl blocks; merge them conservatively.
        let mut reach: HashMap<String, Reach> = HashMap::new();
        for f in &self.fns {
            let r = reach.entry(f.name.clone()).or_default();
            r.ml_dsa |= !f.direct.ml_dsa_calls.is_empty();
            r.classical |= f.direct.classical;
            r.bn254 |= f.direct.bn254;
            r.require_auth |= f.direct.require_auth;
        }
        // Fixed point over the intra-file call graph.
        loop {
            let mut changed = false;
            for f in &self.fns {
                let mut acc = reach.get(&f.name).copied().unwrap_or_default();
                for callee in &f.callees {
                    if let Some(c) = reach.get(callee).copied() {
                        let before = (acc.ml_dsa, acc.classical, acc.bn254, acc.require_auth);
                        acc.ml_dsa |= c.ml_dsa;
                        acc.classical |= c.classical;
                        acc.bn254 |= c.bn254;
                        acc.require_auth |= c.require_auth;
                        if before != (acc.ml_dsa, acc.classical, acc.bn254, acc.require_auth) {
                            changed = true;
                        }
                    }
                }
                reach.insert(f.name.clone(), acc);
            }
            if !changed {
                break;
            }
        }
        self.reach = reach;
    }

    pub fn reach(&self, name: &str) -> Reach {
        self.reach.get(name).copied().unwrap_or_default()
    }

    /// Does any part of `expr` (or a function it calls) reach ML-DSA /
    /// classical verification?
    pub fn expr_reach(&self, node: &impl ToTokensVisit) -> Reach {
        let mut d = BodyScan::default();
        node.visit_with(&mut d);
        let mut r = Reach {
            ml_dsa: !d.facts.ml_dsa_calls.is_empty(),
            classical: d.facts.classical,
            bn254: d.facts.bn254,
            require_auth: d.facts.require_auth,
        };
        for callee in &d.callees {
            let c = self.reach(callee);
            r.ml_dsa |= c.ml_dsa;
            r.classical |= c.classical;
            r.bn254 |= c.bn254;
            r.require_auth |= c.require_auth;
        }
        r
    }
}

/// Lets [`FileFacts::expr_reach`] accept blocks, expressions and match arms.
pub(crate) trait ToTokensVisit {
    fn visit_with(&self, v: &mut BodyScan);
}
impl ToTokensVisit for syn::Expr {
    fn visit_with(&self, v: &mut BodyScan) {
        v.visit_expr(self);
    }
}
impl ToTokensVisit for syn::Block {
    fn visit_with(&self, v: &mut BodyScan) {
        v.visit_block(self);
    }
}

#[derive(Default)]
struct FnCollector<'a> {
    fns: Vec<FnFacts<'a>>,
    consts: HashMap<String, u64>,
}

impl<'a> FnCollector<'a> {
    fn push(&mut self, name: String, sig: &'a syn::Signature, block: &'a syn::Block) {
        let mut scan = BodyScan::default();
        scan.visit_block(block);
        // `BytesN<N>` in parameter types counts as a size the function uses.
        for input in &sig.inputs {
            if let syn::FnArg::Typed(pt) = input {
                scan.visit_type(&pt.ty);
            }
        }
        self.fns.push(FnFacts {
            name,
            line: sig.ident.span().start().line,
            block,
            sig,
            direct: scan.facts,
            callees: scan.callees,
        });
    }
}

impl<'a> Visit<'a> for FnCollector<'a> {
    fn visit_item_fn(&mut self, f: &'a syn::ItemFn) {
        self.push(f.sig.ident.to_string(), &f.sig, &f.block);
        syn::visit::visit_item_fn(self, f);
    }

    fn visit_impl_item_fn(&mut self, f: &'a syn::ImplItemFn) {
        self.push(f.sig.ident.to_string(), &f.sig, &f.block);
        syn::visit::visit_impl_item_fn(self, f);
    }

    fn visit_item_const(&mut self, c: &'a syn::ItemConst) {
        if let Some(n) = int_value(&c.expr) {
            self.consts.insert(c.ident.to_string(), n);
        }
        syn::visit::visit_item_const(self, c);
    }

    fn visit_impl_item_const(&mut self, c: &'a syn::ImplItemConst) {
        if let Some(n) = int_value(&c.expr) {
            self.consts.insert(c.ident.to_string(), n);
        }
        syn::visit::visit_impl_item_const(self, c);
    }
}

fn int_value(expr: &syn::Expr) -> Option<u64> {
    match expr {
        syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Int(i),
            ..
        }) => i.base10_parse().ok(),
        _ => None,
    }
}

/// Scans one function body.
#[derive(Default)]
pub(crate) struct BodyScan {
    pub facts: DirectFacts,
    pub callees: HashSet<String>,
}

const VALUE_MOVE_METHODS: [&str; 5] = ["transfer", "transfer_from", "mint", "burn", "withdraw"];

impl<'a> Visit<'a> for BodyScan {
    fn visit_expr_method_call(&mut self, m: &'a syn::ExprMethodCall) {
        let name = m.method.to_string();
        if let Some(level) = ml_dsa_level(&name) {
            self.facts.ml_dsa_calls.push(MlDsaCall {
                level,
                line: m.method.span().start().line,
                args: m.args.iter().cloned().collect(),
            });
        } else if is_classical_verifier(&name) {
            self.facts.classical = true;
        } else if name == "bn254" || name == "pairing_check" {
            self.facts.bn254 = true;
        } else if name == "require_auth" || name == "require_auth_for_args" {
            self.facts.require_auth = true;
        } else if name == "update_current_contract_wasm" {
            self.facts.upgrade = true;
        } else if VALUE_MOVE_METHODS.contains(&name.as_str()) {
            self.facts.value_move = true;
        }
        syn::visit::visit_expr_method_call(self, m);
    }

    fn visit_expr_call(&mut self, c: &'a syn::ExprCall) {
        if let syn::Expr::Path(p) = &*c.func {
            if let Some(last) = p.path.segments.last() {
                let name = last.ident.to_string();
                // Free-function spellings of the same primitives (wrappers in
                // tests and SDK-less fixtures).
                if let Some(level) = ml_dsa_level(&name) {
                    self.facts.ml_dsa_calls.push(MlDsaCall {
                        level,
                        line: last.ident.span().start().line,
                        args: c.args.iter().cloned().collect(),
                    });
                } else if is_classical_verifier(&name) {
                    self.facts.classical = true;
                }
                // `helper(..)` or `Self::helper(..)`: an intra-file callee.
                let n = p.path.segments.len();
                let is_self_path = n == 2 && p.path.segments[0].ident == "Self";
                if n == 1 || is_self_path {
                    self.callees.insert(name);
                }
            }
        }
        syn::visit::visit_expr_call(self, c);
    }

    fn visit_lit_int(&mut self, i: &'a syn::LitInt) {
        if let Ok(n) = i.base10_parse::<u64>() {
            self.facts.int_literals.push((n, i.span().start().line));
        }
    }

    fn visit_expr_path(&mut self, p: &'a syn::ExprPath) {
        if let Some(last) = p.path.segments.last() {
            self.facts.idents.insert(last.ident.to_string());
        }
        syn::visit::visit_expr_path(self, p);
    }

    // `assert!(cond, ..)`, `require!(..)`, `panic!(..)` and friends: syn keeps
    // macro bodies as raw tokens, so parse comma-separated expressions out of
    // them and scan those. Bodies that are not expression lists are skipped.
    fn visit_macro(&mut self, m: &'a syn::Macro) {
        use syn::punctuated::Punctuated;
        if let Ok(exprs) =
            m.parse_body_with(Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated)
        {
            for e in &exprs {
                self.visit_expr(e);
            }
        }
    }

    // Nested fns and closures are separate units; closures are kept because
    // Soroban code often verifies inside iterator closures.
    fn visit_item_fn(&mut self, _f: &'a syn::ItemFn) {}
}

/// Strip `&`, parentheses and `.clone()` wrappers from an argument.
pub(crate) fn peel(expr: &syn::Expr) -> &syn::Expr {
    match expr {
        syn::Expr::Reference(r) => peel(&r.expr),
        syn::Expr::Paren(p) => peel(&p.expr),
        syn::Expr::MethodCall(m) if m.method == "clone" && m.args.is_empty() => peel(&m.receiver),
        _ => expr,
    }
}

/// Lower-cased token text of a node, for name-based heuristics.
pub(crate) fn lower_tokens<T: quote::ToTokens>(node: &T) -> String {
    node.to_token_stream().to_string().to_lowercase()
}

/// Soroban entrypoints and initialisers that legitimately run without a
/// caller's authorisation or a rotation delay.
pub(crate) fn is_initializer(name: &str) -> bool {
    matches!(
        name,
        "__constructor" | "init" | "initialize" | "initialise" | "setup"
    )
}

/// Function names that hold long-lived authority over a contract.
pub(crate) fn is_authority_fn(name: &str) -> bool {
    let n = name.to_lowercase();
    n == "__check_auth"
        || [
            "admin",
            "owner",
            "upgrade",
            "recover",
            "guardian",
            "rotate",
            "set_signer",
            "set_key",
            "migrate",
        ]
        .iter()
        .any(|k| n.contains(k))
}
