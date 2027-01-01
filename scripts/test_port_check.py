"""port_check.py unit tests: python -m unittest discover -s scripts -p "test_*.py"."""
import json
import sys
import unittest
from unittest.mock import patch

import dev_check
import port_check

METADATA = {
    "workspace_members": ["a", "b"],
    "packages": [
        {"id": "b", "name": "b", "targets": [{"src_path": "/w/b/src/lib.rs"}]},
        {"id": "a", "name": "a", "targets": [{"src_path": "/w/a/src/lib.rs"}]},
    ],
}


class PortCheckTest(unittest.TestCase):
    def test_runs_every_gate_with_nightly_fmt_and_all_features(self):
        with patch.object(sys, "argv", ["port_check.py", "--bash", "/chosen/bash"]):
            with patch.object(dev_check, "capture", return_value=json.dumps(METADATA).encode()), \
                    patch.object(dev_check, "run") as run:
                self.assertEqual(port_check.main(), 0)
        self.assertEqual([args.args for args in run.call_args_list], [
            (sys.executable, "-m", "unittest", "discover", "-s", "scripts", "-p", "test_*.py"),
            ("cargo", "+nightly", "fmt", "--check", "-p", "a", "-p", "b"),
            ("cargo", "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"),
            ("cargo", "clippy", "--locked", "--workspace", "--all-targets", "--all-features",
             "--", "-D", "warnings"),
            ("/chosen/bash", "scripts/fetch-upstream.sh"),
            ("cargo", "test", "--locked", "--workspace", "--all-features", "--no-fail-fast"),
            (sys.executable, "scripts/interpreter_check.py"),
            ("/chosen/bash", "scripts/sources.sh", "--check"),
            ("/chosen/bash", "scripts/parity-check.sh"),
            (sys.executable, "scripts/classes.py", "check"),
        ])

    def test_failures_do_not_stop_later_checks(self):
        with patch.object(sys, "argv", ["port_check.py", "--bash", "bash"]):
            with patch.object(dev_check, "capture", return_value=json.dumps(METADATA).encode()), \
                    patch.object(dev_check, "run",
                                 side_effect=dev_check.subprocess.CalledProcessError(1, "x")) as run:
                self.assertEqual(port_check.main(), 1)
        self.assertEqual(run.call_count, 10)


if __name__ == "__main__":
    unittest.main()
