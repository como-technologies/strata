#!/usr/bin/env bash
# Report the pack versions that records pin and that a registry offers a newer version of, as
# issues: a scheduled `strata behind`.
#
#   scripts/ci/upstream-report.sh <record or pattern>... [--repo OWNER/REPO] [--host github|gitlab]
#                                 [--label NAME] [--no-impact] [--save FILE] [--dry-run]
#
# Runs `strata behind --format json` over the records; strata expands a quoted pattern such as
# 'releases/**/*.json'.
#
# A record can pin a pack of a registry behind the newest version that it can move to. Each such
# pack has one open issue labeled NAME (default strata-behind). An empty label, or one of only
# spaces, stops the script with exit 2 before any call. The marker
# <!-- strata-behind: <pack> <registry uid> --> on the first line of its body finds it. The first
# run that finds the pack behind opens the issue, and each later run updates it. The first run
# where each pin of the pack is current closes it with a comment.
#
# The second line of the body keeps the pins as JSON. The next run passes them to
# `strata behind --since`, so the issue names each version that arrived since its last update. The
# issue that a run opens says that this run is the first to find the pack behind. A pack that
# strata could not check keeps its issue as it is. The script leaves the issues of packs that no
# record pins as they are.
#
# For a pin that is behind a newer minor version, the newer column names the next patch, when the
# pin has one. It is the newest patch of the minor version of the pin, from `nextPatch` of
# `strata behind`. The bump column also says whether Palette accepts the move. When Palette
# refuses it, the column gives each error as `strata behind` writes it.
#
# --no-impact skips the comparison of each pin with the newest version, and the question to
# Palette. --save FILE keeps the report of the run. --dry-run prints each issue body and the change
# to each issue, and calls no host.
#
# Exit 0 when no pin is behind, 1 when one is, and 2 when strata could not check a pin or checked
# nothing. The script changes the issues first, so a scheduled job shows the state too. Behind is
# a decision and not an error: run this job apart from the drift report.
#
# Hosts: GitHub through `gh`, and GitLab through the REST API v4 with `curl`. --host picks one;
# without it, the CI variables do: GITLAB_CI or CI_PROJECT_ID means GitLab, else GitHub. On GitLab
# the project is CI_PROJECT_ID or --repo, the API CI_API_V4_URL, and the token GITLAB_TOKEN: a job
# token cannot write issues.
#
# Needs strata (or STRATA_BIN), jq, and the host's tool: gh logged in, or curl and GITLAB_TOKEN.
# The host functions are the ones of verify-report.sh.
set -euo pipefail

script=upstream-report
die() { echo "$script: $*" >&2; exit 2; }
note() { echo "$script: $*" >&2; }

# quietly COMMAND...: run a host call and keep what it prints to itself, unless it fails
quietly() {
  local out
  out=$("$@" 2>&1) || { printf '%s\n' "$out" >&2; return 1; }
}

# The jq functions that write a text into markdown, as strata writes it. `html` is
# `text::html_text`: each `&`, `<`, and `>` is an entity, so a tag of HTML shows as text. `line`
# is `text::markdown_line`, and `word` is `text::markdown_word`. `cell` is `text::markdown_cell`,
# a `line` that `table` gives an escape before each `|`. `controls` is `text::terminal_text`: each
# control character and each mark of the direction of a text is a visible escape, such as `\n`.
# `word` and `span` write each text with it, so a line end starts no line and ends no row.
#
# `marks` puts a `\` before each mark of markdown. A run of `_` with a letter or a digit on each
# side starts no emphasis, so `marks` keeps it as it is. `references` is `text::reference_text`:
# it puts a zero width space in each mention and in each reference to an issue of GitHub. So a
# link, an emphasis, a code span, a `@name`, or a `#12` of the text shows as text. `quoted` writes
# each text of a word that is no address.
#
# `address` is `text::bare_address`: a bare address that GitHub surely links stays as it is.
# `link_end` is `text::link_end`, where GitHub ends the link. `hidden` is `text::shows_no_text`,
# a character that `controls` escapes. Each one ends one of the `parts` of a word, and a part can
# be an address. The tag `<wbr>` is `text::ADDRESS_END`: it ends the link before the escape after
# the address. `span` is `text::code_span`: its fence is longer than each run of backticks in the
# text. `code` is `text::code_cell`, a `span` in a cell of a table. `fence` is the fence of
# `text::code_block`, so that no line of the text ends the block.
markdown_jq='def html: split("&") | join("&amp;") | split("<") | join("&lt;") | split(">") | join("&gt;");
  def marks: gsub("(?<m>[\\\\`*\\[\\]~]|(?<![[:alnum:]_])_+|_+(?![[:alnum:]_]))"; .m | explode | map(92, .) | implode);
  def hex: if . < 16 then "0123456789abcdef"[.:. + 1] else (. / 16 | floor | hex) + (. % 16 | hex) end;
  def hidden: . < 32 or (. > 126 and . < 160) or IN(1564, 8206, 8207, 8234, 8235, 8236, 8237, 8238, 8294, 8295, 8296, 8297);
  def controls: [explode[] | if . == 9 then "\\t" elif . == 10 then "\\n" elif . == 13 then "\\r"
      elif hidden then "\\u{\(hex)}" else [.] | implode end] | join("");
  def table: split("|") | join("\\|");
  def references: gsub("(?<r>(?<![A-Za-z0-9])@(?=[A-Za-z0-9])|#(?=[0-9])|(?<![A-Za-z0-9])[Gg][Hh]-(?=[0-9]))"; "\(.r)&#8203;");
  def quoted: marks | html | references;
  def link_end: . as $t | ([scan("[(]")] | length) as $open
    | def cut($end; $close): $t[$end - 1:$end] as $c
        | if $c == ")" and $close > $open then cut($end - 1; $close - 1)
          elif $c == ";" and ($t[:$end] | test("&[A-Za-z]+;$")) then null
          elif ($c | test("^[?!.,:*_~\\x27\";]$")) then cut($end - 1; $close)
          else $end end;
      cut(length; [scan("[)]")] | length);
  def address($before): (if test("^[(\"\\x27]") then 1 else 0 end) as $s | .[$s:] as $rest
    | (if test("^[!-~]*$") and (test("<") | not) then $rest | link_end else null end) as $e
    | if $e == null
        or ($rest[:$e] | test("^(https?://|www[.])[A-Za-z0-9]([A-Za-z0-9-]*[A-Za-z0-9])?([.][A-Za-z0-9]([A-Za-z0-9-]*[A-Za-z0-9])?)+([/?#:]|$)") | not)
        or ($s == 0 and ($before // "" | test("^[A-Za-z]$")))
        or (($rest | startswith("www.")) and (if $s == 0 then $before != " " else (startswith("(") | not) end))
      then null else [.[:$s], $rest[:$e], $rest[$e:]] end;
  def parts: reduce explode[] as $c ([[]]; .[-1] += [$c] | if $c | hidden then . + [[]] else . end)
    | map(if length > 0 and (.[-1] | hidden) then [.[:-1], .[-1:]] else [., []] end | map(implode));
  def word($first): reduce parts[] as [$t, $stop] ({out: "", plain: "", before: (if $first then null else " " end)};
      .before as $b | ($t | address($b)) as $a
      | if $a then .out += (.plain + $a[0] | controls | quoted) + $a[1]
            + ($a[2] | gsub("[*]"; "&ast;") | gsub("_"; "&lowbar;")) + (if $stop == "" then "" else "<wbr>" end)
          | .plain = $stop
        else .plain += $t + $stop end
      | .before = ($stop | controls | .[-1:]))
    | .out + (.plain | controls | quoted);
  def line: [scan("[^ ]+| +")] | to_entries
    | map(.key as $k | .value | if startswith(" ") then . else word($k == 0) end) | join("");
  def cell: line | table;
  def backticks($n): [range($n)] | map("`") | join("");
  def ticks: [scan("`+") | length] | max // 0;
  def span: controls | backticks(ticks + 1) as $f | (if startswith("`") or endswith("`") then " " else "" end) as $p
    | $f + $p + . + $p + $f;
  def code: span | table;
  def fence: backticks([ticks + 1, 3] | max);'

# md FUNCTION TEXT: TEXT through the function FUNCTION of markdown_jq, such as `cell` or `span`
md() { jq -rn --arg t "$2" "$markdown_jq \$t | $1"; }

# ---- the hosts ---------------------------------------------------------------------------------
# One function for each thing the script needs from a code host. `host <name> [args]` calls the
# set of the chosen host. Each set prints issues as [{number, title, body}].

github_repo() { gh repo view --json nameWithOwner | jq -r .nameWithOwner; }
github_open_issues() {
  gh issue list --repo "$repo" --label "$label" --state open --limit 1000 --json number,title,body
}
github_repo_labels() { gh label list --repo "$repo" --limit 1000 --json name | jq -r '.[].name'; }
github_create_label() {
  quietly gh label create "$1" --repo "$repo" --color d93f0b \
    --description "$label_description"
}
# prints the new issue's number. A script that sets $milestone opens the issue in it; this script
# sets none, and gh opens no issue when the milestone does not exist.
github_open_issue() {
  local url
  url=$(gh issue create --repo "$repo" --title "$1" --body-file "$2" --label "$label" ${milestone:+--milestone "$milestone"})
  echo "${url##*/}"
}
github_update_issue() { quietly gh issue edit "$1" --repo "$repo" --title "$2" --body-file "$3"; }
github_close_issue() { quietly gh issue close "$1" --repo "$repo" --comment "$2"; }

# GitLab: the REST API v4. The project is a number or a path with its slashes encoded.
gitlab_api() { # METHOD PATH [curl arguments...]
  local method=$1 path=$2 status body
  shift 2
  body=$(mktemp)
  status=$(curl -sS -o "$body" -w '%{http_code}' -X "$method" \
    -H "PRIVATE-TOKEN: ${GITLAB_TOKEN:-}" "$api/projects/$project$path" "$@")
  case "$status" in
    2*) cat "$body"; rm -f "$body" ;;
    *) echo "$script: GitLab answered HTTP $status for $method $path: $(head -c 300 "$body")" >&2
       rm -f "$body"; return 1 ;;
  esac
}
gitlab_repo() { printf '%s' "${CI_PROJECT_PATH:-$project}"; }
gitlab_open_issues() {
  gitlab_api GET "/issues?labels=$label&state=opened&per_page=100" \
    | jq '[.[] | {number: .iid, title: .title, body: .description}]'
}
gitlab_repo_labels() { gitlab_api GET "/labels?per_page=100" | jq -r '.[].name'; }
gitlab_create_label() {
  quietly gitlab_api POST "/labels" --data-urlencode "name=$1" --data-urlencode "color=#d93f0b" \
    --data-urlencode "description=$label_description"
}
gitlab_open_issue() {
  local answer number
  answer=$(gitlab_api POST "/issues" --data-urlencode "title=$1" --data-urlencode "description@$2" \
    --data-urlencode "labels=$label")
  number=$(jq -r '.iid // empty' <<<"$answer")
  # without a number the next run cannot find the issue again, so say so instead of printing null
  [ -n "$number" ] || die "GitLab opened no issue for $1: $(head -c 200 <<<"$answer")"
  printf '%s' "$number"
}
gitlab_update_issue() {
  quietly gitlab_api PUT "/issues/$1" --data-urlencode "title=$2" --data-urlencode "description@$3"
}
gitlab_close_issue() {
  quietly gitlab_api POST "/issues/$1/notes" --data-urlencode "body=$2"
  quietly gitlab_api PUT "/issues/$1" --data-urlencode "state_event=close"
}

host() { local what=$1; shift; "${host_kind}_$what" "$@"; }

# ---- arguments -------------------------------------------------------------------------------
patterns=()
repo="${GITHUB_REPOSITORY:-}"
default_label=strata-behind
label=$default_label
label_description="strata: a pack version that a newer version of the registry replaces"
dry=""
host_kind=""
impact=()
save=""
while [ $# -gt 0 ]; do
  # an option at the end of the line has no value, and set -u stops on $2 with no message of ours
  case "$1" in
    --repo|--host|--label|--save) [ $# -ge 2 ] || die "$1 needs a value" ;;
  esac
  case "$1" in
    --repo) repo=$2; shift 2 ;;
    --host) host_kind=$2; shift 2 ;;
    --label) label=$2; shift 2 ;;
    --dry-run) dry=1; shift ;;
    --no-impact) impact=(--no-impact); shift ;;
    --save) save=$2; shift 2 ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p}' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    --*) die "unknown option $1" ;;
    *) patterns+=("$1"); shift ;;
  esac
done
[ ${#patterns[@]} -gt 0 ] || die "usage: upstream-report.sh <record or pattern>... [--repo OWNER/REPO] [--host github|gitlab] [--label NAME] [--no-impact] [--save FILE] [--dry-run]"
# a run finds its issues by the label, and the host makes no label with an empty name
[ -n "${label//[[:space:]]/}" ] || die "the label is empty; give --label the name of a label, such as $default_label"

# The CI variables name the host when nothing else does.
if [ -z "$host_kind" ]; then
  if [ -n "${GITLAB_CI:-}${CI_PROJECT_ID:-}" ]; then host_kind=gitlab; else host_kind=github; fi
fi
case "$host_kind" in
  github|gitlab) ;;
  *) die "unknown host '$host_kind': github or gitlab" ;;
esac
if [ "$host_kind" = gitlab ]; then
  api=${CI_API_V4_URL:-https://gitlab.com/api/v4}
  project=${CI_PROJECT_ID:-}
  # a path such as group/sub/project addresses a project too, with its slashes encoded
  [ -n "$project" ] || project=$(printf '%s' "${repo:-}" | sed 's#/#%2F#g')
  [ -n "$dry" ] || [ -n "${GITLAB_TOKEN:-}" ] || die "set GITLAB_TOKEN: a job token cannot write issues"
fi

strata=${STRATA_BIN:-strata}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
now=$(date -u +%Y-%m-%dT%H:%M:%SZ)

# ---- the issues, and the previous run they keep ------------------------------------------------
echo "[]" > "$work/issues.json"
if [ -z "$dry" ]; then
  [ -n "$repo" ] || repo=$(host repo)
  [ -n "$repo" ] || die "could not determine the project; pass --repo"
  host open_issues > "$work/issues.json"
fi

# the second line of each issue of this script holds {generatedAt, pins} of its last update
jq '[.[] | (.body // "") | split("\n") | select((.[0] // "" | rtrimstr("\r") | startswith("<!-- strata-behind: ")))
      | (.[1] // "" | rtrimstr("\r")) | select(startswith("<!-- strata-behind-state: "))
      | ltrimstr("<!-- strata-behind-state: ") | rtrimstr(" -->") | (try fromjson catch empty)]' \
  "$work/issues.json" > "$work/states.json"
since=()
if jq -e 'length > 0' "$work/states.json" > /dev/null; then
  jq '{schema: "strata-behind/1", tool: {name: "strata", version: ""},
       generatedAt: ([.[].generatedAt] | min), records: [], pins: [.[].pins[]],
       summary: {pins: 0, behind: 0, floating: 0, errors: 0, arrived: 0}}' \
    "$work/states.json" > "$work/previous.json"
  since=(--since "$work/previous.json")
fi

# ---- the check -------------------------------------------------------------------------------
code=0
"$strata" behind --quiet --format json "${impact[@]+"${impact[@]}"}" "${since[@]+"${since[@]}"}" \
  "${patterns[@]}" > "$work/report.json" 2> "$work/report.err" || code=$?
# -s reads the file as an array: a jq older than 1.7 exits with 0 for `jq -e` on an empty file
if ! jq -es '.[0].schema == "strata-behind/1"' "$work/report.json" > /dev/null 2>&1; then
  cat "$work/report.err" >&2
  die "strata behind checked nothing (exit $code); no issue was touched"
fi
[ -z "$save" ] || cp "$work/report.json" "$save"

# marker_of PACK REGISTRY -> the first line of the issue of the pack. The pack name comes from the
# answer of Palette, so each `&`, `<`, and `>` is an entity, and a `-->` cannot end the comment.
marker_of() { printf '<!-- strata-behind: %s %s -->\n' "$(md html "$1")" "$(md html "$2")"; }

# issue_for PACK REGISTRY -> the lowest open issue number whose body starts with their marker
issue_for() {
  jq -r --arg m "$(marker_of "$1" "$2")" \
    '[.[] | select(((.body // "") | (split("\n")[0] // "") | rtrimstr("\r")) == $m) | .number] | min // empty' \
    "$work/issues.json"
}

label_ready=""
ensure_label() {
  [ -z "$label_ready" ] || return 0
  local labels
  labels=$(host repo_labels)
  grep -Fxq "$label" <<<"$labels" || host create_label "$label"
  label_ready=1
}

behind=0 current=0 errors=0
actions=()
# one group for each pack of a registry, on descriptor 3, so a host call that reads stdin cannot
# take them
while IFS= read -r group <&3; do
  name=$(jq -r .name <<<"$group")
  uid=$(jq -r .registryUid <<<"$group")
  registry=$(jq -r 'if .registry == "" then .registryUid else .registry end' <<<"$group")
  # the name of the registry comes from the answer of Palette
  registry_md=$(md line "$registry")
  # a code span: a backtick in the name cannot end the span
  name_md=$(md span "$name")
  what="$name in $registry"
  if jq -e '.pins | any(.error)' <<<"$group" > /dev/null && ! jq -e '.pins | any(.behind)' <<<"$group" > /dev/null; then
    errors=$((errors + 1))
    note "could not check $what: $(jq -r '[.pins[] | .error.message // empty] | first // "see strata behind"' <<<"$group")"
    continue
  fi
  if ! jq -e '.pins | any(.behind)' <<<"$group" > /dev/null; then
    current=$((current + 1))
    if [ -n "$dry" ]; then
      note "a run with no --dry-run closes the open issue for $what, if one is open"
      continue
    fi
    number=$(issue_for "$name" "$uid")
    [ -n "$number" ] || continue
    host close_issue "$number" "Each pin of $name_md in $registry_md is at the newest version it can move to (checked $now)."
    actions+=("closed #$number for $what")
    continue
  fi
  behind=$((behind + 1))
  jq -e '.pins | any(.error)' <<<"$group" > /dev/null && errors=$((errors + 1))
  newest=$(jq -r '[.pins[] | select(.behind) | .newer[0].version] | first' <<<"$group")
  pinned=$(jq -r '[.pins[] | select(.behind) | .version] | join(", ")' <<<"$group")
  title="strata behind: $name $pinned behind $newest in $registry"
  body="$work/body.md"
  {
    marker_of "$name" "$uid"
    # The pins hold texts of the answers. So the JSON writes each `<`, `>`, and `&` as an escape of
    # JSON. Then a text cannot end the comment, and the next run reads the same JSON.
    echo "<!-- strata-behind-state: $(jq -r --arg at "$(jq -r .generatedAt "$work/report.json")" \
      '{generatedAt: $at, pins: [.pins[] | del(.arrived)]} | tojson
        | split("<") | join("\\u003c") | split(">") | join("\\u003e") | split("&") | join("\\u0026")' <<<"$group") -->"
    echo "\`strata behind\` finds $name_md behind in $registry_md, checked $now."
    echo
    echo "| pinned | newer | bump | arrived | pinned by |"
    echo "|---|---|---|---|---|"
    # the lines under the bump of `strata behind`: PaletteRefusal::line, palette_lines, and
    # MinorSkip::line
    jq -r "$markdown_jq"' def and_list: if length < 3 then join(" and ") else (.[:-1] | join(", ")) + ", and " + .[-1] end;
      def refusal_line:
        if (.clusters // [] | length) > 0 then "\(.code) on \(if (.clusters | length) == 1 then "cluster" else "clusters" end) \(.clusters | and_list)"
        elif (.pack // "") == "" then "\(.code): \(.message)"
        else "\(.code) for pack \(.pack): \(.message)" end;
      def palette_lines:
        (.paletteValidation // empty
          | if .accepts then "palette accepts" else (.errors // [])[] | "palette refuses: \(refusal_line)" end),
        (.paletteValidationError // empty | "palette gave no answer: \(.)"),
        (.updateChecks.skippedMinor // empty
          | "\(.pack) \(.from) -> \(.to) skips a minor version: Kubernetes moves one minor version at each upgrade; move to \(.nextStep // "a version of \(.nextMinor)") first");
      def bump_cell:
        (["\(.to): \(.impact) \(.flags | join(" "))"] + [palette_lines]) | map(cell) | join("<br>");
      .pins[] | "| \(.version | code)\(if .floating then " (floating tag \(.tag | code))" else "" end) | \(
        if .behind then ([.newer[] | .version + ([(.state // empty), (.drops // [] | select(length > 0) | "drops \(join(" and "))"), (.listed // "" | select(. != "") | "listed \(.[0:10])")]
          | if length > 0 then " (\(join(", ")))" else "" end)] | join(", "))
          + (if .nextPatch then "; next patch \(.nextPatch)" else "" end) | cell
        elif .error then "not checked: \(.error.message)" | cell else "current" end) | \(
        if .bump then (.bump | bump_cell) else "-" end) | \(
        if .arrived == null then "-" elif (.arrived | length) == 0 then "none" else (.arrived | join(", ") | cell) end) | \(
        [.pinnedBy[] | "\(.path | code) (\(.subject | cell))"] | join("<br>")) |"' <<<"$group"
    echo
    if jq -e '.pins | any(.arrived != null)' <<<"$group" > /dev/null; then
      echo "**arrived** names the versions that arrived since the last update of this issue."
    else
      echo "No earlier issue holds this pack: this run is the first to find it behind."
    fi
  } > "$body"
  if [ -n "$dry" ]; then
    cat "$body"
    echo
    note "a run with no --dry-run opens or updates the issue for $what: $title"
    continue
  fi
  number=$(issue_for "$name" "$uid")
  if [ -n "$number" ]; then
    host update_issue "$number" "$title" "$body"
    actions+=("updated #$number for $what")
  else
    ensure_label
    number=$(host open_issue "$title" "$body")
    actions+=("opened #$number for $what")
  fi
done 3< <(jq -c '.pins | group_by([.name, .registryUid])[] | {name: .[0].name, registryUid: .[0].registryUid, registry: .[0].registry, pins: .}' "$work/report.json")

total=$((behind + current + errors))
case "$total" in 1) packs="1 pack" ;; *) packs="$total packs" ;; esac
line="$packs: $behind behind, $current current, $errors could not be checked"
for a in "${actions[@]+"${actions[@]}"}"; do
  line="$line; $a"
done
note "$line"
if [ "$errors" -gt 0 ]; then exit 2; fi
if [ "$behind" -gt 0 ]; then exit 1; fi
exit 0
