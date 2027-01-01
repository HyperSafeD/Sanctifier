import pathlib
import tempfile
import unittest
from contextlib import redirect_stderr
from io import StringIO
from unittest.mock import patch


ROOT = pathlib.Path(__file__).resolve().parents[2]


class ActionInputTests(unittest.TestCase):
    def test_accepts_normalized_valid_inputs(self) -> None:
        from scripts.action_inputs import validate_inputs

        got = validate_inputs(
            path=".",
            min_severity="HIGH",
            format="SARIF",
            upload_sarif="yes",
            sarif_output="reports/results.sarif",
            debug="TRUE",
        )

        self.assertEqual(got.path, ".")
        self.assertEqual(got.min_severity, "high")
        self.assertEqual(got.format, "sarif")
        self.assertEqual(got.upload_sarif, "true")
        self.assertEqual(got.sarif_output, "reports/results.sarif")
        self.assertEqual(got.debug, "true")

    def _validate_cbom(self, **overrides: str):
        from scripts.action_inputs import validate_inputs

        return validate_inputs(
            path=".",
            min_severity="high",
            format="sarif",
            upload_sarif="true",
            sarif_output="out.sarif",
            debug="false",
            **overrides,
        )

    def test_crypto_inventory_is_off_by_default(self) -> None:
        got = self._validate_cbom()
        self.assertEqual(got.crypto_inventory, "false")
        self.assertEqual(got.cbom_output, "sanctifier-cbom.cdx.json")
        self.assertEqual(got.cbom_artifact_name, "sanctifier-cbom")

    def test_accepts_crypto_inventory_inputs(self) -> None:
        got = self._validate_cbom(
            crypto_inventory="YES",
            cbom_output="reports/vault.cdx.json",
            cbom_artifact_name="cbom-vault",
        )
        self.assertEqual(got.crypto_inventory, "true")
        self.assertEqual(got.cbom_output, "reports/vault.cdx.json")
        self.assertEqual(got.cbom_artifact_name, "cbom-vault")

    def test_rejects_unsafe_crypto_inventory_inputs(self) -> None:
        for overrides, message in (
            ({"crypto_inventory": "maybe"}, "crypto-inventory must be true or false"),
            ({"cbom_output": "../cbom.json"}, "path traversal"),
            ({"cbom_output": "cbom.xml"}, "'.json' file extension"),
            ({"cbom_artifact_name": "a/b"}, "cbom-artifact-name"),
            ({"cbom_artifact_name": "a\nEVIL=1"}, "cbom-artifact-name"),
            ({"cbom_artifact_name": ""}, "cbom-artifact-name"),
        ):
            with self.subTest(**overrides), self.assertRaisesRegex(ValueError, message):
                self._validate_cbom(**overrides)

    def test_rejects_unknown_format(self) -> None:
        from scripts.action_inputs import validate_inputs

        with self.assertRaisesRegex(ValueError, "format must be one of"):
            validate_inputs(
                path=".",
                min_severity="high",
                format="xml",
                upload_sarif="true",
                sarif_output="out.sarif",
                debug="false",
            )

    def test_rejects_invalid_severity(self) -> None:
        from scripts.action_inputs import validate_inputs

        with self.assertRaisesRegex(ValueError, "min-severity must be one of"):
            validate_inputs(
                path=".",
                min_severity="urgent",
                format="sarif",
                upload_sarif="true",
                sarif_output="out.sarif",
                debug="false",
            )

    def test_rejects_path_traversal(self) -> None:
        from scripts.action_inputs import validate_inputs

        with self.assertRaisesRegex(ValueError, "path traversal"):
            validate_inputs(
                path="../outside",
                min_severity="high",
                format="sarif",
                upload_sarif="true",
                sarif_output="out.sarif",
                debug="false",
            )

    def test_rejects_missing_scan_path(self) -> None:
        from scripts.action_inputs import validate_inputs

        with self.assertRaisesRegex(ValueError, "does not exist"):
            validate_inputs(
                path="missing-contract-dir",
                min_severity="high",
                format="sarif",
                upload_sarif="true",
                sarif_output="out.sarif",
                debug="false",
            )

    def test_main_reports_invalid_input_as_github_error(self) -> None:
        from scripts.action_inputs import main

        with tempfile.TemporaryDirectory() as tmp:
            output = pathlib.Path(tmp) / "env"
            stderr = StringIO()
            with patch(
                "sys.argv",
                [
                    "action_inputs.py",
                    "--path",
                    ".",
                    "--min-severity",
                    "urgent",
                    "--format",
                    "sarif",
                    "--upload-sarif",
                    "true",
                    "--sarif-output",
                    "out.sarif",
                    "--debug",
                    "false",
                    "--output",
                    str(output),
                ],
            ), redirect_stderr(stderr):
                exit_code = main()

        self.assertEqual(exit_code, 2)
        self.assertIn(
            "::error title=Invalid Input::Sanctifier action input error:",
            stderr.getvalue(),
        )

    # ── SARIF upload correctness ──────────────────────────────────────────────

    def test_rejects_sarif_output_without_sarif_extension_when_format_is_sarif(self) -> None:
        from scripts.action_inputs import validate_inputs

        with self.assertRaisesRegex(ValueError, r"\.sarif"):
            validate_inputs(
                path=".",
                min_severity="high",
                format="sarif",
                upload_sarif="true",
                sarif_output="results.json",
                debug="false",
            )

    def test_accepts_sarif_output_without_sarif_extension_when_format_is_text(self) -> None:
        from scripts.action_inputs import validate_inputs

        got = validate_inputs(
            path=".",
            min_severity="high",
            format="text",
            upload_sarif="false",
            sarif_output="results.txt",
            debug="false",
        )
        self.assertEqual(got.sarif_output, "results.txt")

    def test_accepts_sarif_output_without_sarif_extension_when_format_is_json(self) -> None:
        from scripts.action_inputs import validate_inputs

        got = validate_inputs(
            path=".",
            min_severity="high",
            format="json",
            upload_sarif="false",
            sarif_output="results.json",
            debug="false",
        )
        self.assertEqual(got.sarif_output, "results.json")

    def test_rejects_absolute_sarif_output_path(self) -> None:
        from scripts.action_inputs import validate_inputs

        with self.assertRaisesRegex(ValueError, "must be relative"):
            validate_inputs(
                path=".",
                min_severity="high",
                format="sarif",
                upload_sarif="true",
                sarif_output="/tmp/results.sarif",
                debug="false",
            )

    def test_rejects_sarif_output_with_path_traversal(self) -> None:
        from scripts.action_inputs import validate_inputs

        with self.assertRaisesRegex(ValueError, "path traversal"):
            validate_inputs(
                path=".",
                min_severity="high",
                format="sarif",
                upload_sarif="true",
                sarif_output="../results.sarif",
                debug="false",
            )

    def test_main_emits_warning_when_upload_sarif_true_but_format_is_not_sarif(self) -> None:
        from scripts.action_inputs import main

        with tempfile.TemporaryDirectory() as tmp:
            output = pathlib.Path(tmp) / "env"
            stderr = StringIO()
            with patch(
                "sys.argv",
                [
                    "action_inputs.py",
                    "--path",
                    ".",
                    "--min-severity",
                    "high",
                    "--format",
                    "json",
                    "--upload-sarif",
                    "true",
                    "--sarif-output",
                    "results.json",
                    "--debug",
                    "false",
                    "--output",
                    str(output),
                ],
            ), redirect_stderr(stderr):
                exit_code = main()

        self.assertEqual(exit_code, 0)
        self.assertIn("::warning title=SARIF Upload Skipped::", stderr.getvalue())


if __name__ == "__main__":
    unittest.main()
