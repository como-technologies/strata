#!/usr/bin/env bash
# The terminal UI test (#1163, #1164, #1165): the screens :records, :profiles, and :clusters of
# `strata tui` hold the document of each command that they show. Each document equals the --json
# of its command, apart from the times of the run.
#
#   examples/live/tui.sh
#
# It writes a record of each version of PROFILES into releases/. Then it runs
# `strata tui --print SCREEN --json` on the glob releases/*.json for each screen. It reads the
# screen and the detail of each row. :profiles reads the profile versions of the project of the
# key, their newer versions, and their consumers (#1164). For each document, it runs strata with
# the arguments that the document names. It compares the two documents with no field of the times
# of a run.
#
# PROFILES holds the versions, by <name>@<version>, in the project of the key. The default is the
# three versions that `just live-profiles` publishes. Each request of :records and :profiles is a
# GET. :clusters reads each cluster of the project. It asks Palette about a move of a cluster to a
# newer version with `compare --repave`. That is a POST to a validate route, which keeps the nodes
# of the cluster. No profile, no cluster, no cost. Results go under runs/<UTC time>/tui/, or OUT.
# Exit 0 only when no check fails.
set -uo pipefail
script=tui
. "$(cd "$(dirname "$0")" && pwd)/lib.sh"
case "${1:-}" in "") ;; *) usage; exit 2 ;; esac
[ -x "$strata" ] || die "no strata binary at $strata"

profiles=${PROFILES:-$(prefixed_name profile)@1.0.0 $(prefixed_name registries)@1.0.0 $(prefixed_name addon)@1.0.0}

run=${OUT:-$live/runs/$(date -u +%Y%m%dT%H%M%SZ)/tui}
mkdir -p "$run/releases" && cd "$run" || exit 2

summary() {
  write_summary "terminal UI test" ": the screens $(md span ":records"), $(md span ":profiles"), and $(md span ":clusters") on $(md span "$profiles")."
}
trap summary EXIT

# The times of a run: when strata wrote a document, when it checked a record, and when it read the
# live side of a diff. The record side keeps the time of the record, which is the same in both.
times='walk(if type == "object" then del(.generatedAt, .checkedAt, .fetchedAt) else . end)'

# records: write the record of each version of PROFILES into releases/
records() {
  local p
  for p in $profiles; do
    "$strata" snapshot "$p" -o "releases/$p.json" -q || return 1
  done
}

# same_documents SCREEN: run strata with the arguments of each document of SCREEN.out, the output
# of a check. Compare the two documents with no time of a run. It prints one line for each
# command. It fails when one differs, or when the screen holds no document.
same_documents() {
  local screen=$1 n i a differ=0 args
  n=$(jq '.documents | length' "$screen.out") || return 2
  for ((i = 0; i < n; i++)); do
    args=()
    while IFS= read -r a; do args+=("$a"); done < <(jq -r --argjson i "$i" '.documents[$i].args[]' "$screen.out")
    "$strata" "${args[@]}" > "$screen-$i.json" 2> "$screen-$i.err"
    if diff <(jq -S "$times" "$screen-$i.json") \
      <(jq -S --argjson i "$i" ".documents[\$i].document | $times" "$screen.out") > "$screen-$i.diff"; then
      echo "same: strata ${args[*]}"
    else
      echo "differs: strata ${args[*]}, see $screen-$i.diff"
      differ=1
    fi
  done
  [ "$n" -gt 0 ] && [ "$differ" = 0 ]
}

echo "== the screen :records and its commands (#1163)" | tee -a steps.log
check tui-records 0 '#1163: a record of each version of PROFILES' -- records
check tui-screen 0 '#1163: strata tui --print :records --json writes the documents of the screen and of its rows' -- \
  "$strata" tui --print :records --records 'releases/*.json' --json
check tui-screen-holds 0 '#1163: the documents are of verify, verify --who, behind, and same-release' -- \
  jq -e '[.documents[].args | .[0] + (if index("--who") then " --who" else "" end)] | unique
    == ["behind", "same-release", "verify", "verify --who"]' tui-screen.out
check tui-documents-same 0 '#1163: each document equals the --json of its command, apart from the times' -- \
  same_documents tui-screen

echo "== the screen :profiles and its commands (#1164)" | tee -a steps.log
check tui-profiles 0 '#1164: strata tui --print :profiles --json writes the documents of the screen and of its rows' -- \
  "$strata" tui --print :profiles --records 'releases/*.json' --json
check tui-profiles-holds 0 '#1164: the documents are of list, behind, and consumers' -- \
  jq -e '[.documents[].args[0]] | unique == ["behind", "consumers", "list"]' tui-profiles.out
check tui-profiles-same 0 '#1164: each document equals the --json of its command, apart from the times' -- \
  same_documents tui-profiles

echo "== the screen :clusters and its commands (#1165)" | tee -a steps.log
check tui-clusters 0 '#1165: strata tui --print :clusters --json writes the documents of the screen and of its rows' -- \
  "$strata" tui --print :clusters --records 'releases/*.json' --json
check tui-clusters-holds 0 '#1165: the first document is the list of the clusters and the filters, and each other is of list or compare' -- \
  jq -e '(.documents[0].args[:4] == ["list", "clusters", "filters", "--detail"])
    and ([.documents[].args[0]] - ["list", "compare"] == [])' tui-clusters.out
check tui-clusters-same 0 '#1165: each document equals the --json of its command, apart from the times' -- \
  same_documents tui-clusters

echo "tui: $failures check(s) failed; results in $run"
[ "$failures" = 0 ]
