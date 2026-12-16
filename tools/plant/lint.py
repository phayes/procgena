"""Checks that the plant crates build with no warnings in every feature set.

    python tools/plant/lint.py

Runs clippy, with warnings as errors, on procgena_plant_bevy's library alone
for each feature set a game can build it with, then on every target with all
features. The engine-free procgena_plant is linted with and without its
`reflect` feature. The
library alone matters: tests and examples turn on `debug` through the
dev-dependency on this crate, so code that only `debug` or the tests use
looks used to `--all-targets` and dead to a game. `-D warnings` goes to
clippy, not RUSTFLAGS, so Bevy is not rebuilt. CI and the Claude Code stop
hook both run this; exits non-zero on the first set that warns.
"""

import os
import shutil
import subprocess
import sys

# The procgena_plant_bevy package, so a bare `--lib` means it. This script
# lives in <workspace>/tools/plant/.
WORKSPACE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ROOT = os.path.join(WORKSPACE, "plant", "crates", "procgena_plant_bevy")

RUNS = [
    ["-p", "procgena_plant", "--lib", "--no-default-features"],
    ["-p", "procgena_plant", "--all-targets", "--all-features"],
    ["--lib"],
    ["--lib", "--features", "debug"],
    ["--lib", "--features", "rapier"],
    ["--lib", "--features", "avian"],
    ["--all-targets", "--all-features"],
]


def cargo():
    found = shutil.which("cargo")
    if found:
        return found
    # The user's PowerShell has no cargo on PATH.
    home = os.path.join(os.path.expanduser("~"), ".cargo", "bin", "cargo")
    return home + (".exe" if os.name == "nt" else "")


def main():
    for args in RUNS:
        command = [cargo(), "clippy", "--quiet", *args, "--", "-D", "warnings"]
        print("lint:", " ".join(command[1:]), flush=True)
        if subprocess.run(command, cwd=ROOT).returncode != 0:
            print(f"lint: warnings with {' '.join(args)}", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
