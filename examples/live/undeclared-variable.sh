#!/usr/bin/env bash
# The undeclared variable test (#970): what Palette does with a manifest that names a profile
# variable that its profile does not declare. The glue of a profile of wilma named such a variable
# in a live window of #701.
#
#   examples/live/undeclared-variable.sh
#
#   1  two add-on profiles, each with one manifest layer of two ConfigMaps. In the profile second,
#      the ConfigMap of the second document names the variable strata_undeclared. In the profile
#      first, the ConfigMap of the first document names it. No profile declares the variable. What
#      Palette answers to the create of each profile
#   2  the profile second, when Palette makes it: what Palette answers when cluster A runs it, what
#      each ConfigMap holds in cluster A, and the condition of the layer. Then it leaves cluster A
#   3  the same for the profile first
#   4  the cleanup: kubectl deletes each ConfigMap of the run that stays, and Palette deletes each
#      profile
#
# What varies: the document of the manifest that names the variable. What holds: the variable, which
# no profile declares, cluster A, and the baseline that the run starts from and returns to (lib.sh).
# A check with `?` records what Palette does, and judges nothing.
#
# The run makes its profiles through the API, and deletes them at its end. No module of OpenTofu
# holds them. A check of the profiles of the modules does not read them, such as the check that each
# profile declares each variable that it names.
#
# The cleanup runs at the end of each run, also after a failed check or a signal. It removes only
# what the run makes. Needs the live example at its baseline with cluster A (just live-up), the
# strata release binary, jq, kubectl, and the key of verify.sh. The kubeconfig lives in a temporary
# file and is never saved. Results go under runs/<UTC time>/undeclared-variable/, or OUT. Exit 0
# only when no check fails.
set -uo pipefail
script=undeclared-variable
from=1
. "$(cd "$(dirname "$0")" && pwd)/lib.sh"
[ $# = 0 ] || { usage; exit 2; }
[ -x "$strata" ] || die "no strata binary at $strata"
command -v kubectl > /dev/null || die "kubectl is needed to read the ConfigMaps inside the cluster"

variable=strata_undeclared
prefix=strata-live-undeclared

run=${OUT:-$live/runs/$(date -u +%Y%m%dT%H%M%SZ)/undeclared-variable}
mkdir -p "$run" && cd "$run" || exit 2
export STRATA_QUIET=1

load_outputs
C=$(out cluster_uid) P=$(out project_uid)
[ -n "$C" ] || die "no cluster A; run just live-up"
export PALETTE_PROJECT_UID=$P
# made_first and made_second: the uid of each profile, after Palette makes it. attached: the uid of
# the profile that cluster A runs.
made_first="" made_second="" attached=""

# config_name WHERE DOC: the name of the ConfigMap of the document DOC of the profile WHERE
config_name() { echo "$prefix-$1-$2"; }
# manifest WHERE: the manifest of the profile WHERE. It has two ConfigMaps. The ConfigMap of the
# document WHERE names the variable, and the other one holds a plain value.
manifest() {
  local doc value
  for doc in first second; do
    value=plain
    [ "$doc" != "$1" ] || value="{{.spectro.var.$variable}}"
    [ "$doc" = first ] || echo "---"
    printf 'apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: %s\n  namespace: default\ndata:\n  value: "%s"\n' \
      "$(config_name "$1" "$doc")" "$value"
  done
}
# made WHERE: the uid of the profile WHERE, or nothing when Palette made none
made() { local uid="made_$1"; echo "${!uid}"; }
# make_profile WHERE: ask Palette to create and publish the profile WHERE. A profile of the name from
# an earlier run goes first. The output is the uid of the profile, or the request and the answer of
# the refusal.
make_profile() {
  local name="$prefix-$1" uid
  manifest "$1" > "$1.yaml" || return 1
  "$live/api.sh" delete-named "$name" > /dev/null || return 1
  if uid=$("$live/api.sh" manifest-profile "$name" "$name" "$1.yaml" 2> "$1-refusal.txt") && [ -n "$uid" ]; then
    printf -v "made_$1" %s "$uid"
    echo "made $uid"
    return 0
  fi
  sed -n 's/^api\.sh: //p' "$1-refusal.txt"
  return 1
}
# attach_profile WHERE: cluster A runs the profile WHERE, and is Running
attach_profile() {
  "$live/api.sh" attach "$C" "$(made "$1")" || return 1
  attached=$(made "$1")
  wait_running "$C"
}
# detach_profile: the profile that cluster A runs leaves it, and the cluster is Running
detach_profile() { "$live/api.sh" detach "$C" "$attached" && attached= && wait_running "$C"; }
# configs_of WHERE: the value of each ConfigMap of the profile WHERE in cluster A, or absent. Exit 0
# when both are there.
configs_of() {
  local doc value rc=0
  for doc in first second; do
    if value=$(kj get configmap "$(config_name "$1" "$doc")" -n default -o jsonpath='{.data.value}' 2> /dev/null); then
      echo "the ConfigMap of the $doc document: \"$value\""
    else
      echo "the ConfigMap of the $doc document: absent"
      rc=1
    fi
  done
  return "$rc"
}
# cluster_gets WHERE: what cluster A gets of the profile WHERE within 20 minutes: each ConfigMap,
# and the condition of the layer. Exit 0 when both ConfigMaps are there.
cluster_gets() {
  local rc=0
  poll 240 configs_of "$1" > /dev/null || rc=1
  configs_of "$1"
  echo "the layer: $(pack_status "$C" "$(made "$1")")"
  return "$rc"
}
# configs_gone: no ConfigMap of the run is in cluster A
configs_gone() {
  local where doc
  for where in first second; do
    for doc in first second; do
      ! kj get configmap "$(config_name "$where" "$doc")" -n default > /dev/null 2>&1 || return 1
    done
  done
}
# delete_configs: delete each ConfigMap of the run from cluster A. A ConfigMap that is gone is no error.
delete_configs() {
  local where doc
  for where in first second; do
    for doc in first second; do
      kc delete configmap "$(config_name "$where" "$doc")" -n default --ignore-not-found || return 1
    done
  done
}
# delete_profiles: Palette deletes each version of each profile name of the run
delete_profiles() { "$live/api.sh" delete-named "$prefix-first" "$prefix-second"; }
# profiles_gone: no version of a profile name of the run is in the project
profiles_gone() { no_profile_named "$prefix-first" && no_profile_named "$prefix-second"; }

summary() {
  write_summary "undeclared variable test" ", cluster $(md span "$C"), the variable $(md span "$variable")," \
    "which no profile declares."
}
# cleanup: remove what the run made, whatever stage it reached. A profile goes only after it leaves
# cluster A.
cleanup() {
  if [ -n "$attached" ]; then
    "$live/api.sh" detach "$C" "$attached" >> steps.log 2>&1 && attached=
    # a subshell, because wait_running stops the script when the cluster does not get there
    (wait_running "$C") >> steps.log 2>&1
  fi
  delete_configs >> steps.log 2>&1
  [ -n "$attached" ] || delete_profiles >> steps.log 2>&1
  summary
}
trap cleanup EXIT

if stage 1 "the create of each profile"; then
  require_baseline
  check create-second ? "#970: what Palette answers to the create of a profile whose manifest names $variable in its second document" -- \
    make_profile second
  check create-first ? "#970: what Palette answers to the create of a profile whose manifest names $variable in its first document" -- \
    make_profile first
fi

if stage 2 "the profile second on cluster A" && [ -n "$made_second" ]; then
  check attach-second ? "#970: what Palette answers when cluster A runs the profile second" -- attach_profile second
  if [ -n "$attached" ]; then
    check gets-second ? "#970: what each ConfigMap of the profile second holds in cluster A, and the condition of its layer" -- \
      cluster_gets second
    check detach-second 0 "the profile second leaves cluster A" -- detach_profile
  fi
fi

if stage 3 "the profile first on cluster A" && [ -n "$made_first" ]; then
  check attach-first ? "#970: what Palette answers when cluster A runs the profile first" -- attach_profile first
  if [ -n "$attached" ]; then
    check gets-first ? "#970: what each ConfigMap of the profile first holds in cluster A, and the condition of its layer" -- \
      cluster_gets first
    check detach-first 0 "the profile first leaves cluster A" -- detach_profile
  fi
fi

if stage 4 "the cleanup"; then
  check configs-delete 0 "kubectl deletes each ConfigMap of the run that stays in cluster A" -- delete_configs
  check configs-gone 0 "no ConfigMap of the run is in cluster A" -- configs_gone
  check profile-delete 0 "Palette deletes each profile of the run" -- delete_profiles
  check clean 0 "no version of a profile name of the run is in the project" -- profiles_gone
  check baseline 0 'the example is at its baseline' -- "$live/baseline.sh"
fi

echo
echo "$script: $(grep -c '^PASS' steps.log) passed, $failures failed; results in $run"
[ "$failures" = 0 ]
