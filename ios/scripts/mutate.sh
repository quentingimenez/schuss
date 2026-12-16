#!/usr/bin/env bash
# Muter (MUTER_VERSION) on the Swift files of the sources of SchussKit that changed since the
# merge base with the branch the PR merges into. It passes when Muter kills every mutant, or when
# no such file changed. Muter mutates whole files: stricter than the changed lines. A survivor is
# killed by a new test, or justified next to the code (ios/CLAUDE.md).
#
# The command line of schuss-texts is left out: its tests are the build of the app, which runs it
# on strings/fr.json, and the UI tests, which read the texts it wrote.
set -euo pipefail
cd "$(dirname "$0")/../.."

base=$(git merge-base HEAD "origin/${GITHUB_BASE_REF:-main}")
files=()
while IFS= read -r file; do
  case "$file" in
    ios/SchussKit/Sources/schuss-texts/*) ;;
    *) files+=("${file#ios/SchussKit/}") ;;
  esac
done < <(git diff --name-only --diff-filter=d "$base" -- 'ios/SchussKit/Sources/*.swift')
if [ "${#files[@]}" -eq 0 ]; then
  echo "mutate.sh: nothing to mutate, no Swift source of SchussKit changed since $base"
  exit 0
fi

muter=${RUNNER_TEMP:?}/muter
rm -rf "$muter"
mkdir -p "$muter"
curl -sSfL -o "$muter/muter.tar.gz" \
  "https://github.com/muter-mutation-testing/muter/releases/download/${MUTER_VERSION}/muter-${MUTER_VERSION}-macos-universal.tar.gz"
echo "${MUTER_SHA256}  $muter/muter.tar.gz" | shasum -a 256 -c -
tar -xzf "$muter/muter.tar.gz" -C "$muter"
binary=$(find "$muter" -type f -name muter | head -n 1)
if [ ! -x "$binary" ]; then
  echo "mutate.sh: no muter in the release ${MUTER_VERSION}" >&2
  exit 1
fi

arguments=()
for file in "${files[@]}"; do
  arguments+=(--files-to-mutate "$file")
done
report=$PWD/ios/build/muter.json
mkdir -p ios/build
rm -f "$report"
(cd ios/SchussKit &&
  "$binary" run --skip-update-check --skip-coverage --format json --output "$report" \
    "${arguments[@]}")

# Killed: a test failed, the tests crashed, or they ran out of time.
killed='.testSuiteOutcome | IN("failed", "runtimeError", "timeout")'
total=$(jq '[.fileReports[].appliedOperators[]] | length' "$report")
jq -r '.fileReports[].appliedOperators[].testSuiteOutcome' "$report" | sort | uniq -c
left=$(jq "[.fileReports[].appliedOperators[] | select($killed | not)] | length" "$report")
if [ "$left" -ne 0 ]; then
  echo "mutate.sh: $left of $total mutants not killed:" >&2
  jq -c ".fileReports[] | .fileName as \$file | .appliedOperators[] | select($killed | not)
    | {file: \$file, outcome: .testSuiteOutcome, point: .mutationPoint,
       mutant: .mutationSnapshot}" "$report" >&2
  exit 1
fi
echo "mutate.sh: $total mutants tested, all killed, in ${files[*]}"
