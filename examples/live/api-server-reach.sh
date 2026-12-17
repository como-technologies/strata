#!/usr/bin/env bash
# The API server of a cluster behind an internal load balancer (#1117): does Palette build such a
# cluster? `api-endpoint-reach` and `azure-private-api-server` failed the entity before the build.
# Each case creates one cluster through the API, from the clean body of its engine with one fault.
# It watches the build, deletes the cluster, and reads the inventory of the cloud. The checks of the
# build record what they see, and expect no result: the two rules follow the result after the run.
#
#   examples/live/api-server-reach.sh BODIES
#
# BODIES is a directory with the body of a create for each engine: aws-clean.json, eks-clean.json,
# and aks-clean.json, as validate-route.sh reads them. A case whose body is not there is skipped,
# and steps.log names it. The cases, one for each engine:
#   aws-internal-lb  an AWS cluster with controlPlaneLoadBalancer internal
#   eks-internal-lb  an EKS cluster with controlPlaneLoadBalancer internal
#   aks-internal-lb  an AKS cluster with an internal load balancer for the API server
#
# Each case creates a cluster, and the cloud bills the cluster until its delete. The watch of a case
# stops after REACH_LIMIT seconds, 3600 by default. Then the case deletes the cluster, and waits up
# to forty minutes for the delete. The AKS case needs a cloud account of Azure, which the lab does
# not have. Needs the key as verify.sh needs it, the cloud accounts that the bodies name, and the
# aws tool for the inventory. Results go under runs/<UTC time>/api-server-reach/, or OUT. Exit 0
# only when no check fails.
set -uo pipefail
script=api-server-reach
. "$(cd "$(dirname "$0")" && pwd)/lib.sh"
[ -x "$strata" ] || die "no strata binary at $strata"
case "${1:-}" in
  -h | --help) usage; exit 0 ;;
  "") usage >&2; exit 2 ;;
esac
bodies=$(cd "$1" 2> /dev/null && pwd) || die "no directory $1"
limit=${REACH_LIMIT:-3600}

run=${OUT:-$live/runs/$(date -u +%Y%m%dT%H%M%SZ)/api-server-reach}
mkdir -p "$run" && cd "$run" || exit 2

summary() {
  write_summary "the API server behind an internal load balancer" ": bodies from $(md span "$bodies")."
}
trap summary EXIT

# state_of UID: the state of the cluster UID in Palette, or `absent` when Palette has no document
state_of() {
  local doc
  doc=$("$live/api.sh" get "/v1/spectroclusters/$1" 2> /dev/null) || { echo absent; return; }
  jq -r '.status.state // "absent"' <<<"$doc"
}

# watch_build UID: watch the build of the cluster UID until it is Running or a stuck state, or until
# the limit. The report of the watch goes to DIR. Print the state that Palette gives after the
# watch, and exit 0 when it is Running.
watch_build() {
  local uid=$1 dir=$2 state
  "$strata" preflight "cluster:$uid" --watch --every 30 --limit "$limit" --out "$dir" --world --quiet --no-color > /dev/null
  state=$(state_of "$uid")
  echo "the state of cluster $uid after the watch: $state"
  [ "$state" = Running ]
}

# delete_and_wait UID: delete the cluster UID, and wait up to forty minutes until the document is
# gone or reports Deleted. Print each state on the way.
delete_and_wait() {
  local uid=$1 state last=""
  "$live/api.sh" delete-cluster "$uid" || return 2
  for _ in $(seq 1 80); do
    state=$(state_of "$uid")
    [ "$state" = "$last" ] || { echo "$(date -u +%TZ) $state"; last=$state; }
    case "$state" in absent | Deleted) return 0 ;; esac
    sleep 30
  done
  return 1
}

# reach CASE ENGINE RULE EDIT: the fault of CASE is the jq program EDIT over the clean body of
# ENGINE. The case asks RULE about the body, creates the cluster, watches it, deletes it, and reads
# the inventory of the cloud.
reach() {
  local id=$1 engine=$2 rule=$3 edit=$4 clean=$bodies/$2-clean.json body uid name region
  [ -f "$clean" ] || { echo "skipped $id: no $clean" | tee -a steps.log; return; }
  name="strata-reach-$engine"
  body=$id.json
  command jq --arg n "$name" ".metadata.name = \$n | $edit" "$clean" > "$body" || die "the edit of $id failed on $clean"
  check "$id-rule" ? "#1117: what $rule answers for the body of $id, before the build" -- \
    "$strata" preflight "$body" --cloud "$engine" --rule "$rule" --json --quiet --no-color
  check "$id-create" ? "#1117: Palette takes the create of $id" -- \
    "$live/api.sh" post "/v1/spectroclusters/$engine" "$(cat "$body")"
  uid=$(jq -r '.uid // empty' "$id-create.out" 2> /dev/null)
  [ -n "$uid" ] || { echo "skipped the build of $id: the create gave no uid" | tee -a steps.log; return; }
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
}

echo "== the API server behind an internal load balancer (#1117)" | tee -a steps.log
reach aws-internal-lb aws api-endpoint-reach '.spec.cloudConfig.controlPlaneLoadBalancer = "internal"'
reach eks-internal-lb eks api-endpoint-reach '.spec.cloudConfig.controlPlaneLoadBalancer = "internal"'
reach aks-internal-lb aks azure-private-api-server '.spec.cloudConfig.infraLBConfig = {apiServerLB: {type: "Internal"}}'

echo "api-server-reach: $failures check(s) failed; results in $run"
[ "$failures" = 0 ]
