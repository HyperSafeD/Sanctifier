# Benchmarks

## Precision corpus

Measures how much of what Sanctifier reports on real Soroban contracts is worth acting on. Results: [`docs/benchmarks/precision.md`](../docs/benchmarks/precision.md).

| Path | Purpose |
|---|---|
| [`corpus/manifest.toml`](corpus/manifest.toml) | Repositories to scan, each pinned to a commit |
| [`labels/`](labels) | A verdict for every critical, error and high finding |
| [`scripts/fetch-corpus.sh`](../scripts/fetch-corpus.sh) | Downloads the corpus to `target/corpus` |
| [`scripts/precision-report`](../scripts/precision-report) | Scans the corpus and writes the report |

```bash
scripts/fetch-corpus.sh
cargo build --release -p sanctifier-cli
scripts/precision-report
```

This needs git and Python 3.11 or later. The corpus code is never committed here.

### Labels

```toml
[[label]]
rule = "auth_gap"
file = "packages/tokens/src/fungible/storage.rs"
function = "balance"
verdict = "fp"
reason = "Getter. Its only write is `extend_ttl`, which is not privileged."
```

| Verdict | Meaning |
|---|---|
| `tp` | A real problem in that code |
| `fp` | Not a problem: the rule misread the code, or the code is never deployed |
| `wontfix` | The finding is accurate, but the behaviour is deliberate there |

Precision is `tp / (tp + fp)`. `wontfix` counts for neither side.

A label covers every critical, error or high finding of that rule in that function. Read the code before you label it, and say in the reason what you saw. The corpus is code that other people wrote: before labelling an unknown vulnerability in deployed code as `tp`, report it privately to its maintainers.

### When you change a rule

1. Run `scripts/precision-report` and commit the updated report.
2. It lists new findings as `unlabelled`. Add labels for them.
3. If criticals on OpenZeppelin went down, lower `max_critical` in the manifest to match.
4. Keep the labels of false positives you fixed. The report counts them as no longer reported, and they take effect again if the finding comes back.

### CI

[`precision-benchmark.yml`](../.github/workflows/precision-benchmark.yml) runs `scripts/precision-report --check` every week and on demand. It fails when:

- OpenZeppelin has more criticals than `max_critical`;
- a finding labelled `tp` is no longer reported;
- a repository cannot be scanned.

## Other files

`baseline.json`, `data_schemas_perf.*`, `docs_nav_perf.*` and `check_regression.py` track the speed of repository tooling. `static_reentrancy_fp_corpus.md` lists false-positive cases for one rule.
