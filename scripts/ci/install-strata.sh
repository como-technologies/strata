#!/usr/bin/env bash
# Install one strata release, with its CI scripts. Check the signature of SHA256SUMS, and check
# every file against SHA256SUMS.
#
#   scripts/ci/install-strata.sh [--version vX.Y.Z] [--dir DIR] [--repo OWNER/REPO]
#                                [--target TARGET] [--bin-only] [--require-signature]
#
# Downloads into DIR (default .strata) the three binaries for this machine, strata,
# strata-preflight, and strata-tui, and SHA256SUMS. Also downloads the CI scripts pr-comment.sh,
# merge-gate.sh, verify-report.sh, upstream-report.sh, preflight.sh, palette-key.sh,
# observer-records.sh, and observer-propose.sh.
# Checks the signature and the checksums, and prints the path of the strata binary. A job then sets
# STRATA_BIN to that path and runs DIR/<script>. `strata preflight` runs the strata-preflight beside
# it, and `strata tui` the strata-tui. A release from before one of them has no such binary, and the
# installer says so.
#
# --bin-only installs the binaries alone, into a directory on your PATH. The installer checks the
# signature and the checksums before it installs any file.
#
# When cosign 3 or later is on the PATH, the installer makes sure that the release workflow of the
# repository signed SHA256SUMS. A signature that does not verify stops the install. Without cosign,
# or with a cosign older than 3, the installer says that it did not check the signature. The
# bundle of a release is in the format of cosign 3. --require-signature makes that an error: the
# install stops before any download.
#
# --version defaults to STRATA_VERSION, and latest means the latest release. An empty version, or
# one of only spaces, stops the install with exit 2 before any request. A private repository
# needs a token that can read it in STRATA_TOKEN, GITHUB_TOKEN or GH_TOKEN; a public one needs no
# token. The release assets carry the same names on every host, so this runs on GitHub, on GitLab,
# and on a laptop.
#
# Needs curl, jq, and sha256sum or shasum.
set -euo pipefail

die() { echo "install-strata: $*" >&2; exit 2; }
note() { echo "install-strata: $*" >&2; }

version="${STRATA_VERSION:-latest}"
dir=".strata"
repo="${STRATA_REPO:-como-technologies/strata}"
target=""
bin_only=""
require_signature=""
while [ $# -gt 0 ]; do
  case "$1" in
    # an option at the end of the line has no value, and set -u stops on $2 with no message of ours
    --version) [ $# -ge 2 ] || die "--version needs a value"; version=$2; shift 2 ;;
    --dir) [ $# -ge 2 ] || die "--dir needs a value"; dir=$2; shift 2 ;;
    --repo) [ $# -ge 2 ] || die "--repo needs a value"; repo=$2; shift 2 ;;
    --target) [ $# -ge 2 ] || die "--target needs a value"; target=$2; shift 2 ;;
    --bin-only) bin_only=1; shift ;;
    --require-signature) require_signature=1; shift ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p}' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown option $1" ;;
  esac
done
# An empty tag asks GitHub for no release, and the error of that request names the token
[ -n "${version//[[:space:]]/}" ] \
  || die "the version is empty; give --version the tag of a release, such as vX.Y.Z, or latest"

# A missing cosign, and a cosign older than 3, stop --require-signature before the first download.
# When `cosign version` prints no number, the installer tries the cosign that it has.
have_cosign=""
cosign_older=""
if command -v cosign > /dev/null; then
  have_cosign=1
  cosign_major=$(cosign version 2> /dev/null \
    | sed -n 's/^GitVersion:[[:space:]]*v\{0,1\}\([0-9]\{1,\}\)\..*/\1/p' | sed -n 1p) || true
  [ -z "$cosign_major" ] || [ "$cosign_major" -ge 3 ] || cosign_older=1
fi
[ -z "$require_signature" ] || { [ -n "$have_cosign" ] && [ -z "$cosign_older" ]; } \
  || die "--require-signature needs cosign 3 or later on the PATH"

# The release carries one binary for each target it builds.
if [ -z "$target" ]; then
  case "$(uname -s) $(uname -m)" in
    "Linux x86_64") target=x86_64-unknown-linux-musl ;;
    "Linux aarch64"|"Linux arm64") target=aarch64-unknown-linux-musl ;;
    "Darwin arm64") target=aarch64-apple-darwin ;;
    "Darwin x86_64") target=x86_64-apple-darwin ;;
    *) die "no release binary for $(uname -s) $(uname -m); pass --target" ;;
  esac
fi

token="${STRATA_TOKEN:-${GITHUB_TOKEN:-${GH_TOKEN:-}}}"
api="${STRATA_API:-https://api.github.com}"
get() { # get URL OUTPUT [header...]
  local url=$1 out=$2
  shift 2
  if [ -n "$token" ]; then
    curl -fsSL -o "$out" -H "Authorization: Bearer $token" \
      -H "X-GitHub-Api-Version: 2022-11-28" "$@" "$url"
  else
    curl -fsSL -o "$out" "$@" "$url"
  fi
}

mkdir -p "$dir"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The release lists its assets; a private repository serves each one by id, never by its page URL.
case "$version" in
  latest) release_url="$api/repos/$repo/releases/latest" ;;
  *) release_url="$api/repos/$repo/releases/tags/$version" ;;
esac
asset_id() { jq -r --arg n "$1" '.assets[] | select(.name == $n) | .id' "$work/release.json" | sed -n 1p; }
fetch_asset() { # fetch_asset ID NAME
  get "$api/repos/$repo/releases/assets/$1" "$work/$2" -H "Accept: application/octet-stream"
}
get "$release_url" "$work/release.json" || die "could not read the release $version of $repo; a private repository needs STRATA_TOKEN"
tag=$(jq -r '.tag_name // empty' "$work/release.json")
[ -n "$tag" ] || die "the answer for $version is not a release: $(head -c 200 "$work/release.json")"

# SHA256SUMS comes down either way: it is what every file is checked against. The bash on macOS is
# 3.2, where "${empty[@]}" under set -u is an error, so an empty list expands through the + form.
scripts=(pr-comment.sh merge-gate.sh verify-report.sh upstream-report.sh preflight.sh palette-key.sh observer-records.sh observer-propose.sh)
[ -z "$bin_only" ] || scripts=()
want=("strata-$target" SHA256SUMS ${scripts[@]+"${scripts[@]}"})
for name in "${want[@]}"; do
  id=$(asset_id "$name")
  [ -n "$id" ] || die "the release $tag has no $name"
  fetch_asset "$id" "$name"
done
# The binaries beside strata. strata-preflight came with v0.16.0, and strata-tui with v0.42.0. An
# older release has none of one, and installs without it.
beside=()
for name in strata-preflight strata-tui; do
  id=$(asset_id "$name-$target")
  if [ -n "$id" ]; then
    fetch_asset "$id" "$name-$target"
    beside+=("$name")
  else
    note "the release $tag has no $name-$target; strata ${name#strata-} will not run from this install"
  fi
done

# The bundle says that the release workflow of this repository, at this tag, made SHA256SUMS. One
# signature covers every file, because the installer checks every file against the sums. A release
# can lack the bundle and still install, unless --require-signature is there.
bundle="SHA256SUMS.sigstore.json"
if [ -n "$have_cosign" ] && [ -z "$cosign_older" ]; then
  id=$(asset_id "$bundle")
  if [ -n "$id" ]; then
    fetch_asset "$id" "$bundle"
    identity="https://github.com/$repo/.github/workflows/release.yml@refs/tags/$tag"
    cosign verify-blob "$work/SHA256SUMS" --bundle "$work/$bundle" \
      --certificate-identity "$identity" \
      --certificate-oidc-issuer https://token.actions.githubusercontent.com \
      > /dev/null 2> "$work/cosign.err" \
      || die "the signature of SHA256SUMS in $tag does not verify against $identity: $(tail -n 3 "$work/cosign.err")"
    note "signature verified: the release workflow of $repo signed SHA256SUMS of $tag"
  elif [ -n "$require_signature" ]; then
    die "the release $tag has no $bundle"
  else
    note "signature not verified: the release $tag has no $bundle"
  fi
else
  if [ -n "$cosign_older" ]; then cause="cosign older than 3"; else cause="cosign is not on the PATH"; fi
  note "signature not verified: $cause; install cosign 3 or later to check it, and pass --require-signature to make this an error"
fi

# Check before anything is installed, and check the names the release signed.
(
  cd "$work"
  if command -v sha256sum > /dev/null; then
    sha256sum --check --ignore-missing --quiet SHA256SUMS
  elif command -v shasum > /dev/null; then
    shasum -a 256 --check --ignore-missing --quiet SHA256SUMS
  else
    die "need sha256sum or shasum to check SHA256SUMS"
  fi
) || die "the files of $tag do not match SHA256SUMS"

mv "$work/strata-$target" "$dir/strata"
chmod +x "$dir/strata"
for name in ${beside[@]+"${beside[@]}"}; do
  mv "$work/$name-$target" "$dir/$name"
  chmod +x "$dir/$name"
done
for name in ${scripts[@]+"${scripts[@]}"}; do
  mv "$work/$name" "$dir/$name"
  chmod +x "$dir/$name"
done
# A person installing onto their PATH gets the binary and nothing beside it.
[ -n "$bin_only" ] || mv "$work/SHA256SUMS" "$dir/SHA256SUMS"

note "$tag installed in $dir, checksums verified"
echo "$dir/strata"
