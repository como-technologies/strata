# The functions that the scripts of examples/live/ and deploy/ share: `die`, `usage`, `pages`,
# `aws_text`, `var`, `var_or_default`, and `prefixed_name`. Source it after you set `script` to the
# name of the script. It runs nothing and checks nothing, so a script that does not run strata can
# source it alone. lib.sh adds a check for a stale binary, which such a script does not need. The
# scripts of scripts/ci/ stand alone, so they do not source it.

# die MESSAGE: print the message with the name of the script, and stop with exit code 2
die() { echo "$script: $*" >&2; exit 2; }

# usage: print the comment at the top of the script: from its second line to the line before
# `set -uo pipefail`, without the leading `# `. The script sources this file before it checks its
# arguments.
usage() { sed -n '2,/^set -uo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'; }

# pages MAX ROUTE COMMAND...: the items of the pages of the list route ROUTE of Palette, as one JSON
# list. ROUTE has a query, such as its limit. `COMMAND... PATH` prints one page. PATH is ROUTE, and
# after the first page also the token of listmeta.continue of the page before. It prints the items
# of each page that it read, also when it stops early. Exit 0 after the last page, 1 when COMMAND
# fails or a page is not JSON, and 3 when page MAX names a next page.
pages() {
  local max=$1 route=$2 items page next="" n=0 status=3
  shift 2
  items=$(mktemp) || return 1
  while [ "$n" -lt "$max" ]; do
    n=$((n + 1))
    if ! page=$("$@" "$route${next:+&continue=$next}") || ! jq -c '.items // []' <<<"$page" >> "$items"; then
      status=1
      break
    fi
    next=$(jq -r '.listmeta.continue // "" | @uri' <<<"$page")
    [ -n "$next" ] || { status=0; break; }
  done
  jq -cs 'add // []' "$items"
  rm -f "$items"
  [ "$status" != 3 ] || echo "$script: page $max of $route names a next page" >&2
  return "$status"
}

# aws_text LABEL COMMAND...: the answer of the AWS CLI command COMMAND in the region $region, as
# text. When AWS cannot answer, it prints the error with LABEL and returns 2. aws-inventory.sh and
# aws-cleanup.sh make each call to AWS through it.
aws_text() {
  local label=$1 out
  shift
  out=$("$@" --region "$region" --output text 2>&1) || { echo "$script: $label: $out" >&2; return 2; }
  printf '%s\n' "$out"
}

# var NAME: the value of NAME in terraform/terraform.tfvars beside this file, or in the file TFVARS,
# with no quotes, such as true for packs_from_oci = true. It is empty when the file does not set it,
# or there is no file.
var() {
  sed -n -e "s/^$1 *= *\"\(.*\)\"/\1/p" -e t -e "s/^$1 *= *\([^\" #]*\).*/\1/p" \
    "${TFVARS:-$(dirname "${BASH_SOURCE[0]}")/terraform/terraform.tfvars}" 2> /dev/null | head -n 1
}

# var_or_default NAME [MODULE]: the value of the variable NAME for a plan of the module MODULE. It is
# the value of var, or else the default in MODULE/variables.tf. MODULE is terraform/ beside this file
# when not given. So no script keeps a copy of a default, such as the name of cluster A.
var_or_default() {
  local value
  value=$(var "$1")
  [ -n "$value" ] \
    || value=$(sed -n -E '/^variable "'"$1"'" \{/,/^\}/ s/^ *default *= *"?([^"]*)"? *$/\1/p' \
      "${2:-$(dirname "${BASH_SOURCE[0]}")/terraform}/variables.tf")
  echo "$value"
}

# prefixed_name NAME: the name that OpenTofu builds from the variable name_prefix and NAME, such as
# strata-live-addon for addon. It reads name_prefix with var_or_default, so no script keeps a copy
# of a name of the configuration.
prefixed_name() { echo "$(var_or_default name_prefix)-$1"; }
