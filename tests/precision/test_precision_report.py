"""Tests for scripts/precision-report. They need neither the corpus nor a build."""
from __future__ import annotations

import importlib.machinery
import importlib.util
import pathlib
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]


def _load():
    # The script has no .py extension, so it cannot be imported by name.
    loader = importlib.machinery.SourceFileLoader(
        "precision_report", str(ROOT / "scripts/precision-report")
    )
    module = importlib.util.module_from_spec(
        importlib.util.spec_from_loader("precision_report", loader)
    )
    sys.modules["precision_report"] = module
    loader.exec_module(module)
    return module


sys.dont_write_bytecode = True
report = _load()


def finding(rule="auth_gap", file="src/lib.rs", location="mint:10", severity="Critical"):
    return {"rule": rule, "file": file, "location": location, "severity": severity}


def scan(findings, labels=None, **repo):
    repo = {"name": "demo", "title": "Demo", "repo": "https://example.com/demo",
            "commit": "a" * 40, "ref": "v1", **repo}
    return report.Scan(repo, findings, 1000, labels or {})


MINT = ("auth_gap", "src/lib.rs", "mint")


class MatchingTests(unittest.TestCase):
    def test_line_numbers_do_not_matter(self) -> None:
        s = scan([finding(location="mint:10"), finding(location="mint:99")], {MINT: "fp"})
        self.assertEqual(s.verdicts, ["fp", "fp"])

    def test_unreviewed_severities_do_not_inherit_a_verdict(self) -> None:
        s = scan([finding(), finding(severity="Warning")], {MINT: "fp"})
        self.assertEqual(s.verdicts, ["fp", None])
        self.assertEqual(s.unlabelled(), [])

    def test_unlabelled_lists_only_triaged_severities(self) -> None:
        s = scan([finding(severity=x) for x in ("Critical", "Error", "High", "Warning", "Info")])
        self.assertEqual([f["severity"] for f in s.unlabelled()], ["Critical", "Error", "High"])


class RegressionTests(unittest.TestCase):
    def test_criticals_over_the_limit_fail(self) -> None:
        findings = [finding(), finding(severity="Error")]
        self.assertEqual(report.regressions([scan(findings, max_critical=1)]), [])
        self.assertEqual(len(report.regressions([scan(findings, max_critical=0)])), 1)
        self.assertEqual(report.regressions([scan(findings)]), [])

    def test_losing_a_true_positive_fails_but_losing_a_false_one_does_not(self) -> None:
        self.assertIn("lost true positive", report.regressions([scan([], {MINT: "tp"})])[0])
        self.assertEqual(report.regressions([scan([], {MINT: "fp"})]), [])

    def test_a_downgraded_true_positive_is_not_lost(self) -> None:
        self.assertEqual(
            report.regressions([scan([finding(severity="Warning")], {MINT: "tp"})]), []
        )


class LabelFileTests(unittest.TestCase):
    def _load(self, **overrides):
        entry = {"rule": "r", "file": "f.rs", "function": "g", "verdict": "tp", "reason": "why"}
        entry.update(overrides)
        block = "[[label]]\n" + "".join(f'{k} = "{v}"\n' for k, v in entry.items())
        with tempfile.TemporaryDirectory() as tmp:
            path = pathlib.Path(tmp, "demo.toml")
            path.write_text(block * overrides.pop("copies", 1), encoding="utf-8")
            return report.load_labels(path)

    def test_valid_label(self) -> None:
        self.assertEqual(self._load(), {("r", "f.rs", "g"): "tp"})

    def test_invalid_labels_are_rejected(self) -> None:
        for overrides, message in (
            ({"verdict": "maybe"}, "verdict must be one of"),
            ({"reason": " "}, "needs a reason"),
            ({"copies": 2}, "labelled twice"),
        ):
            with self.subTest(**overrides), self.assertRaisesRegex(report.ReportError, message):
                self._load(**overrides)


class ScanTests(unittest.TestCase):
    def test_empty_output_is_an_error_not_a_clean_scan(self) -> None:
        # `sanctifier analyze` exits 0 and prints nothing for a refused project.
        # Python ignores the unknown "analyze" file here and prints nothing too.
        with tempfile.TemporaryDirectory() as tmp:
            pathlib.Path(tmp, "analyze").write_text("", encoding="utf-8")
            with self.assertRaisesRegex(report.ReportError, "failed"):
                report.analyze(pathlib.Path(sys.executable), pathlib.Path(tmp), ".")

    def test_finds_topmost_cargo_projects(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            for d in ("a", "a/nested", "b/c", "target/x"):
                path = pathlib.Path(tmp, d)
                path.mkdir(parents=True, exist_ok=True)
                (path / "Cargo.toml").touch()
            projects = [p.replace("\\", "/") for p in report.cargo_projects(pathlib.Path(tmp))]
            self.assertEqual(projects, ["a", "b/c"])


class RenderTests(unittest.TestCase):
    def test_precision_ignores_wontfix_and_handles_no_labels(self) -> None:
        self.assertEqual(report.precision(1, 3), "25%")
        self.assertEqual(report.precision(0, 0), "–")

    def test_report_has_repo_subset_and_rule_rows(self) -> None:
        s = scan(
            [finding(), finding(file="pkg/a.rs"), finding(file="pkg-other/a.rs")],
            {MINT: "tp", ("auth_gap", "pkg/a.rs", "mint"): "fp"},
            subsets=["pkg"],
        )
        text = report.render([s])
        self.assertIn("| Demo | 1.0 | 3 | 3.0 | 3 | 0 | 1 | 1 | 0 | 50% |", text)
        self.assertIn("| ↳ `pkg` |  | 1 |  | 1 | 0 | 0 | 1 | 0 | 0% |", text)
        self.assertIn("| `auth_gap` | 3 | 3.00 | 1 | 1 | 0 | 1 | 50% |", text)


class CommittedDataTests(unittest.TestCase):
    def test_manifest_and_labels_are_valid(self) -> None:
        names = {r["name"] for r in report.load_manifest(ROOT / "benchmarks/corpus/manifest.toml")}
        for path in (ROOT / "benchmarks/labels").glob("*.toml"):
            self.assertIn(path.stem, names)
            self.assertTrue(report.load_labels(path))


if __name__ == "__main__":
    unittest.main()
