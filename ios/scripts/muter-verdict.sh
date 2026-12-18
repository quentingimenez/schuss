#!/usr/bin/env bash
# The verdict on a JSON report of Muter: muter-verdict.sh REPORT FILE..., where each FILE is a
# source that mutate.sh gave Muter, as a path from ios/SchussKit. It passes when Muter reports
# exactly those files and kills every mutant of them. A given file that Muter does not report,
# because it read none of it or found nothing to mutate in it, fails: nothing was checked there.
# Killed: a test failed, the tests crashed, or they ran out of time. The report of the Muter of
# MUTER_VERSION names each file without its directory (fileName; it does not write the path), so
# two given files of the same name fail: the report could not tell them apart.
set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "usage: muter-verdict.sh REPORT FILE..." >&2
  exit 1
fi
report=$1
shift

given=$(printf '%s\n' "${@##*/}" | sort)
if [ -n "$(uniq -d <<<"$given")" ]; then
  echo "muter-verdict.sh: two of its files have the same name, which the report cannot tell apart:" >&2
  uniq -d <<<"$given" >&2
  exit 1
fi
reported=$(jq -r '.fileReports[].fileName' "$report" | sort)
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
