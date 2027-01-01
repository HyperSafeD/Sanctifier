//! Cryptographic inventory: which primitives a contract calls, where, and for
//! what.
//!
//! [`scan_source`] finds every call on the Soroban crypto host interface
//! (`env.crypto()`, `env.crypto_hazmat()`, and the `bn254()` / `bls12_381()`
//! objects they return) and classifies it against a fixed catalogue of
//! [`Algorithm`]s. [`known_crate`] does the same for Cargo dependencies that
//! implement cryptography in contract code.
//!
//! This is an inventory, not a rule: it reports facts and raises no findings.
//! The `sanctifier crypto-inventory` command renders it as a CycloneDX CBOM.
//!
//! # How calls are resolved
//!
//! Names that only exist on the crypto interface (`ed25519_verify`,
//! `ml_dsa_65_verify`, `poseidon_permutation`, ..) count on any receiver.
//! Ambiguous names need a receiver that is known to be a crypto object:
//! `sha256` and `keccak256` need `Crypto`, and the curve operations
//! (`pairing_check`, `g1_mul`, ..) need `Bn254` or `Bls12_381`, because that is
//! the only thing that tells the two curves apart. Receivers are followed
//! through `let` bindings and typed parameters within a function.
//!
//! Code under `#[cfg(test)]` and `#[test]` is skipped: it is never deployed.

use crate::contract_discovery::type_to_name;
use crate::parser::{self, ParseError};
use serde::Serialize;
use std::collections::HashMap;
use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{Expr, Token};

// ── Classification ────────────────────────────────────────────────────────────

/// Best guess at why a primitive is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    /// Signature verification: proves who authorised something.
    Auth,
    /// Pairing and curve arithmetic: normally a ZK proof verifier.
    Proof,
    /// Digests, commitments, identifiers.
    Hashing,
}

impl Purpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Purpose::Auth => "auth",
            Purpose::Proof => "proof",
            Purpose::Hashing => "hashing",
        }
    }
}

/// What a large quantum computer does to the primitive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum QuantumStatus {
    /// Broken by Shor's algorithm (discrete logarithm or pairing based).
    #[serde(rename = "vulnerable")]
    Vulnerable,
    /// Meets a NIST post-quantum security category.
    #[serde(rename = "safe")]
    Safe,
    /// Cannot be rated from the call alone, e.g. a permutation whose
    /// parameters are chosen by the caller.
    #[serde(rename = "n/a")]
    NotApplicable,
}

impl QuantumStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            QuantumStatus::Vulnerable => "vulnerable",
            QuantumStatus::Safe => "safe",
            QuantumStatus::NotApplicable => "n/a",
        }
    }
}

/// A catalogue entry. Field values follow the CycloneDX 1.6
/// `algorithmProperties` vocabulary so they can be emitted unchanged.
#[derive(Debug, PartialEq, Eq)]
pub struct Algorithm {
    /// Stable identifier, e.g. `ml-dsa-65`.
    pub id: &'static str,
    /// Display name, e.g. `ML-DSA-65`.
    pub name: &'static str,
    /// CycloneDX primitive: `signature`, `hash` or `other`.
    pub primitive: &'static str,
    /// CycloneDX crypto function: `verify`, `digest` or `other`.
    pub function: &'static str,
    pub parameter_set: Option<&'static str>,
    /// Curve name from <https://neuromancer.sk/std/>.
    pub curve: Option<&'static str>,
    /// Approximate classical strength in bits.
    pub classical_bits: Option<u32>,
    /// NIST post-quantum category; 0 means none is met, `None` means unrated.
    pub nist_level: Option<u8>,
    pub purpose: Purpose,
    pub quantum: QuantumStatus,
}

macro_rules! algorithm {
    ($ident:ident, $id:literal, $name:literal, $primitive:literal, $function:literal,
     $param:expr, $curve:expr, $bits:expr, $nist:expr, $purpose:ident, $quantum:ident) => {
        static $ident: Algorithm = Algorithm {
            id: $id,
            name: $name,
            primitive: $primitive,
            function: $function,
            parameter_set: $param,
            curve: $curve,
            classical_bits: $bits,
            nist_level: $nist,
            purpose: Purpose::$purpose,
            quantum: QuantumStatus::$quantum,
        };
    };
}

algorithm!(
    SHA256,
    "sha-256",
    "SHA-256",
    "hash",
    "digest",
    Some("256"),
    None,
    Some(128),
    Some(2),
    Hashing,
    Safe
);
algorithm!(
    KECCAK256,
    "keccak-256",
    "Keccak-256",
    "hash",
    "digest",
    Some("256"),
    None,
    Some(128),
    Some(2),
    Hashing,
    Safe
);
algorithm!(
    ED25519,
    "ed25519",
    "Ed25519",
    "signature",
    "verify",
    None,
    Some("other/Ed25519"),
    Some(128),
    Some(0),
    Auth,
    Vulnerable
);
algorithm!(
    SECP256K1,
    "ecdsa-secp256k1",
    "ECDSA-secp256k1",
    "signature",
    "verify",
    None,
    Some("secg/secp256k1"),
    Some(128),
    Some(0),
    Auth,
    Vulnerable
);
algorithm!(
    SECP256R1,
    "ecdsa-secp256r1",
    "ECDSA-secp256r1",
    "signature",
    "verify",
    None,
    Some("secg/secp256r1"),
    Some(128),
    Some(0),
    Auth,
    Vulnerable
);
// FIPS 204 assigns the three parameter sets to categories 2, 3 and 5.
algorithm!(
    ML_DSA_44,
    "ml-dsa-44",
    "ML-DSA-44",
    "signature",
    "verify",
    Some("44"),
    None,
    None,
    Some(2),
    Auth,
    Safe
);
algorithm!(
    ML_DSA_65,
    "ml-dsa-65",
    "ML-DSA-65",
    "signature",
    "verify",
    Some("65"),
    None,
    None,
    Some(3),
    Auth,
    Safe
);
algorithm!(
    ML_DSA_87,
    "ml-dsa-87",
    "ML-DSA-87",
    "signature",
    "verify",
    Some("87"),
    None,
    None,
    Some(5),
    Auth,
    Safe
);
// Pairing curves: about 100 bits for BN254 and 120 for BLS12-381 after the
// tower number field sieve improvements.
algorithm!(
    BN254,
    "bn254",
    "BN254",
    "other",
    "other",
    None,
    Some("bn/bn254"),
    Some(100),
    Some(0),
    Proof,
    Vulnerable
);
algorithm!(
    BLS12_381,
    "bls12-381",
    "BLS12-381",
    "other",
    "other",
    None,
    Some("bls/BLS12-381"),
    Some(120),
    Some(0),
    Proof,
    Vulnerable
);
// The caller supplies field, width, rounds and constants, so strength cannot
// be rated from the call.
algorithm!(
    POSEIDON,
    "poseidon",
    "Poseidon",
    "hash",
    "digest",
    None,
    None,
    None,
    None,
    Hashing,
    NotApplicable
);
algorithm!(
    POSEIDON2,
    "poseidon2",
    "Poseidon2",
    "hash",
    "digest",
    None,
    None,
    None,
    None,
    Hashing,
    NotApplicable
);

/// Methods that only exist on the crypto interface.
fn distinctive_method(method: &str) -> Option<&'static Algorithm> {
    Some(match method {
        "ed25519_verify" => &ED25519,
        "secp256k1_recover" => &SECP256K1,
        "secp256r1_verify" => &SECP256R1,
        "ml_dsa_44_verify" => &ML_DSA_44,
        "ml_dsa_65_verify" => &ML_DSA_65,
        "ml_dsa_87_verify" => &ML_DSA_87,
        "poseidon_permutation" => &POSEIDON,
        "poseidon2_permutation" => &POSEIDON2,
        _ => return None,
    })
}

// ── Dependencies ──────────────────────────────────────────────────────────────

/// A crate that implements cryptography in contract code.
#[derive(Debug, PartialEq, Eq)]
pub struct KnownCrate {
    pub name: &'static str,
    pub description: &'static str,
    pub purpose: Purpose,
    pub quantum: QuantumStatus,
}

macro_rules! known_crates {
    ($($name:literal, $desc:literal, $purpose:ident, $quantum:ident;)*) => {
        &[$(KnownCrate {
            name: $name,
            description: $desc,
            purpose: Purpose::$purpose,
            quantum: QuantumStatus::$quantum,
        }),*]
    };
}

const KNOWN_CRATES: &[KnownCrate] = known_crates![
    "ark-bls12-381", "BLS12-381 curve (arkworks)", Proof, Vulnerable;
    "ark-bn254", "BN254 curve (arkworks)", Proof, Vulnerable;
    "ark-groth16", "Groth16 proof system (arkworks)", Proof, Vulnerable;
    "bls12_381", "BLS12-381 curve and pairing", Proof, Vulnerable;
    "ed25519-dalek", "Ed25519 signatures", Auth, Vulnerable;
    "fips204", "ML-DSA signatures (FIPS 204)", Auth, Safe;
    "fips205", "SLH-DSA signatures (FIPS 205)", Auth, Safe;
    "k256", "secp256k1 ECDSA and Schnorr signatures", Auth, Vulnerable;
    "ml-dsa", "ML-DSA signatures (FIPS 204)", Auth, Safe;
    "p256", "secp256r1 ECDSA signatures", Auth, Vulnerable;
    "sha2", "SHA-2 hashes", Hashing, Safe;
    "sha3", "SHA-3 and Keccak hashes", Hashing, Safe;
    "slh-dsa", "SLH-DSA signatures (FIPS 205)", Auth, Safe;
    "soroban-poseidon", "Poseidon and Poseidon2 hashes for Soroban", Hashing, NotApplicable;
    "substrate-bn", "BN254 curve and pairing", Proof, Vulnerable;
];

/// Look up a Cargo package name. `_` and `-` are equivalent, as in Cargo.
pub fn known_crate(package: &str) -> Option<&'static KnownCrate> {
    let wanted = package.replace('_', "-");
    KNOWN_CRATES
        .iter()
        .find(|c| c.name.replace('_', "-") == wanted)
}

// ── Source scan ───────────────────────────────────────────────────────────────

/// One call site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CryptoUse {
    pub algorithm: &'static Algorithm,
    /// Host function as written, e.g. `sha256` or `bn254().pairing_check`.
    pub call: String,
    /// Enclosing function, as `Type::name` inside an impl block.
    pub function: String,
    /// 1-based line of the method name.
    pub line: usize,
    /// Usually [`Algorithm::purpose`], refined by context.
    pub purpose: Purpose,
}

/// List every crypto host call in `source`, in source order.
///
/// Returns an error when the source does not parse, so that callers can tell
/// "no cryptography" from "could not look".
pub fn scan_source(source: &str) -> Result<Vec<CryptoUse>, ParseError> {
    // The parser rejects empty input, but an empty file is a valid module.
    if source.trim().is_empty() {
        return Ok(Vec::new());
    }
    let parsed = parser::parse_source(source)?;
    let mut scanner = Scanner::default();
    scanner.visit_file(&parsed.file);
    Ok(scanner.uses)
}

/// Crypto object an expression evaluates to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Object {
    /// `Crypto` or `CryptoHazmat`.
    Crypto,
    Bn254,
    Bls12381,
}

impl Object {
    fn from_type(ty: &syn::Type) -> Option<Self> {
        if let syn::Type::Reference(r) = ty {
            return Self::from_type(&r.elem);
        }
        match type_to_name(ty)?.as_str() {
            "Crypto" | "CryptoHazmat" => Some(Object::Crypto),
            "Bn254" => Some(Object::Bn254),
            "Bls12_381" => Some(Object::Bls12381),
            _ => None,
        }
    }

    /// Algorithm and accessor name, for the curve objects.
    fn curve(self) -> Option<(&'static Algorithm, &'static str)> {
        match self {
            Object::Crypto => None,
            Object::Bn254 => Some((&BN254, "bn254()")),
            Object::Bls12381 => Some((&BLS12_381, "bls12_381()")),
        }
    }
}

#[derive(Default)]
struct Scanner {
    uses: Vec<CryptoUse>,
    self_type: Option<String>,
    function: String,
    /// Local variables that hold (`Some`) or shadow (`None`) a crypto object.
    vars: HashMap<String, Option<Object>>,
}

impl Scanner {
    fn object(&self, expr: &Expr) -> Option<Object> {
        match expr {
            Expr::Reference(r) => self.object(&r.expr),
            Expr::Paren(p) => self.object(&p.expr),
            Expr::Group(g) => self.object(&g.expr),
            Expr::Path(p) => {
                let name = p.path.get_ident()?.to_string();
                self.vars.get(&name).copied().flatten()
            }
            // A struct field that keeps the object, e.g. `self.crypto`.
            Expr::Field(f) => match &f.member {
                syn::Member::Named(n) if n == "crypto" => Some(Object::Crypto),
                _ => None,
            },
            Expr::MethodCall(m) if m.args.is_empty() => match m.method.to_string().as_str() {
                "crypto" | "crypto_hazmat" => Some(Object::Crypto),
                "bn254" => Some(Object::Bn254),
                "bls12_381" => Some(Object::Bls12381),
                "clone" => self.object(&m.receiver),
                _ => None,
            },
            _ => None,
        }
    }

    fn record(&mut self, algorithm: &'static Algorithm, call: String, method: &syn::Ident) {
        self.uses.push(CryptoUse {
            algorithm,
            call,
            function: self.function.clone(),
            line: method.span().start().line,
            purpose: algorithm.purpose,
        });
    }

    fn enter_fn(&mut self, sig: &syn::Signature, block: &syn::Block) {
        let name = match &self.self_type {
            Some(ty) => format!("{ty}::{}", sig.ident),
            None => sig.ident.to_string(),
        };
        let outer_fn = std::mem::replace(&mut self.function, name);
        let outer_vars = std::mem::take(&mut self.vars);
        for input in &sig.inputs {
            if let syn::FnArg::Typed(arg) = input {
                if let syn::Pat::Ident(p) = &*arg.pat {
                    self.vars
                        .insert(p.ident.to_string(), Object::from_type(&arg.ty));
                }
            }
        }

        let first = self.uses.len();
        self.visit_block(block);
        self.refine_purpose(first, sig.ident == "__check_auth");

        self.vars = outer_vars;
        self.function = outer_fn;
    }

    /// Curve arithmetic is a proof verifier unless the function hashes to the
    /// curve (the first step of a BLS signature) or is the account's own
    /// `__check_auth`.
    fn refine_purpose(&mut self, first: usize, is_check_auth: bool) {
        let uses = &mut self.uses[first..];
        let bls_signature = uses
            .iter()
            .any(|u| u.call.ends_with(".hash_to_g1") || u.call.ends_with(".hash_to_g2"));
        if is_check_auth || bls_signature {
            for u in uses.iter_mut().filter(|u| u.purpose == Purpose::Proof) {
                u.purpose = Purpose::Auth;
            }
        }
    }
}

/// `#[test]`, `#[cfg(test)]`, `#[cfg(all(test, ..))]`. `not(test)` and
/// `any(test, ..)` code can be deployed, so both are kept.
fn is_test_only(attrs: &[syn::Attribute]) -> bool {
    fn requires_test(meta: &syn::Meta) -> bool {
        match meta {
            syn::Meta::Path(p) => p.is_ident("test"),
            syn::Meta::List(l) if l.path.is_ident("all") => l
                .parse_args_with(Punctuated::<syn::Meta, Token![,]>::parse_terminated)
                .is_ok_and(|inner| inner.iter().any(requires_test)),
            _ => false,
        }
    }
    attrs.iter().any(|a| {
        a.path().is_ident("test")
            || (a.path().is_ident("cfg")
                && a.parse_args::<syn::Meta>().is_ok_and(|m| requires_test(&m)))
    })
}

impl<'ast> Visit<'ast> for Scanner {
    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        if !is_test_only(&m.attrs) {
            visit::visit_item_mod(self, m);
        }
    }

    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        if is_test_only(&i.attrs) {
            return;
        }
        let outer = std::mem::replace(&mut self.self_type, type_to_name(&i.self_ty));
        visit::visit_item_impl(self, i);
        self.self_type = outer;
    }

    fn visit_item_trait(&mut self, t: &'ast syn::ItemTrait) {
        if is_test_only(&t.attrs) {
            return;
        }
        let outer = self.self_type.replace(t.ident.to_string());
        visit::visit_item_trait(self, t);
        self.self_type = outer;
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        if !is_test_only(&f.attrs) {
            let outer = self.self_type.take();
            self.enter_fn(&f.sig, &f.block);
            self.self_type = outer;
        }
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        if !is_test_only(&f.attrs) {
            self.enter_fn(&f.sig, &f.block);
        }
    }

    fn visit_trait_item_fn(&mut self, f: &'ast syn::TraitItemFn) {
        if let (Some(body), false) = (&f.default, is_test_only(&f.attrs)) {
            self.enter_fn(&f.sig, body);
        }
    }

    fn visit_block(&mut self, b: &'ast syn::Block) {
        let outer = self.vars.clone();
        visit::visit_block(self, b);
        self.vars = outer;
    }

    fn visit_local(&mut self, l: &'ast syn::Local) {
        // The initialiser is evaluated before the new name is in scope.
        visit::visit_local(self, l);
        let (pat, ty) = match &l.pat {
            syn::Pat::Type(t) => (&*t.pat, Object::from_type(&t.ty)),
            p => (p, None),
        };
        if let syn::Pat::Ident(p) = pat {
            let object = ty.or_else(|| l.init.as_ref().and_then(|i| self.object(&i.expr)));
            self.vars.insert(p.ident.to_string(), object);
        }
    }

    fn visit_expr_method_call(&mut self, m: &'ast syn::ExprMethodCall) {
        let method = m.method.to_string();
        let receiver = self.object(&m.receiver);

        // Chained calls are recorded in evaluation order: receiver first. The
        // accessor in `bn254().g1_mul(..)` is part of that call, not its own.
        let receiver_is_accessor = matches!(&*m.receiver, Expr::MethodCall(r)
            if r.args.is_empty() && (r.method == "bn254" || r.method == "bls12_381"));
        match (&*m.receiver, receiver_is_accessor) {
            (Expr::MethodCall(accessor), true) => self.visit_expr(&accessor.receiver),
            (other, _) => self.visit_expr(other),
        }

        if let Some(algorithm) = distinctive_method(&method) {
            self.record(algorithm, method, &m.method);
        } else if let Some((algorithm, accessor)) = receiver.and_then(Object::curve) {
            if method != "env" && method != "clone" {
                self.record(algorithm, format!("{accessor}.{method}"), &m.method);
            }
        } else if receiver == Some(Object::Crypto) {
            match method.as_str() {
                "sha256" => self.record(&SHA256, method, &m.method),
                "keccak256" => self.record(&KECCAK256, method, &m.method),
                // Kept in a variable or passed on. Its operations may be out
                // of sight, so the accessor itself is the evidence.
                "bn254" => self.record(&BN254, "bn254()".into(), &m.method),
                "bls12_381" => self.record(&BLS12_381, "bls12_381()".into(), &m.method),
                _ => {}
            }
        }

        for arg in &m.args {
            self.visit_expr(arg);
        }
    }

    // `assert!(env.crypto()..)`: syn keeps macro bodies as raw tokens, so parse
    // the ones that are plain expression lists.
    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        if let Ok(exprs) = m.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            // The parsed expressions do not live as long as the file.
            let mut inner = Scanner {
                uses: std::mem::take(&mut self.uses),
                self_type: self.self_type.clone(),
                function: self.function.clone(),
                vars: self.vars.clone(),
            };
            for e in &exprs {
                inner.visit_expr(e);
            }
            self.uses = inner.uses;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calls(source: &str) -> Vec<(String, &'static str, Purpose)> {
        scan_source(source)
            .expect("fixture parses")
            .into_iter()
            .map(|u| (u.call, u.algorithm.id, u.purpose))
            .collect()
    }

    fn body(stmts: &str) -> Vec<(String, &'static str, Purpose)> {
        calls(&format!("fn f(env: Env) {{ {stmts} }}"))
    }

    #[test]
    fn classifies_every_direct_host_function() {
        for (method, id, quantum) in [
            ("sha256", "sha-256", QuantumStatus::Safe),
            ("keccak256", "keccak-256", QuantumStatus::Safe),
            ("ed25519_verify", "ed25519", QuantumStatus::Vulnerable),
            (
                "secp256k1_recover",
                "ecdsa-secp256k1",
                QuantumStatus::Vulnerable,
            ),
            (
                "secp256r1_verify",
                "ecdsa-secp256r1",
                QuantumStatus::Vulnerable,
            ),
            ("ml_dsa_44_verify", "ml-dsa-44", QuantumStatus::Safe),
            ("ml_dsa_65_verify", "ml-dsa-65", QuantumStatus::Safe),
            ("ml_dsa_87_verify", "ml-dsa-87", QuantumStatus::Safe),
        ] {
            let uses = scan_source(&format!("fn f(env: Env) {{ env.crypto().{method}(&a); }}"))
                .expect("fixture parses");
            assert_eq!(uses.len(), 1, "{method}");
            assert_eq!(uses[0].algorithm.id, id);
            assert_eq!(uses[0].algorithm.quantum, quantum);
            assert_eq!(uses[0].call, method);
        }
    }

    #[test]
    fn finds_poseidon_on_the_hazmat_interface() {
        let got = body(
            "env.crypto_hazmat().poseidon_permutation(&i); \
             env.crypto_hazmat().poseidon2_permutation(&i);",
        );
        let ids: Vec<_> = got.iter().map(|g| g.1).collect();
        assert_eq!(ids, ["poseidon", "poseidon2"]);
    }

    #[test]
    fn chained_curve_call_is_one_use() {
        assert_eq!(
            body("env.crypto().bn254().pairing_check(a, b);"),
            [("bn254().pairing_check".into(), "bn254", Purpose::Proof)]
        );
    }

    #[test]
    fn same_method_name_is_attributed_to_the_right_curve() {
        let got = body(
            "let bn = env.crypto().bn254(); let bls = env.crypto().bls12_381(); \
             bn.g1_add(&a, &b); bls.g1_add(&a, &b);",
        );
        let got: Vec<_> = got.iter().map(|g| (g.0.as_str(), g.1)).collect();
        assert_eq!(
            got,
            [
                ("bn254()", "bn254"),
                ("bls12_381()", "bls12-381"),
                ("bn254().g1_add", "bn254"),
                ("bls12_381().g1_add", "bls12-381"),
            ]
        );
    }

    #[test]
    fn follows_bindings_and_typed_parameters() {
        assert_eq!(body("let c = env.crypto(); c.sha256(&d);").len(), 1);
        assert_eq!(
            calls("fn f(c: &Crypto, b: &Bls12_381) { c.keccak256(&d); b.g2_mul(&p, &s); }").len(),
            2
        );
    }

    #[test]
    fn ignores_ambiguous_names_on_unrelated_receivers() {
        assert!(body("hasher.sha256(&d); curve.g1_add(&a, &b);").is_empty());
        // The crypto binding is shadowed, then restored after the block.
        assert_eq!(
            body("let c = env.crypto(); { let c = other(); c.sha256(&d); } c.sha256(&d);").len(),
            1
        );
    }

    #[test]
    fn looks_inside_assert_macros_with_the_surrounding_bindings() {
        assert_eq!(
            body("let c = env.crypto(); assert!(c.sha256(&d) == want, \"bad\");").len(),
            1
        );
    }

    #[test]
    fn nested_calls_are_all_found() {
        let got = body("env.crypto().ed25519_verify(&pk, &env.crypto().sha256(&m).into(), &s);");
        assert_eq!(got.len(), 2);
    }

    #[test]
    fn bls_signatures_and_check_auth_are_auth_not_proof() {
        let got = body(
            "let bls = env.crypto().bls12_381(); let h = bls.hash_to_g2(&m, &d); \
             bls.pairing_check(a, b);",
        );
        assert!(got.iter().all(|g| g.2 == Purpose::Auth), "{got:?}");

        let got = calls(
            "impl Acct { fn __check_auth(env: Env) { env.crypto().bn254().pairing_check(a, b); } \
             fn verify(env: Env) { env.crypto().bn254().pairing_check(a, b); } }",
        );
        assert_eq!(got[0].2, Purpose::Auth);
        assert_eq!(got[1].2, Purpose::Proof);
    }

    #[test]
    fn records_function_and_line() {
        let uses = scan_source(
            "impl Vault {\n  pub fn id(env: Env) {\n    env\n      .crypto()\n      .sha256(&d);\n  }\n}\nfn free(env: Env) { env.crypto().sha256(&d); }",
        )
        .expect("fixture parses");
        assert_eq!((uses[0].function.as_str(), uses[0].line), ("Vault::id", 5));
        assert_eq!((uses[1].function.as_str(), uses[1].line), ("free", 8));
    }

    #[test]
    fn skips_test_only_code_but_keeps_not_test() {
        let src = r#"
            #[cfg(test)] mod test { fn a(env: Env) { env.crypto().sha256(&d); } }
            #[cfg(all(test, feature = "x"))] fn b(env: Env) { env.crypto().sha256(&d); }
            #[test] fn c() { env.crypto().sha256(&d); }
            #[cfg(not(test))] fn kept(env: Env) { env.crypto().sha256(&d); }
            #[cfg(any(test, feature = "x"))] fn kept_too(env: Env) { env.crypto().sha256(&d); }
        "#;
        let uses = scan_source(src).expect("fixture parses");
        let fns: Vec<_> = uses.iter().map(|u| u.function.as_str()).collect();
        assert_eq!(fns, ["kept", "kept_too"]);
    }

    #[test]
    fn unparseable_source_is_an_error_not_an_empty_inventory() {
        assert!(scan_source("fn broken( {").is_err());
        assert!(scan_source("").is_ok_and(|uses| uses.is_empty()));
    }

    #[test]
    fn crate_lookup_ignores_separator_style() {
        assert_eq!(
            known_crate("ark_groth16").map(|c| c.name),
            Some("ark-groth16")
        );
        assert_eq!(known_crate("bls12-381").map(|c| c.name), Some("bls12_381"));
        assert!(known_crate("serde").is_none());
    }
}
