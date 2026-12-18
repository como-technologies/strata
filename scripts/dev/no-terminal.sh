#!/usr/bin/env bash
# Make sure that a strata binary with no argument and no terminal prints the usage and exits 2.
# strata on a terminal opens the terminal UI, and a script or a pipeline must see no change. The
# job `build x86_64-unknown-linux-musl` of the checks and each build of a release run this script on
# the binary that ships.
#
# Usage: no-terminal.sh STRATA
#
# STRATA is the path of the binary. The script runs it with standard input from /dev/null and
# standard output into a file. It exits with 0 when the binary exits 2, prints the usage on
# standard error, and prints nothing on standard output. Else it exits with 1. A wrong use exits
# with 2.
set -uo pipefail

# strata with no argument reads nothing, but a run of a check sends no report, whatever the
# environment of the machine says
export STRATA_REPORT=0

die() {
  echo "no-terminal: $*" >&2
  exit 2
}

strata=${1-}
[ -n "$strata" ] || die "give the path of a strata binary"
[ -x "$strata" ] || die "$strata is no file that runs"

out=$(mktemp)
err=$(mktemp)
trap 'rm -f "$out" "$err"' EXIT

"$strata" < /dev/null > "$out" 2> "$err"
code=$?
failed=0
if [ "$code" != 2 ]; then
  echo "no-terminal: $strata exited with $code, and not with 2" >&2
  failed=1
fi
if ! grep -q '^Usage: strata <COMMAND>' "$err"; then
  echo "no-terminal: standard error holds no usage" >&2
  failed=1
fi
if [ -s "$out" ]; then
  echo "no-terminal: standard output is not empty" >&2
  failed=1
fi
[ "$failed" = 0 ] && echo "no-terminal: $strata printed the usage and exited with 2"
exit "$failed"
