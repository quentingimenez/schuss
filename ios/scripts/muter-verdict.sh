#!/usr/bin/env bash
# The verdict on a JSON report of Muter: muter-verdict.sh REPORT FILE..., where each FILE is a
# source that mutate.sh gave Muter, as a path from ios/SchussKit. It passes when Muter reports
# exactly those files and kills every mutant of them. A given file that Muter does not report,
# because it read none of it or found nothing to mutate in it, fails: nothing was checked there.
# Killed: a test failed, the tests crashed, or they ran out of time.
set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "usage: muter-verdict.sh REPORT FILE..." >&2
  exit 1
fi
report=$1
shift

# Each reported file as a path from the package: from the last `Sources/` of its path in the
# copy that Muter mutates.
reported=$(jq -r '.fileReports[].path | .[([match("Sources/"; "g").offset] | last):]' "$report" |
  sort)
given=$(printf '%s\n' "$@" | sort)
if [ "$reported" != "$given" ]; then
  echo "muter-verdict.sh: Muter reports other files than it was given" >&2
  echo "given:" >&2
  echo "$given" >&2
  echo "reported:" >&2
  echo "$reported" >&2
  exit 1
fi

killed='.testSuiteOutcome | IN("failed", "runtimeError", "timeout")'
total=$(jq '[.fileReports[].appliedOperators[]] | length' "$report")
jq -r '.fileReports[].appliedOperators[].testSuiteOutcome' "$report" | sort | uniq -c
left=$(jq "[.fileReports[].appliedOperators[] | select($killed | not)] | length" "$report")
if [ "$left" -ne 0 ]; then
  echo "muter-verdict.sh: $left of $total mutants not killed:" >&2
  jq -c ".fileReports[] | .fileName as \$file | .appliedOperators[] | select($killed | not)
    | {file: \$file, outcome: .testSuiteOutcome, point: .mutationPoint,
       mutant: .mutationSnapshot}" "$report" >&2
  exit 1
fi
echo "muter-verdict.sh: $total mutants tested, all killed, in $*"
