#!/usr/bin/env bash
# Report the records a scheduled `strata verify` finds drifted, unverified, or cannot check, as
# issues.
#
#   scripts/ci/verify-report.sh <record or pattern>... [--repo OWNER/REPO] [--host github|gitlab]
#                               [--label NAME] [--allow-no-digest] [--who] [--dry-run]
#
# Runs `strata verify --summary --format json` over the records; strata expands a quoted pattern
# such as 'releases/**/*.json'. Each record that did not verify is checked again on its own for its
# markdown report, and that check decides.
#
# An unverified record holds a pack with no upstream digest, which --allow-no-digest accepts. A
# record that drifted, is unverified, or could not be checked has one open issue labeled NAME
# (default strata-drift). An empty label, or one of only spaces, stops the script with exit 2
# before any call. The marker <!-- strata-verify: <path> --> on the first line of its body finds
# it. The first run that finds the record opens the issue, and each later run updates it
# with the latest report. The first run where the record verifies again closes it with a comment.
#
# The script leaves the issue of each other record as it is. --dry-run prints each issue body and
# the change to each issue, and calls no host.
#
# --who adds to the issue who changed a record that drifted, and when. `strata verify --who` reads
# the audit log of Palette, and the issue body lists each write since the record. When the key
# cannot read the log, the issue body keeps the verdict and says `who: not read: <the error>`.
#
# Exit 0 when every record verified, 1 when any drifted or is unverified, 2 when any could not be
# checked or verify checked nothing; the issues are handled first, so a scheduled job shows the
# state too. A host call that fails stops the script with a nonzero status and what the host said.
# GitHub lists a new or closed issue a few seconds later, so two runs that close together can open
# a second issue for one record: schedule runs minutes apart.
#
# Hosts: GitHub through `gh`, and GitLab through the REST API v4 with `curl`. --host picks one;
# without it, the CI variables do: GITLAB_CI or CI_PROJECT_ID means GitLab, else GitHub. On GitLab
# the project is CI_PROJECT_ID or --repo, the API CI_API_V4_URL, and the token GITLAB_TOKEN: a job
# token cannot write issues.
#
# Needs strata (or STRATA_BIN), jq, and the host's tool: gh logged in, or curl and GITLAB_TOKEN.
# Every host call goes through `host`, so another code host is another set of the same functions.
set -euo pipefail

script=verify-report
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
default_label=strata-drift
label=$default_label
label_description="strata: a record that drifted or could not be checked"
dry=""
host_kind=""
allow=()
who=()
while [ $# -gt 0 ]; do
  # an option at the end of the line has no value, and set -u stops on $2 with no message of ours
  case "$1" in
    --repo|--host|--label) [ $# -ge 2 ] || die "$1 needs a value" ;;
  esac
  case "$1" in
    --repo) repo=$2; shift 2 ;;
    --host) host_kind=$2; shift 2 ;;
    --label) label=$2; shift 2 ;;
    --dry-run) dry=1; shift ;;
    --allow-no-digest) allow=(--allow-no-digest); shift ;;
    --who) who=(--who); shift ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p}' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    --*) die "unknown option $1" ;;
    *) patterns+=("$1"); shift ;;
  esac
done
[ ${#patterns[@]} -gt 0 ] || die "usage: verify-report.sh <record or pattern>... [--repo OWNER/REPO] [--host github|gitlab] [--label NAME] [--allow-no-digest] [--who] [--dry-run]"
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

# ---- the check -------------------------------------------------------------------------------
code=0
"$strata" verify --summary --quiet --format json "${allow[@]+"${allow[@]}"}" "${patterns[@]}" > "$work/summary.json" 2> "$work/summary.err" || code=$?
# -s reads the file as an array: a jq older than 1.7 exits with 0 for `jq -e` on an empty file
if ! jq -es '.[0].schema == "strata-verify-summary/1"' "$work/summary.json" > /dev/null 2>&1; then
  cat "$work/summary.err" >&2
  die "strata verify checked nothing (exit $code); no issue was touched"
fi

if [ -z "$dry" ]; then
  [ -n "$repo" ] || repo=$(host repo)
  [ -n "$repo" ] || die "could not determine the project; pass --repo"
  host open_issues > "$work/issues.json"
fi

# marker_of PATH -> the first line of the issue of the record at PATH. The path has each `&`, `<`,
# and `>` as an entity, so a `-->` in it cannot end the comment.
marker_of() { printf '<!-- strata-verify: %s -->\n' "$(md html "$1")"; }

# issue_for PATH -> the lowest open issue number whose body starts with PATH's marker
issue_for() {
  jq -r --arg m "$(marker_of "$1")" \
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

unchanged=0 drifted=0 unverified=0 errors=0
actions=()
# the records come on descriptor 3, so a host call that reads stdin cannot take them
while IFS= read -r record <&3; do
  path=$(jq -r .path <<<"$record")
  status=$(jq -r .status <<<"$record")
  # the words of the heading of compare, which name a record of many profiles by their count
  subject=$(jq -r 'if (.subject // "") == "" then .path else .subject end' <<<"$record")
  body="$work/body.md"
  # the path is a code span: a backtick in it cannot end the span
  verify_md=$(md span "strata verify $path")
  if [ "$status" != unchanged ]; then
    rc=0
    # --who only here: it reads the audit log, and only a record that did not verify has an issue
    "$strata" verify "$path" --quiet --format markdown "${allow[@]+"${allow[@]}"}" "${who[@]+"${who[@]}"}" > "$work/report.md" 2> "$work/report.err" || rc=$?
    # exit 1 is drift or unverified; the summary says which, unless the second check disagrees
    case "$rc" in
      0) status=unchanged ;;
      1) [ "$status" = unverified ] || status=drifted ;;
      *) status=error ;;
    esac
  fi
  case "$status" in
    unchanged)
      unchanged=$((unchanged + 1))
      recorded=$(jq -r '.recordedAt // ""' <<<"$record")
      if [ -n "$dry" ]; then
        note "a run with no --dry-run closes the open issue for $path, if one is open"
        continue
      fi
      number=$(issue_for "$path")
      [ -n "$number" ] || continue
      # the subject and the time come from the record
      host close_issue "$number" "$(md span "$path") verifies again: $(md line "$subject") is unchanged since $(md line "$recorded") (checked $now)."
      actions+=("closed #$number for $path")
      continue
      ;;
    drifted)
      drifted=$((drifted + 1))
      title="strata verify: $subject drifted ($path)"
      {
        marker_of "$path"
        echo "$verify_md reports drift, checked $now."
        echo
        cat "$work/report.md"
      } > "$body"
      ;;
    unverified)
      unverified=$((unverified + 1))
      title="strata verify: $subject cannot be verified ($path)"
      {
        marker_of "$path"
        echo "$verify_md cannot verify the record, checked $now: a pack has no upstream digest, so a change of its archive does not show. \`--allow-no-digest\` accepts it."
        echo
        cat "$work/report.md"
      } > "$body"
      ;;
    *)
      errors=$((errors + 1))
      title="strata verify: $path could not be checked"
      # the error and the output of strata can quote the body of an answer
      fence=$(jq -Rrs "$markdown_jq fence" "$work/report.err")
      {
        marker_of "$path"
        echo "$verify_md could not check the record, checked $now: $(jq -r "$markdown_jq"' if .error then "\(.error.kind): \(.error.message)" | line else "see the output below" end' <<<"$record")"
        echo
        echo "$fence"
        cat "$work/report.err"
        # the last line gets its line break, or the fence joins it
        [ -z "$(tail -c 1 "$work/report.err")" ] || echo
        echo "$fence"
      } > "$body"
      ;;
  esac
  if [ -n "$dry" ]; then
    cat "$body"
    echo
    note "a run with no --dry-run opens or updates the issue for $path: $title"
    continue
  fi
  number=$(issue_for "$path")
  if [ -n "$number" ]; then
    host update_issue "$number" "$title" "$body"
    actions+=("updated #$number for $path")
  else
    ensure_label
    number=$(host open_issue "$title" "$body")
    actions+=("opened #$number for $path")
  fi
done 3< <(jq -c '.records[]' "$work/summary.json")

total=$((unchanged + drifted + unverified + errors))
case "$total" in 1) records="1 record" ;; *) records="$total records" ;; esac
line="$records: $unchanged unchanged, $drifted drifted"
[ "$unverified" -eq 0 ] || line="$line, $unverified unverified"
line="$line, $errors could not be checked"
for a in "${actions[@]+"${actions[@]}"}"; do
  line="$line; $a"
done
note "$line"
if [ "$errors" -gt 0 ]; then exit 2; fi
if [ "$drifted" -gt 0 ] || [ "$unverified" -gt 0 ]; then exit 1; fi
exit 0
