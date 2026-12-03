#!/usr/bin/env bash
# Post a strata comparison as one pull request comment and set a label from its impact.
#
#   scripts/ci/pr-comment.sh <A> <B> [--pr N] [--repo OWNER/REPO] [--host github|gitlab]
#                            [--label NAME] [--threshold LEVEL] [--repave] [--dry-run]
#
# A and B are refs strata understands: snapshot files, uids, or name@version. A ref that is not a
# file is snapshotted once, so both renderings read files and Palette is asked once. A cluster ref
# beside another ref is read one more time, for the profiles that `compare` holds.
#
# The comment starts with the marker <!-- strata -->. A later run finds the comment by that marker
# and updates it, so a pull request carries one strata comment that follows each push. The label
# (default repave) is added when summary.maxImpact is at or above the threshold (default repave)
# and removed otherwise. An empty label, or one of only spaces, stops the script with exit 2 before
# any call.
# --dry-run prints the comment and the change to the label, and calls no host.
#
# --repave asks Palette if the change repaves the cluster, as `strata compare --repave` does, and
# puts the answer in the comment. One ref must be a cluster, and the other a profile version that
# Palette holds. Strata decides this. For any other pair, strata refuses the question and says why
# on standard error, and the script continues with the table.
#
# For the levels may-repave and repave, the answer of Palette replaces the table. "repave" adds
# the label, and "no repave" removes it, also where the table says otherwise. A threshold below
# those levels still reads the table when Palette says "no repave". Without an answer, the table
# decides. The note on standard error says which one decided.
#
#   scripts/ci/pr-comment.sh --preflight FILE [--pr N] [--repo OWNER/REPO] [--host github|gitlab]
#                            [--dry-run]
#
# --preflight FILE posts the markdown report of `strata preflight`, such as the report.md of
# --out, in place of a comparison. It takes no ref, no label, and no threshold. The comment starts
# with the marker <!-- strata-preflight -->, so it is a comment of its own beside the comparison.
# A later run finds it by that marker and updates it. A missing or empty FILE is an error: the
# preflight wrote no report, and the comment of the last push stays as it is.
#
# Hosts: GitHub through `gh`, and GitLab through the REST API v4 with `curl`. --host picks one;
# without it, the CI variables do: GITLAB_CI or CI_PROJECT_ID means GitLab, else GitHub. On GitLab
# the merge request is CI_MERGE_REQUEST_IID, the project CI_PROJECT_ID or --repo, the API
# CI_API_V4_URL, and the token GITLAB_TOKEN: a job token cannot write notes.
#
# Needs strata (or STRATA_BIN), jq, and the host's tool: gh logged in, or curl and GITLAB_TOKEN.
# Every host call goes through `host`, so another code host is another set of the same functions.
set -euo pipefail

die() { echo "pr-comment: $*" >&2; exit 2; }
note() { echo "pr-comment: $*" >&2; }

# quietly COMMAND...: run a host call and keep what it prints to itself, unless it fails
quietly() {
  local out
  out=$("$@" 2>&1) || { printf '%s\n' "$out" >&2; return 1; }
}

# ---- the hosts ---------------------------------------------------------------------------------
# One function for each thing the script needs from a code host. `host <name> [args]` calls the
# set of the chosen host.

github_repo() { gh repo view --json nameWithOwner | jq -r .nameWithOwner; }
github_pr_number() { gh pr view --json number | jq -r .number; }
github_find_comment() {
  gh api "repos/$repo/issues/$pr/comments" --paginate \
    | jq -r --arg m "$marker" '.[] | select((.body // "") | startswith($m)) | .id' | sed -n 1p
}
github_post_comment() { gh pr comment "$pr" --repo "$repo" --body-file "$1"; }
github_update_comment() { gh api -X PATCH "repos/$repo/issues/comments/$1" -F "body=@$2" >/dev/null; }
github_labels() { gh pr view "$pr" --repo "$repo" --json labels | jq -r '.labels[].name'; }
github_repo_labels() { gh label list --repo "$repo" --limit 1000 --json name | jq -r '.[].name'; }
# gh adds labels by name and fails on a name the repository does not have yet
github_create_label() {
  quietly gh label create "$1" --repo "$repo" --color d93f0b \
    --description "strata: the maximum impact reached the threshold"
}
github_add_label() { gh pr edit "$pr" --repo "$repo" --add-label "$1"; }
github_remove_label() { gh pr edit "$pr" --repo "$repo" --remove-label "$1"; }

# GitLab: the REST API v4. The project is a number or a path with its slashes encoded.
gitlab_api() { # METHOD PATH [curl arguments...]
  local method=$1 path=$2 status body
  shift 2
  body=$(mktemp)
  status=$(curl -sS -o "$body" -w '%{http_code}' -X "$method" \
    -H "PRIVATE-TOKEN: ${GITLAB_TOKEN:-}" "$api/projects/$project$path" "$@")
  case "$status" in
    2*) cat "$body"; rm -f "$body" ;;
    *) echo "pr-comment: GitLab answered HTTP $status for $method $path: $(head -c 300 "$body")" >&2
       rm -f "$body"; return 1 ;;
  esac
}
gitlab_repo() { printf '%s' "${CI_PROJECT_PATH:-$project}"; }
gitlab_pr_number() { printf '%s' "${CI_MERGE_REQUEST_IID:-}"; }
gitlab_find_comment() {
  gitlab_api GET "/merge_requests/$pr/notes?per_page=100&sort=asc" \
    | jq -r --arg m "$marker" '.[] | select((.body // "") | startswith($m)) | .id' | sed -n 1p
}
gitlab_post_comment() {
  gitlab_api POST "/merge_requests/$pr/notes" --data-urlencode "body@$1" >/dev/null
}
gitlab_update_comment() {
  gitlab_api PUT "/merge_requests/$pr/notes/$1" --data-urlencode "body@$2" >/dev/null
}
gitlab_labels() { gitlab_api GET "/merge_requests/$pr" | jq -r '.labels[]'; }
gitlab_repo_labels() { gitlab_api GET "/labels?per_page=100" | jq -r '.[].name'; }
gitlab_create_label() {
  quietly gitlab_api POST "/labels" --data-urlencode "name=$1" --data-urlencode "color=#d93f0b" \
    --data-urlencode "description=strata: the maximum impact reached the threshold"
}
gitlab_add_label() {
  gitlab_api PUT "/merge_requests/$pr" --data-urlencode "add_labels=$1" >/dev/null
}
gitlab_remove_label() {
  gitlab_api PUT "/merge_requests/$pr" --data-urlencode "remove_labels=$1" >/dev/null
}

host() { local what=$1; shift; "${host_kind}_$what" "$@"; }

# ---- arguments -------------------------------------------------------------------------------
refs=()
pr=""
repo="${GITHUB_REPOSITORY:-}"
default_label=repave
label=$default_label
threshold="repave"
repave=""
dry=""
host_kind=""
preflight=""
marker="<!-- strata -->"
compare_only=""
while [ $# -gt 0 ]; do
  # an option at the end of the line has no value, and set -u stops on $2 with no message of ours
  case "$1" in
    --pr|--repo|--host|--label|--threshold|--preflight) [ $# -ge 2 ] || die "$1 needs a value" ;;
  esac
  case "$1" in
    --pr) pr=$2; shift 2 ;;
    --repo) repo=$2; shift 2 ;;
    --host) host_kind=$2; shift 2 ;;
    --label) label=$2; compare_only=1; shift 2 ;;
    --threshold) threshold=$2; compare_only=1; shift 2 ;;
    --repave) repave=1; compare_only=1; shift ;;
    --preflight) preflight=$2; marker="<!-- strata-preflight -->"; shift 2 ;;
    --dry-run) dry=1; shift ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p}' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    --*) die "unknown option $1" ;;
    *) refs+=("$1"); shift ;;
  esac
done
if [ -n "$preflight" ]; then
  [ ${#refs[@]} -eq 0 ] && [ -z "$compare_only" ] ||
    die "--preflight takes no ref, no --label, no --threshold, and no --repave"
else
  [ ${#refs[@]} -eq 2 ] || die "usage: pr-comment.sh <A> <B> [--pr N] [--repo OWNER/REPO] [--host github|gitlab] [--label NAME] [--threshold LEVEL] [--repave] [--dry-run]
       pr-comment.sh --preflight FILE [--pr N] [--repo OWNER/REPO] [--host github|gitlab] [--dry-run]"
fi
# the host makes no label with an empty name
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
  [ -n "$dry" ] || [ -n "${GITLAB_TOKEN:-}" ] || die "set GITLAB_TOKEN: a job token cannot write notes"
fi

# Impact levels in the order strata defines them; the label follows the threshold.
rank() {
  case "$1" in
    none) echo 0 ;; sync) echo 1 ;; in-place) echo 2 ;; cluster-wide) echo 3 ;;
    may-repave) echo 4 ;; repave) echo 5 ;;
    *) die "unknown impact level '$1'" ;;
  esac
}
threshold_rank=$(rank "$threshold")

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# resolve_target: the repository and the pull request, from the host when the flags do not name them
resolve_target() {
  [ -n "$repo" ] || repo=$(host repo)
  [ -n "$pr" ] || pr=$(host pr_number)
  [ -n "$repo" ] && [ -n "$pr" ] || die "could not determine the repository and pull request; pass --repo and --pr"
}

# publish_comment FILE: update the comment that carries the marker, or post FILE as a new one
publish_comment() {
  local existing
  existing=$(host find_comment)
  if [ -n "$existing" ]; then
    host update_comment "$existing" "$1"
    comment_note="comment $existing updated"
  else
    host post_comment "$1"
    comment_note="comment posted"
  fi
}

# ---- the preflight report --------------------------------------------------------------------
if [ -n "$preflight" ]; then
  [ -s "$preflight" ] || die "$preflight is missing or empty: strata preflight wrote no report"
  { echo "$marker"; cat "$preflight"; } > "$work/comment.md"
  if [ -n "$dry" ]; then
    cat "$work/comment.md"
    note "a run with no --dry-run posts the preflight comment, or updates the one that carries $marker"
    exit 0
  fi
  resolve_target
  publish_comment "$work/comment.md"
  note "$comment_note"
  exit 0
fi

# ---- the comparison --------------------------------------------------------------------------
strata=${STRATA_BIN:-strata}

# A live ref is fetched once; both renderings then read files. `compare` reads a live cluster ref
# beside the other side: with no profile, it holds only the profiles that the other side asks
# about. A record of the cluster holds what it holds. So the script records the other side first,
# and asks strata for the ref that `compare` reads for the cluster. That costs one more read of the
# cluster, and it asks Palette no question.
live_cluster() { [ ! -f "$1" ] && [[ $1 == cluster:* ]]; }
cluster=""
if live_cluster "${refs[0]}" && ! live_cluster "${refs[1]}"; then
  cluster=0
elif live_cluster "${refs[1]}" && ! live_cluster "${refs[0]}"; then
  cluster=1
fi
files=("" "")
for i in 0 1; do
  if [ "$i" = "$cluster" ]; then
    continue
  elif [ -f "${refs[$i]}" ]; then
    files[i]=${refs[$i]}
  else
    "$strata" snapshot "${refs[$i]}" -o "$work/ref$i.json" || exit 2
    files[i]=$work/ref$i.json
  fi
done
if [ -n "$cluster" ]; then
  "$strata" compare "${files[1 - cluster]}" "${refs[$cluster]}" --format json > "$work/side.json" \
    || [ "$?" -le 1 ] || exit 2
  side=$(jq -r '.b.ref // empty' "$work/side.json") || exit 2
  [ -n "$side" ] || die "strata named no ref for ${refs[$cluster]}"
  "$strata" snapshot "$side" -o "$work/ref$cluster.json" || exit 2
  files[cluster]=$work/ref$cluster.json
fi

# Exit 1 is a difference, which is the normal case; 2 means strata could not answer.
compare() { # FORMAT OUTPUT [OPTION...]
  local format=$1 out=$2 code=0
  shift 2
  "$strata" compare "${files[0]}" "${files[1]}" --format "$format" "$@" > "$out" || code=$?
  [ "$code" -le 1 ] || return 2
}

# Strata decides which pair --repave applies to, and says why on standard error when it refuses
# the pair. The same holds for a request to Palette that fails. In both cases the table decides.
# The markdown goes first: with --format json, strata writes its error as JSON.
asked=""
if [ -n "$repave" ]; then
  if compare markdown "$work/report.md" --repave; then
    compare json "$work/report.json" --repave
    asked=1
  else
    note "--repave got no answer, so the table decides"
  fi
fi
if [ -z "$asked" ]; then
  compare json "$work/report.json"
  compare markdown "$work/report.md"
fi
{ echo "$marker"; cat "$work/report.md"; } > "$work/comment.md"

max=$(jq -r .summary.maxImpact "$work/report.json")
if [ "$(rank "$max")" -ge "$threshold_rank" ]; then want_label=1; else want_label=0; fi

# Which one decided the label, for the note: said only when --repave asked for the answer.
says=""
if [ -n "$repave" ]; then
  says="the table decides"
  answer=$(jq -r 'if .paletteRepave then (.paletteRepave.required | tostring) else "" end' "$work/report.json")
  case "$answer" in
    true) want_label=1; says="Palette says repave" ;;
    false)
      # "no repave" settles the levels from may-repave up; a lower threshold asks about another level
      if [ "$threshold_rank" -ge "$(rank may-repave)" ]; then
        want_label=0; says="Palette says no repave"
      else
        says="Palette says no repave, and the table decides below may-repave"
      fi ;;
  esac
fi
says_note=${says:+; label $label: $says}

if [ -n "$dry" ]; then
  cat "$work/comment.md"
  if [ "$want_label" = 1 ]; then
    note "max impact: $max$says_note; a run with no --dry-run adds label $label"
  else
    note "max impact: $max$says_note; a run with no --dry-run removes label $label, if the pull request has it"
  fi
  exit 0
fi

# ---- the host --------------------------------------------------------------------------------
resolve_target
publish_comment "$work/comment.md"

# Read the listings into variables first: grep -q exits early. Under pipefail, the broken pipe of
# the writer then reads as "no such label".
pr_labels=$(host labels)
if grep -Fxq "$label" <<<"$pr_labels"; then have_label=1; else have_label=0; fi
if [ "$want_label" = 1 ] && [ "$have_label" = 0 ]; then
  repo_labels=$(host repo_labels)
  grep -Fxq "$label" <<<"$repo_labels" || host create_label "$label"
  host add_label "$label"
  label_note="label $label added"
elif [ "$want_label" = 0 ] && [ "$have_label" = 1 ]; then
  host remove_label "$label"
  label_note="label $label removed"
else
  label_note="label $label unchanged"
fi
note "max impact: $max$says_note; $comment_note; $label_note"
