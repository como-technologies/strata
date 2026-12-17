#!/usr/bin/env bash
# The API server of a cluster behind an internal load balancer (#1117): does Palette build such a
# cluster? `api-endpoint-reach` and `azure-private-api-server` failed the entity before the build.
# A run makes the case of one engine. The case creates one cluster through the API, from the clean
# body of the engine with one fault. It watches the build, deletes the cluster, and reads the
# inventory of the cloud. The checks of the build record what they see, and expect no result: the
# two rules follow the result after the run.
#
#   examples/live/api-server-reach.sh ENGINE BODIES
#
# ENGINE is aws, eks, or aks. The lab builds the profiles of one cloud at a time, so each engine
# needs its own run, with `just live-down` between two runs. BODIES is a directory with the body
# of a create of ENGINE, ENGINE-clean.json, as validate-route.sh reads it. The case of each engine:
#   aws  aws-internal-lb  an AWS cluster with controlPlaneLoadBalancer internal
#   eks  eks-internal-lb  an EKS cluster with controlPlaneLoadBalancer internal
#   aks  aks-internal-lb  an AKS cluster with apiServerAccessProfile.enablePrivateCluster true
#
# The AKS build reads apiServerAccessProfile.enablePrivateCluster for a private API server. Only
# the build of Azure reads infraLBConfig.apiServerLB. The code of Palette shows it; no live run
# shows it yet.
#
# The case creates a cluster, and the cloud bills the cluster until its delete. The watch stops
# after REACH_LIMIT seconds, 3600 by default. Then the case deletes the cluster, and waits up to
# forty minutes for the delete. The AKS case needs a cloud account of Azure, which the lab does
# not have. Needs the key as verify.sh needs it, the cloud account that the body names, and the
# aws tool for the inventory. Results go under runs/<UTC time>/api-server-reach/, or OUT. Exit 0
# only when no check fails, and 2 when ENGINE or its body is not there.
set -uo pipefail
script=api-server-reach
. "$(cd "$(dirname "$0")" && pwd)/lib.sh"
[ -x "$strata" ] || die "no strata binary at $strata"
case "${1:-}" in
  -h | --help) usage; exit 0 ;;
  aws | eks) rule=api-endpoint-reach edit='.spec.cloudConfig.controlPlaneLoadBalancer = "internal"' ;;
  aks) rule=azure-private-api-server edit='.spec.cloudConfig.apiServerAccessProfile.enablePrivateCluster = true' ;;
  *) usage >&2; exit 2 ;;
esac
[ $# = 2 ] || { usage >&2; exit 2; }
engine=$1
id=$engine-internal-lb
bodies=$(cd "$2" 2> /dev/null && pwd) || die "no directory $2"
clean=$bodies/$engine-clean.json
[ -f "$clean" ] || die "no body of $engine: $clean"
limit=${REACH_LIMIT:-3600}

run=${OUT:-$live/runs/$(date -u +%Y%m%dT%H%M%SZ)/api-server-reach}
mkdir -p "$run" && cd "$run" || exit 2

summary() {
  write_summary "the API server behind an internal load balancer" \
    ": the engine $(md span "$engine"), with the body $(md span "$clean")."
}
trap summary EXIT

# watch_build UID: watch the build of the cluster UID until it is Running or a stuck state, or until
# the limit. The report of the watch goes to DIR. Print the state that Palette gives after the
# watch, and exit 0 when it is Running.
watch_build() {
  local uid=$1 dir=$2 state
  "$strata" preflight "cluster:$uid" --watch --every 30 --limit "$limit" --out "$dir" --world --quiet --no-color > /dev/null
  state=$(cluster_state "$uid")
  echo "the state of cluster $uid after the watch: $state"
  [ "$state" = Running ]
}

# delete_and_wait UID: delete the cluster UID, and wait for the end of the delete
delete_and_wait() {
  "$live/api.sh" delete-cluster "$1" || return 2
  wait_cluster_gone "$1"
}

echo "== the API server behind an internal load balancer (#1117): $id" | tee -a steps.log
name="strata-reach-$engine"
body=$id.json
command jq --arg n "$name" ".metadata.name = \$n | $edit" "$clean" > "$body" || die "the edit of $id failed on $clean"
check "$id-rule" ? "#1117: what $rule answers for the body of $id, before the build" -- \
  "$strata" preflight "$body" --cloud "$engine" --rule "$rule" --json --quiet --no-color
check "$id-create" ? "#1117: Palette takes the create of $id" -- \
  "$live/api.sh" post "/v1/spectroclusters/$engine" "$(cat "$body")"
uid=$(jq -r '.uid // empty' "$id-create.out" 2> /dev/null)
if [ -z "$uid" ]; then
  echo "skipped the build of $id: the create gave no uid" | tee -a steps.log
else
  echo "$id: cluster $name is $uid" | tee -a steps.log
  check "$id-running" ? "#1117: the build of $id reaches Running: 0 is Running, 1 is another state after the watch" -- \
    watch_build "$uid" "watch-$id"
  check "$id-deleted" 0 "the delete of the cluster of $id ends within forty minutes" -- delete_and_wait "$uid"
  case "$engine" in
    aws | eks)
      region=$(jq -r '.spec.cloudConfig.region // empty' "$body")
      check "$id-inventory" 0 "the inventory of $name in AWS is 0 on every line" -- "$live/aws-inventory.sh" "$name" "$region"
      ;;
    *) echo "no inventory of $id: the lab has no inventory of $engine" | tee -a steps.log ;;
  esac
fi

echo "api-server-reach: $failures check(s) failed; results in $run"
[ "$failures" = 0 ]
