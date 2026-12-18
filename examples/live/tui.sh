#!/usr/bin/env bash
# The terminal UI test (#1163, #1164, #1165, #1166, #1167): each screen of `strata tui` holds the
# document of each command that it shows. The screens are :records, :profiles, :clusters, :packs, and
# the diff of two records. Each document equals the --json of its command, apart from the times of
# the run.
#
#   examples/live/tui.sh
#
# It writes a record of each version of PROFILES into releases/. Then it runs
# `strata tui --print SCREEN --json` on the glob releases/*.json for each screen. It reads the
# screen and the detail of each row. :profiles reads the profile versions of the project of the
# key, their newer versions, and their consumers (#1164). :packs reads the packs that the
# records and the profile versions name (#1166). The diff compares the records of the first two
# versions of PROFILES (#1167). For each document, it runs strata with the
# arguments that the document names. It compares the two documents with no field of the times of
# a run.
#
# Then it reads the user of the key and its roles with api.sh, with no project (#1169). It opens
# the UI on a terminal of `script`, and finds each role in the header. When Palette refuses the
# roles in each project, the header must show the code of the refusal.
#
# At the end, the key s of :profiles writes a record of the first version of PROFILES, through
# --keys of `strata tui --print` (#1168). The record goes to tui-record/, the folder of the glob, and
# `strata verify` must pass on it. The key writes a local file only.
#
# PROFILES holds the versions, by <name>@<version>, in the project of the key. The default is the
# three versions that `just live-profiles` publishes. Each request of :records and :profiles is a
# GET. :clusters reads each cluster of the project, and asks Palette no question: only the key R
# asks `compare --repave` (#1183). No profile, no cluster, no cost. Results go under
# runs/<UTC time>/tui/, or OUT. Exit 0 only when no check fails.
set -uo pipefail
script=tui
. "$(cd "$(dirname "$0")" && pwd)/lib.sh"
case "${1:-}" in "") ;; *) usage; exit 2 ;; esac
[ -x "$strata" ] || die "no strata binary at $strata"

profiles=${PROFILES:-$(prefixed_name profile)@1.0.0 $(prefixed_name registries)@1.0.0 $(prefixed_name addon)@1.0.0}

run=${OUT:-$live/runs/$(date -u +%Y%m%dT%H%M%SZ)/tui}
mkdir -p "$run/releases" && cd "$run" || exit 2

summary() {
  write_summary "terminal UI test" ": the screens $(md span ":records"), $(md span ":profiles"), $(md span ":clusters"), $(md span ":packs"), and the diff of two records on $(md span "$profiles")."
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
check tui-clusters-holds 0 '#1165, #1183: the first document is the list of the clusters and the filters, each other is of list or compare, and none asks --repave' -- \
  jq -e '(.documents[0].args[:4] == ["list", "clusters", "filters", "--detail"])
    and ([.documents[].args[0]] - ["list", "compare"] == [])
    and ([.documents[].args[] | select(. == "--repave")] == [])' tui-clusters.out
check tui-clusters-same 0 '#1165: each document equals the --json of its command, apart from the times' -- \
  same_documents tui-clusters

echo "== the screen :packs and its commands (#1166)" | tee -a steps.log
check tui-packs 0 '#1166: strata tui --print :packs --json writes the documents of the screen and of its rows' -- \
  "$strata" tui --print :packs --records 'releases/*.json' --json
check tui-packs-holds 0 '#1166: the documents are of list, behind, and packs' -- \
  jq -e '[.documents[].args[0]] | unique == ["behind", "list", "packs"]' tui-packs.out
check tui-packs-same 0 '#1166: each document equals the --json of its command, apart from the times' -- \
  same_documents tui-packs

# The two records of the diff: the records of the first two versions of PROFILES.
read -r first second _ <<< "$profiles"
diff_view=":compare releases/$first.json releases/$second.json"

echo "== the diff of two records (#1167)" | tee -a steps.log
check tui-diff 0 "#1167: strata tui --print ':compare A B' prints the diff of two records, side by side" -- \
  "$strata" tui --print "$diff_view" --records 'releases/*.json'
check tui-diff-json 0 "#1167: with --json, it writes the document of the diff" -- \
  "$strata" tui --print "$diff_view" --records 'releases/*.json' --json
check tui-diff-holds 0 '#1167: the one document is of compare' -- \
  jq -e '[.documents[].args[0]] == ["compare"]' tui-diff-json.out
check tui-diff-same 0 '#1167: the document equals the --json of compare, apart from the times' -- \
  same_documents tui-diff-json

# The project of the key, as api.sh reads it. The UI reads the roles of the key in this project.
project=${PALETTE_PROJECT_UID:-$(from_env_file PALETTE_PROJECT_UID)}

# The names of the roles in an answer of the roles of a user, or in one project of it.
role_names='(.roles // [])[].name, (.inheritedRoles // [])[].name'

# expected_roles: the words that the header must show, one on each line, with no blank. They are the
# role names of the user of the key in the project and in the tenant. With no project, they are the
# names in the tenant. When Palette refuses the roles in each project, the header shows the refusal alone, so
# its code is the one word. `none` stands for no role at all.
expected_roles() {
  {
    if [ -z "$project" ]; then
      body_of tui-tenant-roles.out | jq -r "$role_names"
    elif answered 200 tui-project-roles.out; then
      body_of tui-project-roles.out | jq -r --arg p "$project" ".projects[]? | select(.uid == \$p) | $role_names"
      body_of tui-tenant-roles.out | jq -r "$role_names"
    else
      body_of tui-project-roles.out | jq -r '.code'
    fi
  } | tr -d ' ' | sed '/^$/d' | sort -u > expected-roles.txt || return 2
  [ -s expected-roles.txt ] || echo none > expected-roles.txt
}

# shown: what the UI showed on the terminal, from ui.raw, with no escape code and no blank. The UI
# moves the cursor over a blank, so a role name shows with no blank.
shown() { sed -E 's/\x1b\[[0-9;?]*[ -\/]*[@-~]//g; s/\x1b[()][A-Za-z0-9]//g' ui.raw | tr -d ' \r'; }

# shows_each_role: each word of expected-roles.txt is in what the UI showed
shows_each_role() {
  local word
  while IFS= read -r word; do
    shown | grep -qF -- "$word" || { echo "the header does not show $word"; return 1; }
  done < expected-roles.txt
}

# ui_header: open the UI on a terminal of script. End it with q when the header shows each word of
# expected-roles.txt, or after UI_WAIT seconds. ui.raw holds what the terminal showed.
ui_header() {
  local i
  : > ui.raw
  {
    # the UI can end before the q, and the write then fails with no harm
    trap '' PIPE
    for ((i = 0; i < ${UI_WAIT:-60}; i++)); do
      shows_each_role > /dev/null && break
      sleep 1
    done
    printf q 2> /dev/null || true
  } | script -q -e -c "stty cols 200 rows 40; $(printf '%q ' "$strata" tui --records 'releases/*.json')" /dev/null > ui.raw
}

echo "== the roles of the key in the header (#1169)" | tee -a steps.log
check tui-key-user 0 '#1169: GET /v1/users/info with no project answers HTTP 200 with the userUid of the key' -- \
  "$live/api.sh" tenant-get-status /v1/users/info
user=$(body_of tui-key-user.out 2> /dev/null | jq -r '.userUid // empty' 2> /dev/null)
check tui-key-user-says 0 '#1169: the answer holds a userUid' -- test -n "$user"
check tui-tenant-roles 0 '#1169: GET /v1/users/{uid}/roles of the user of the key, with no project' -- \
  "$live/api.sh" tenant-get-status "/v1/users/$user/roles"
check tui-tenant-roles-says 0 '#1169: Palette answers HTTP 200 with no permission: the user reads its own roles' -- \
  answer_is 200 tui-tenant-roles.out '.roles | type == "array"'
check tui-project-roles 0 '#1169: GET /v1/users/{uid}/projects of the user of the key, with no project' -- \
  "$live/api.sh" tenant-get-status "/v1/users/$user/projects"
check tui-project-roles-says ? '#1169: HTTP 200 for a key with user.get in the tenant, else HTTP 403 with AccessDenied' -- \
  head -n 1 tui-project-roles.out
check tui-expected-roles 0 '#1169: the role names of the key in the project and in the tenant, or the code of the refusal' -- \
  expected_roles
check tui-header 0 '#1169: strata tui on a terminal, until its header shows the roles' -- ui_header
check tui-header-roles 0 '#1169: the header shows each role of the key, or the code of the refusal of user.get' -- \
  shows_each_role

# The first version of PROFILES, which the key s records. The filter / keeps its row of :profiles.
first=${profiles%% *}

echo "== the key s writes a record of the lab (#1168)" | tee -a steps.log
check tui-key-record 0 '#1168: s on the first version of PROFILES in :profiles, through --keys, writes its record into the folder of the glob' -- \
  "$strata" tui --print :profiles --records 'tui-record/*.json' --keys "/$first"$'\ns\n'
check tui-key-verify 0 '#1168: strata verify passes on the record that s wrote' -- \
  "$strata" verify "tui-record/$first.json"

echo "tui: $failures check(s) failed; results in $run"
[ "$failures" = 0 ]
