#!/bin/sh
# Runs the unit tests of tools/toshy-parity, the local parity check
# (tools/toshy-parity/README.md). They use only self-written fixtures: no
# reference files, no devices, no cabbie build.
#
# Usage: sh scripts/test-parity-tool.sh
# `check.sh scripts` runs it on the build host. PYTHON overrides python3.
set -eu

cd "$(dirname "$0")/../tools/toshy-parity"
"${PYTHON:-python3}" -B -m unittest discover -s tests -t .
