# Local entry point; CI runs the same recipes. Run `just --list` to see each recipe.
#
# `just --list` prints the LAST comment line before a recipe as its help, under the name of the
# group of the recipe. Put an explanation above a blank line. Then put one help line and the
# `[group(...)]` line, in that order, directly above the recipe. `just --list --unsorted` shows
# the groups in the order of this file.

# The OpenTofu version that the live example runs
tofu_version := env_var_or_default("TOFU_VERSION", "1.12.6")

# Build the release binary
[group('build')]
default: build

# ---- build and test -------------------------------------------------------------------------

# strata-preflight and strata-tui are packages of their own in crates/. `strata preflight` and
# `strata tui` run their binaries from the same directory. The three build together, and a release
# ships each one.

# Build the release binaries strata, strata-preflight, and strata-tui in target/release/
[group('build')]
build:
    cargo build --release -p strata-palette -p strata-preflight -p strata-tui

# The observer is a Go program in observer/. The build is static (no cgo), and the version is that of Cargo.toml.

# Build the observer as a static binary at target/observer/strata-observer
[group('observer')]
observer-build:
    CGO_ENABLED=0 go -C observer build -trimpath -ldflags "-X main.version=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)" -o ../target/observer/strata-observer .

# Give the documents of the strata binary of this commit to the allow-list of the observer. --write also refreshes its test data.
[group('observer')]
observer-contract *args: build stand-in
    scripts/observer-contract.sh {{args}}

# Run the observer on this machine against the stand-in for Palette, and serve the page at http://127.0.0.1:8080
[group('observer')]
observer-playground chapter="observer-2": build observer-build
    scripts/observer-playground.sh {{chapter}}

# Serve the dashboard of the observer from test data. The sets: ok, quiet, first-load, no-records, stale, lost, first-seen, stale-unchecked, lost-unchecked, lost-held, read-error, read-error-held, and asks. The other sets: images, images-split, images-off, images-unread, text-too-large, alerts, alerts-unset, moved-drift, moved-unchecked, update-checks, profile-checks, and fleet.
[group('observer')]
observer-dev state="ok":
    go -C observer run ./internal/web/devserver -state {{state}}

# The image is distroless/static, so its strata binary must be the static musl build. The recipe `build` gives a glibc binary that the image cannot run, and `build-target` needs cross.

# Build the image strata-observer:dev from a local binary, for a test on kind
[group('observer')]
observer-image: (build-target "x86_64-unknown-linux-musl")
    mkdir -p dist && cp target/x86_64-unknown-linux-musl/release/strata dist/strata-amd64
    docker build -f deploy/observer/Dockerfile --build-arg VERSION=dev --platform linux/amd64 -t strata-observer:dev .

# Render deploy/observer and make sure it holds four objects. Needs kubectl.
[group('observer')]
observer-manifests:
    test "$(kubectl kustomize deploy/observer | grep -c '^kind: ')" = 4

# Lint the chart deploy/helm/strata-observer, and render it with the least values (14 objects), with the read of the pods and the reader (17), and with the publisher (18). Needs helm.
[group('observer')]
observer-chart:
    helm lint deploy/helm/strata-observer --set cluster.uid=c1 --set palette.projectUid=p1
    test "$(helm template obs deploy/helm/strata-observer --set cluster.uid=c1 --set palette.projectUid=p1 | grep -c '^kind: ')" = 14
    test "$(helm template obs deploy/helm/strata-observer --set cluster.uid=c1 --set palette.projectUid=p1 --set readPods=true --set readerGroup=team | grep -c '^kind: ')" = 17
    test "$(helm template obs deploy/helm/strata-observer --set cluster.uid=c1 --set palette.projectUid=p1 --set publisher.enabled=true | grep -c '^kind: ')" = 18
    ! helm template obs deploy/helm/strata-observer > /dev/null 2>&1

# Render examples/observer-pods, which lists deploy/observer and the component deploy/observer/pods, and make sure it holds six objects and the flag --read-pods. Needs kubectl.
[group('observer')]
observer-manifests-pods:
    test "$(kubectl kustomize examples/observer-pods | grep -c '^kind: ')" = 6
    kubectl kustomize examples/observer-pods | grep -q -e '- --read-pods'

# Render examples/observer-alerts, which lists deploy/observer and the component deploy/observer/alerts, and make sure it holds five objects and the flag --alerts. Needs kubectl.
[group('observer')]
observer-manifests-alerts:
    test "$(kubectl kustomize examples/observer-alerts | grep -c '^kind: ')" = 5
    kubectl kustomize examples/observer-alerts | grep -q -e '- --alerts=/alerts/alerts.json'

# Linux targets are static musl builds in the containers of cross. The other targets build
# natively with cargo.

# Build the release binary for one target at target/<target>/release/strata
[group('build')]
build-target target:
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{target}}" in
      *linux*) cross build --release --target "{{target}}" -p strata-palette -p strata-preflight -p strata-tui ;;
      *) cargo build --release --target "{{target}}" -p strata-palette -p strata-preflight -p strata-tui ;;
    esac

# strata-fuzz holds the fuzz targets and the property tests. It runs each target on its corpus and
# on random input.

# Run the tests of strata, strata-preflight, strata-tui, xtask, strata-benches, strata-fuzz, and strata-report-endpoint. Also run the tests of the Go observer and of the request counter of the live example. No network.
[group('check')]
test: stand-in
    cargo test
    cargo test -p strata-preflight
    cargo test -p strata-tui
    cargo test -p xtask
    cargo test -p strata-benches
    cargo test -p strata-fuzz
    cargo test -p strata-report-endpoint
    go -C observer test ./...
    go -C examples/live/count-requests test ./...

# The benchmarks are the package strata-benches in benches/. They are not tests. `just test` does
# not run them, and no recipe fails on a time. See "The benchmarks" in
# docs/src/development/build-test.md.

# Run the benchmarks and print the time of each. Arguments go to criterion, for example: just bench --save-baseline before
[group('bench')]
bench *args:
    cargo bench -p strata-benches -- {{args}}

# The measure time of this recipe is short, so a run takes minutes. CI runs it. It fails when a
# benchmark does not build or panics, and never on a time.

# Run each benchmark with a short measure time, as the benchmarks job of CI does
[group('bench')]
bench-short:
    cargo bench -p strata-benches -- --warm-up-time 1 --measurement-time 3

# The rustdoc command of `just lint` and `just api-docs`. The two recipes share one command, so
# that they share one build. `just lint` adds the packages xtask, strata-benches,
# strata-report-endpoint, and strata-fuzz, and runs the command a second time with all items. The
# build of the public items does not read the comment of a private item. The build of all items does not warn when a public item links to a private item.
# So `just lint` needs both.
rustdoc := 'RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p strata-palette -p strata-preflight -p strata-tui'

# The last two lines fail when a module enters observer/go.mod or the go.mod of the request counter: both use the standard library only.

# Test the format, the clippy lints, and the rustdoc of the public items and of all items, and the format and the vet of the Go observer and of the request counter
[group('check')]
lint:
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    {{rustdoc}} -p xtask -p strata-benches -p strata-report-endpoint -p strata-fuzz
    {{rustdoc}} -p xtask -p strata-benches -p strata-report-endpoint -p strata-fuzz --document-private-items
    test -z "$(gofmt -l observer)"
    test -z "$(gofmt -l examples/live/count-requests)"
    go -C observer vet ./...
    go -C examples/live/count-requests vet ./...
    ! grep -q '^require' observer/go.mod
    ! grep -q '^require' examples/live/count-requests/go.mod

# Build and run examples/library and examples/library-preflight, crates that use strata and strata-preflight as libraries
[group('check')]
library-example:
    cargo run --quiet --manifest-path examples/library/Cargo.toml --target-dir target/library-example
    cargo run --quiet --manifest-path examples/library-preflight/Cargo.toml --target-dir target/library-example

# The job `lint and test` of CI gives the first parent of the commit as BASE. See "The check of the
# comment sentences" in docs/src/development/documentation.md.

# Fail when a comment sentence that the work tree adds after the merge base of BASE and HEAD has more than 25 words
[group('check')]
comment-words base="origin/main":
    cargo run --quiet -p xtask -- comment-words "{{base}}"

# The fix session and the verify of a pull request run this recipe, so they find the same copies.
# See "Functions and repetition" in docs/src/development/code.md.

# List each copy of a closed set, a const, a route, or a helper that BASE...HEAD adds, and fail on one
[group('check')]
copies base="origin/main" head="HEAD":
    cargo run --quiet -p xtask -- copies "{{base}}" "{{head}}"

# The job `deny list` of CI runs this recipe with the secret STEP14_DENY. See "The deny list" in
# docs/src/development/build-test.md.

# Scan the text and the path of each tracked file for each entry of STEP14_DENY, and print no entry
[group('check')]
deny-list:
    scripts/dev/deny-list.sh

# knurl is a private repository, so Cargo fetches it with the git command line. The adapter is
# its own package: `cargo build` and `cargo test` at the root never build it, and no release
# carries it.

# Test the knurl adapter against the rules of knurl, on the built examples. Needs git access to knurl.
[group('knurl')]
adapter-test: examples
    CARGO_NET_GIT_FETCH_WITH_CLI=true cargo fmt --check --manifest-path crates/strata-knurl/Cargo.toml
    CARGO_NET_GIT_FETCH_WITH_CLI=true cargo clippy --manifest-path crates/strata-knurl/Cargo.toml --target-dir target/adapter --all-targets -- -D warnings
    CARGO_NET_GIT_FETCH_WITH_CLI=true cargo test --manifest-path crates/strata-knurl/Cargo.toml --target-dir target/adapter

# Run the strata command and the port of knurl side by side, against the playground: no tenant, no key
[group('knurl')]
adapter-by-hand chapter="cluster-release":
    crates/strata-knurl/scripts/by-hand.sh {{chapter}}

# Call the platform port of knurl by hand, over HTTP: just adapter-observe unit intermediate aws-stack 1.1.0
[group('knurl')]
adapter-observe *args:
    @CARGO_NET_GIT_FETCH_WITH_CLI=true cargo run --quiet --manifest-path crates/strata-knurl/Cargo.toml --target-dir target/adapter --example observe -- {{args}}

# ---- examples -------------------------------------------------------------------------------

# Build examples/ from the tracked registry responses. Needs no API key.
[group('examples')]
examples: build
    OFFLINE=1 STRATA_BIN=target/release/strata examples/fetch-examples.sh

# Fetch the packs from the Public Repo again and build examples/. Needs PALETTE_API_KEY.
[group('examples')]
examples-fetch: build
    STRATA_BIN=target/release/strata examples/fetch-examples.sh

# ---- fuzzing --------------------------------------------------------------------------------
# The fuzz targets are the tests of fuzz/, in the package strata-fuzz. `just test` runs each one on
# its corpus and on random input, on stable Rust. The recipes here run a target under libFuzzer,
# which needs a nightly toolchain and cargo-bolero. See "The fuzzing" in
# docs/src/development/build-test.md.

# Name each fuzz target and each property test. Needs cargo-bolero.
[group('fuzz')]
fuzz-list:
    scripts/dev/fuzz.sh list

# Run one fuzz target under libFuzzer, for a time such as 10m. The target is a name of fuzz-list, or the start of one. Needs a nightly toolchain and cargo-bolero.
[group('fuzz')]
fuzz target time="60s":
    scripts/dev/fuzz.sh run "{{target}}" "{{time}}"

# The seeds come from examples/, the catalog of strata-preflight, and the output of the book. The
# recipe writes each seed that the corpus does not hold. `just docs-check` fails until the corpus
# holds each one.

# Write the seed corpus of each fuzz target into fuzz/src/__fuzz__/
[group('fuzz')]
fuzz-seed: examples
    cargo test -p strata-fuzz -- --ignored write_the_seed_corpus

# ---- documentation --------------------------------------------------------------------------
# The book is docs/src/. It needs mdbook, mdbook-mermaid, and mdbook-gruvbox. docs/book/ is the
# output, and it is not tracked.

# mdbook exits with code 0 on a warning, so the script reads its log and fails on a WARN line.

# Build the book into docs/book/, and fail when mdbook prints a warning
[group('docs')]
docs:
    scripts/dev/build-book.sh docs

# Build the book and serve it at http://localhost:3000 with live reload
[group('docs')]
docs-serve:
    mdbook serve docs --open

# The command is that of `just lint`, with the public items only. Add --open to open the pages.

# Build the rustdoc of strata and strata-preflight into target/doc/, and print the path of the HTML
[group('docs')]
api-docs *args:
    {{rustdoc}} {{args}}
    @echo "{{justfile_directory()}}/target/doc/strata/index.html"

# xtask runs each command of the book against a local stand-in for Palette. Needs jq, which the
# book's own commands use.

# Write the output of each command that the book shows into docs/src/output/
[group('docs')]
docs-examples: examples stand-in observer-build
    cargo run --quiet -p xtask -- docs-examples

# Build the development tooling: the stand-in for Palette, and the runner for the book
[group('check')]
stand-in:
    cargo build --quiet -p xtask

# The check of the seed corpus reads the profiles and the cluster that `just examples` builds. The
# check of the page "Questions for a record" runs each jq line of the page on the records of its
# chapter. The checks of the chapter tui run strata tui on its records, its profile versions, and
# the diff of two marked rows. One more check opens the UI of its playground. So this recipe runs
# these checks, and `just test` does not.

# Fail when docs/src/output/ or the seed corpus of fuzz/ is stale. Also fail when a jq line of Questions for a record gives another output, or a screen of strata tui differs from its commands
[group('docs')]
docs-check: examples stand-in observer-build
    cargo run --quiet -p xtask -- docs-examples --check
    cargo test --quiet -p xtask -- --ignored --exact chapters::reference::tests::each_jq_line_of_the_questions_for_a_record_gives_the_output_that_the_page_includes
    cargo test --quiet -p xtask -- --ignored --exact chapters::tui::tests::each_document_of_the_screen_records_is_the_json_of_its_command_on_the_stand_in chapters::tui::tests::each_document_of_the_screen_profiles_is_the_json_of_its_command_on_the_stand_in chapters::tui::tests::each_document_of_the_screen_clusters_is_the_json_of_its_command_on_the_stand_in chapters::tui::tests::a_glob_with_no_record_is_no_failed_read_of_the_screen_clusters_on_the_stand_in chapters::tui::tests::a_cluster_that_consumers_could_not_read_fails_the_screen_profiles_as_consumers_exits_2 chapters::tui::tests::enter_on_each_screen_sends_no_post_but_a_search_on_the_stand_in chapters::tui::tests::each_document_of_the_screens_registries_and_packs_is_the_json_of_its_command_on_the_stand_in chapters::tui::tests::each_document_of_the_diff_of_two_marked_rows_and_of_same_release_is_the_json_of_its_command_on_the_stand_in chapters::tui::tests::the_playground_of_the_chapter_opens_the_ui_on_the_stand_in chapters::tui::keys::tests::each_key_writes_the_file_of_its_command_and_no_request_changes_palette chapters::tui::keys::tests::s_writes_over_a_record_that_exists_only_after_y chapters::tui::keys::tests::enter_on_a_record_reads_only_and_a_asks_palette_one_question_as_behind_pin
    cargo test --quiet -p strata-fuzz -- --ignored --exact seed::corpus::the_corpus_holds_each_seed_that_the_writer_gives

# The list is in xtask/facts/. A script reads the JSON with jq. See docs/src/development/facts.md.

# Print the list of the facts of Palette as JSON
[group('docs')]
facts:
    @cargo run --quiet -p xtask -- facts

# Test each link of the book with mdbook-lint
[group('docs')]
docs-lint:
    mdbook-lint lint docs/src/

# Install the mermaid and gruvbox theme files into docs/ again
[group('docs')]
docs-theme:
    mdbook-mermaid install docs
    mdbook-gruvbox install docs

# ---- live example ---------------------------------------------------------------------------
# A real cluster and profile versions in a Palette tenant. See docs/src/development/live-example.md.
# Every recipe that creates something is billable until live-down.

# Install the pinned OpenTofu into ~/.local/bin. Needs no root.
[group('live')]
tofu-install:
    TOFU_VERSION={{tofu_version}} examples/live/tofu-install.sh

# Remove the OpenTofu that tofu-install put in ~/.local/bin
[group('live')]
tofu-uninstall:
    TOFU_VERSION={{tofu_version}} examples/live/tofu-install.sh --uninstall

# When the apply fails, examples/live/diagnose.sh saves what holds each cluster.

# Each recipe that builds runs the checks of the lab first, examples/live/preflight.sh: the tools,
# the credentials of the cloud CLIs, the APIs of the GCP project, and the leftovers of a run
# before. A failed check stops the recipe before it spends anything.

# Build the live example: a cluster and the profile versions. Billable until live-down.
[group('live')]
live-up: build
    #!/usr/bin/env bash
    set -uo pipefail
    examples/live/preflight.sh || exit 1
    examples/live/tf.sh init -input=false || exit 1
    examples/live/tf.sh apply && exit 0
    examples/live/diagnose.sh
    exit 1

# Build the profiles of the live example and no cluster: seconds, and no cost
[group('live checks')]
live-profiles: build
    #!/usr/bin/env bash
    set -uo pipefail
    examples/live/preflight.sh || exit 1
    examples/live/tf.sh init -input=false || exit 1
    examples/live/tf.sh apply -var cluster=false

# Test the packs of the versions of the release, with mock providers: the values that k8s_identity_provider gives, and the registries of packs_from_oci. No request, and no cost (#915, #1053)
[group('live checks')]
live-values:
    tofu -chdir=examples/live/terraform init -input=false
    tofu -chdir=examples/live/terraform test

# The platform cluster wilma (#700) has a state of its own, so live-up and live-down never touch it. It
# runs the release profile of the lab, so live-profiles or live-up comes first, and live-down after
# live-platform-down. With STRATA_LIVE_SECOND_PROJECT, the state also holds the workload cluster
# pebbles in that project (#701). See "The platform cluster" in docs/src/development/live-example.md.
# packs_from_oci in terraform/terraform.tfvars gives both states their packs from an OCI registry: see
# "Packs from an OCI registry" there (#1053).

# Write the pins of wilma from the tenant: the newest version of each pack, or the version before it for some (#700)
[group('live')]
live-platform-pins: build
    examples/live/platform.sh pins

# Test the values of the packs of wilma that Palette requires, and packs_from_oci, with mock providers: no request, and no cost (#1004, #1053)
[group('live checks')]
live-platform-values:
    tofu -chdir=examples/live/terraform-platform init -input=false
    tofu -chdir=examples/live/terraform-platform test

# Resolve each image that the values of the pins of wilma name, with crane and a plan: no change, and no cost (#700)
[group('live checks')]
live-platform-images:
    examples/live/platform.sh images

# Resolve the images of the pins, then build wilma, and pebbles with a second project, and wait until each pack is ready (#700, #701). Billable until live-platform-down.
[group('live')]
live-platform-up: build
    examples/live/platform.sh up

# The cases of wilma (#700): drift and diff where the profiles cross. CASE runs that case alone. Needs live-platform-up.
[group('live checks')]
live-platform case="": build
    examples/live/platform.sh {{case}}

# The cases of the boundary of a project (#701): wilma and pebbles in two projects. CASE runs that case alone. Needs live-platform-up with a second project.
[group('live checks')]
live-platform-boundary case="": build
    examples/live/platform-boundary.sh {{case}}

# Remove wilma, pebbles, their profiles, the private zone, and the policy of the nodes, and read the inventory (#700, #701)
[group('live')]
live-platform-down: build
    examples/live/platform.sh down

# What wilma and pebbles still have in AWS; 0 on every line after live-platform-down (#700, #701)
[group('live')]
live-platform-inventory: build
    examples/live/platform.sh inventory

# The checks of the lab itself, with no build: the tools, the key, the cloud CLIs, the APIs, the leftovers (#91)
[group('live checks')]
live-preflight: build
    examples/live/preflight.sh

# Watch a build on the terminal: strata preflight --watch --verbose on a cluster from the moment Palette lists it, one line for each rule at each reading (#91). --build makes cluster B beside A, --down removes it after; needs live-profiles or live-up.
[group('live checks')]
live-watch *args: build
    examples/live/watch.sh {{args}}

# The test plan of #91 for one engine: each fault on purpose fails, and a clean entity passes; the run goes to the ledger. Needs live-profiles with that cloud; --build adds the build of cluster A, watched, and the checks of the cluster; --build --down tears it down after.
[group('live checks')]
live-preflight-plan engine *args: build
    examples/live/preflight-plan.sh {{engine}} {{args}}

# Serve the tenant of one chapter of the book on this machine: no key, no tenant, no cost
[group('examples')]
playground chapter="list": build examples stand-in
    cargo run --quiet -p xtask -- playground {{chapter}}

# Run every read-only live check and write a summary
[group('live checks')]
live-verify: build
    examples/live/verify.sh

# The pack ref checks against the tenant's registries: read-only, no cluster, no cost (#55)
[group('live checks')]
live-packs: build
    examples/live/packs.sh

# The pack state checks: deprecated, disabled, and deleted packs; no cluster, and no profile stays (#68)
[group('live checks')]
live-pack-states: build
    examples/live/pack-states.sh

# The profile validate checks: what Palette answers when strata asks whether it takes the packs;
# no cluster, no profile, no cost (#152)
[group('live checks')]
live-validate-packs: build
    examples/live/validate-packs.sh

# Each case sends one fault to the validate route of a cluster. A rule of the preflight catalog
# stays until the route refuses the fault of its case. Needs the key and a directory of bodies.

# The cluster validate route checks: does the route refuse the fault that a rule copies (#243)
[group('live checks')]
live-validate-route bodies: build
    examples/live/validate-route.sh {{bodies}}

# The case bodies of live-validate-route on AWS: the clean body, and a profile for each case that
# Palette takes. It runs validate-route.sh on the bodies, and then deletes the profiles. Needs
# live-profiles with cloud = aws; no cluster (#408, #413)
[group('live checks')]
live-route-bodies bodies: build
    examples/live/route-bodies.sh {{bodies}}

# The case of ENGINE (aws, eks, or aks) builds one cluster from the body of ENGINE in BODIES, with
# one fault. It watches the build, deletes the cluster, and reads the inventory. The cluster costs
# money until its delete. The lab builds the profiles of one cloud at a time, so each engine needs
# its own run, with just live-down between two runs.

# The API server behind an internal load balancer: one cluster of ENGINE, deleted after its watch (#1117)
[group('live checks')]
live-api-server-reach engine bodies: build
    examples/live/api-server-reach.sh {{engine}} {{bodies}}

# The profile export checks: the export of each version of the example, read as a candidate;
# each request is a GET, no cluster, no cost (#156)
[group('live checks')]
live-export: build
    examples/live/export.sh

# The terminal UI checks: each document of the screen :records is the --json of its command. Needs live-profiles; no cluster, no cost (#1163)
[group('live checks')]
live-tui: build
    examples/live/tui.sh

# Read-only. It needs live-profiles; the instance checks need live-up, and are SEEN without it.

# The knurl adapter against the tenant: each port method against the strata answer for the same object
[group('live checks')]
live-knurl: build
    examples/live/knurl.sh

# The merge gate over records of the live profiles: needs live-profiles, no cluster, no cost (#57)
[group('live checks')]
live-merge-gate: build
    examples/live/merge-gate.sh

# The registry test: push into the example's own OCI pack registry, and read what Palette does with each push (#66). Needs live-profiles.
[group('live checks')]
live-registry: build
    examples/live/registry.sh

# The fleet test: list clusters --tag and --filter, and a record of each cluster of a set, with --prune (#80). Needs live-up; labels cluster A and makes a saved tag filter through the API, and puts both back.
[group('live checks')]
live-fleet: build
    examples/live/fleet.sh

# The everyday loop, end to end: a change, the gates, the publish, the questions to Palette about a move, preflight on the body of a create, the nightly jobs, an override, an edit in place, an incident, and a retire, with the records in a git repository (#81, #385). Needs live-up; undoes each change.
[group('live checks')]
live-loop: build
    examples/live/loop.sh

# The observer on kind (#644): the manifests, the records, the pod, and the page, as a user with only the reader role sees them. Stage 7 (#646) adds a mirror for vendor.example and the component that reads the pods. Needs live-up, docker, kind, and kubectl. Makes a kind cluster and a registry, and deletes both; writes nothing to the tenant.
[group('live checks')]
live-observer-kind: build observer-image
    examples/live/observer-kind.sh

# The digest that each pod runs (#646). The observer reads the pods of cluster A, and a throwaway tag on ttl.sh moves from one image to another. The tag holds copies of public images only. The image of the observer is OBSERVER_IMAGE, and the nodes pull it from its public package with no pull Secret. Needs live-up (billable until live-down), kubectl, and crane. Makes two namespaces, a role, and images on ttl.sh, and edits the values of the add-on in place; the undo removes or restores each.
[group('live checks')]
live-observer-images: build
    examples/live/observer-images.sh

# The observer on the real cluster fred (#656): a plain kubectl apply and then a profile in Palette, with the image of OBSERVER_IMAGE. Needs live-up, kubectl, and go. The nodes pull the public image with no pull Secret. Makes a namespace and a profile, and removes both; the edit in place of the add-on version goes back.
[group('live checks')]
live-observer: build
    examples/live/observer.sh

# The least role of the key of the observer (#645): each request of its cycles, with the key of the example and with a second key. Needs live-up, OBSERVER_ROLE, and OBSERVER_ROLE_KEY; only reads. A user in the tenant with the role under test is for a maintainer.
[group('live checks')]
live-observer-role: build
    examples/live/observer-role.sh

# The observer of a set of clusters (#702), with the key of a user whose one role is Project Viewer. It reads the saved filters and the cluster search at tenant scope, and the search of the project. It runs list --tag with --project, and one cycle of the observer with --clusters. Needs live-up and OBSERVER_ROLE_KEY. Adds a label to cluster A and a saved filter, and removes both.
[group('live checks')]
live-observer-clusters: build observer-build
    examples/live/observer-clusters.sh

# The chart of the observer in a registry of Palette with no login (#732). Makes an OCI registry with the auth type noAuth, starts a sync, and reads the packs of the registry for the chart. Needs the key, with a role that adds a registry at tenant scope; needs no cluster. Deletes the registry at the end.
[group('live checks')]
live-observer-chart: build
    examples/live/observer-chart.sh

# The three recipes below put the observer on a test cluster of the project. A team installs it with the steps of
# automation/observer.md. CLUSTER is a cluster name. With no name, the project must hold one cluster. See
# docs/src/development/live-example.md.

# Install the observer on a test cluster, or repair the install (#681). TAG is the image tag (default: the newest release). Flags follow the tag, such as --read-pods. Needs the key of Palette and kubectl, and gh when no TAG is given.
[group('observer')]
observer-up cluster="" tag="" *flags: build
    examples/live/observer-up.sh up {{ if cluster == "" { "" } else { "--cluster " + quote(cluster) } }} {{ if tag == "" { "" } else { "--tag " + quote(tag) } }} {{flags}}

# Open the page of the observer on a test cluster at http://127.0.0.1:18080, and hold the port-forward until Ctrl-C (#681). Needs the key of Palette and kubectl.
[group('observer')]
observer-open cluster="": build
    examples/live/observer-up.sh open {{ if cluster == "" { "" } else { "--cluster " + quote(cluster) } }}

# Delete the namespace of the observer, its cluster role, and the binding of the role, on a test cluster (#681). A cluster with no observer is no error. Needs the key of Palette and kubectl.
[group('observer')]
observer-down cluster="": build
    examples/live/observer-up.sh down {{ if cluster == "" { "" } else { "--cluster " + quote(cluster) } }}

# The managed engine test on EKS: the release, the shape tier, and the repave answers of Palette, and a change of the node group (#89). Needs cloud = "eks" in terraform.tfvars and live-up.
[group('live checks')]
live-eks: build
    examples/live/eks.sh

# The managed engine test on GKE: the release, the shape tier, and the repave answers of Palette; GKE_POOL_CHANGE=1 adds a change of the node pool (#90). Needs cloud = "gke" in terraform.tfvars and live-up.
[group('live checks')]
live-gke: build
    examples/live/gke.sh

# One state per version: a bump as a new resource in a new state, with no feature_preview flag, and the destroy that a cluster in use refuses (#81). Needs live-up; leaves nothing behind.
[group('live checks')]
live-version-states: build
    examples/live/version-states.sh

# The upstream test: strata behind against the registries, and scripts/ci/upstream-report.sh around a version that arrives in the example's own registry (#79). Needs live-profiles; opens and closes issues of this repository with the label strata-live-behind.
[group('live checks')]
live-upstream: build
    examples/live/upstream.sh

# The registry kinds test: the digest of each registry kind, and a push again of one version into each (#75). Needs live-profiles; builds and removes its own registry host.
[group('live checks')]
live-registry-kinds: build
    examples/live/registry-kinds.sh

# The cluster template test: the lock on a linked version, a cluster outside the template (#66), and a cluster in the template with the two repave routes (#276). Needs live-profiles and no cluster; builds two clusters; ends with the removal of the example.
[group('live checks')]
live-template: build
    examples/live/template.sh

# The cluster test: a change of the value a cluster gives a variable, and a deletion through the API (#66). Needs live-up; ends with the cluster gone.
[group('live checks')]
live-cluster: build
    examples/live/cluster.sh

# The order test: a reorder of the packs of a published version, and of the profiles of a cluster, through the API (#66). Needs live-up; leaves the versions edited, so run live-down after it.
[group('live checks')]
live-order: build
    examples/live/order.sh

# The append test (#844): the stored order of the profiles of cluster A after an add and after a new version of its infrastructure profile. Cluster B is the control. Needs live-up; builds and removes cluster B, and returns the example to its baseline.
[group('live checks')]
live-order-append: build
    examples/live/order.sh 4

# The audit log test: who made an edit through the API, and an update a cluster accepted (#69). Needs live-profiles; the cluster stage needs live-up; the stage of the key with no audit permission needs STRATA_LIVE_NO_AUDIT_KEY (#664). Undoes each edit.
[group('live checks')]
live-who: build
    examples/live/who.sh

# The draft test: a PUT of the add-on version with no publish, <uid>@draft, and the publish (#155). Needs live-profiles and no cluster. Puts the edit back.
[group('live checks')]
live-draft: build
    examples/live/draft.sh

# The scope test: a profile of the tenant beside a profile of the project with one name and one version, and the ref that two scopes answer (#113). Needs live-profiles and no cluster. Deletes the tenant profile.
[group('live checks')]
live-scope: build
    examples/live/scope.sh

# The projects test: a copy of the release profile in a second project, and same-release and compare with a project for each side (#486). Needs live-profiles, STRATA_LIVE_SECOND_PROJECT, and no cluster. Deletes the copy.
[group('live checks')]
live-projects: build
    examples/live/projects.sh

# The release test: the route that gives the release of Palette answers a call with no key, and refuses a call with the key (#146). Needs only the key; writes nothing.
[group('live checks')]
live-release: build
    examples/live/release.sh

# The public repository (#65): with no login, the book opens and the install command of the README installs a release. The registry gives the image and the chart of the observer with no login too. Needs gh for the setting of the advisory form; reads no tenant and writes nothing.
[group('live checks')]
live-public: build
    examples/live/public.sh

# The contract run (#390, #393): ask the real tenant the requests of the facts of Palette, and compare each answer with the stand-in. It sends GET requests only, and the read-only calls of the clouds in the lab account (--no-cloud sends none). --with-cluster holds the floor of a window with a cluster: a skipped fact of the floor is an error. Needs the key and just examples; --state FILE also reads the latest releases of the Palette SDK and the Terraform provider.
[group('contract')]
live-contract *args: examples stand-in
    examples/live/contract.sh {{args}}

# Open, update, and close the issues of a contract run (#390): one for each fact that differs, one for each new release. Needs a `gh` login. --dry-run calls no host.
[group('contract')]
contract-report *args:
    examples/live/contract-report.sh {{args}}

# The set has a state of its own, so live-down never removes it. See "The profiles of the run" in docs/src/development/facts.md.

# Make, remove, or list the standing cluster profiles of the contract run: only profiles, no AWS resource, no registry, no cluster (#531)
[group('contract')]
contract-profiles action:
    examples/live/contract-profiles.sh {{action}}

# The timer runs deploy/contract/weekly.sh of this checkout once a week. See "The weekly contract run" in docs/src/development/facts.md.

# Install the weekly contract run on this machine as a systemd user timer (#390)
[group('contract')]
contract-timer-install:
    deploy/contract/timer.sh install

# Stop the weekly contract run and delete its units; the results stay (#390)
[group('contract')]
contract-timer-remove:
    deploy/contract/timer.sh remove

# Show the weekly contract run: the timer, and the last result (#390)
[group('contract')]
contract-timer-status:
    deploy/contract/timer.sh status

# The lead runs this on its host after the merge. The script reads no secret: see "The endpoint of the report" in docs/src/development/report-endpoint.md.

# Build the image of the endpoint of the report, and deploy it to Cloud Run in the project of the lab (#397). Needs a `gcloud` login, and the project in STRATA_REPORT_PROJECT or --project ID. --dry-run prints the gcloud commands and runs none.
[group('report-endpoint')]
report-deploy *args:
    deploy/report/deploy.sh {{args}}

# Send one report to the deployed endpoint of the report, twice, and check that one issue of the label unknown-value holds both (#397). It serves the stand-in tenant of the book, and reads and writes no Palette tenant. Needs a `gh` login, and the address that report-deploy printed.
[group('live checks')]
live-report-send *args: examples stand-in
    examples/live/report-send.sh {{args}}

# The pending update test: when Palette says an update waits for cluster A, what a record, the listing, and compare say, what cluster:<uid>@pending holds (#70, #78), and what compare --repave asks Palette about it (#276). Needs live-up; undoes each change.
[group('live checks')]
live-pending: build
    examples/live/pending.sh

# The app profile test: a record of appprofile:<name>@<version>, and a plain update of it (#78). Needs no cluster; makes an app profile, and deletes it.
[group('live checks')]
live-app-profile: build
    examples/live/app-profile.sh

# The cluster group test: a record of clustergroup:<uid>, and compare of the group with its virtual cluster (#78). Needs live-up; makes a group and a virtual cluster in cluster A, and removes them.
[group('live checks')]
live-cluster-group: build
    examples/live/cluster-group.sh

# The edge host test: a record of edgehost:<uid>, and consumers of a profile bound to an edge host (#78). Needs live-up; registers an edge host with no device, and deletes it.
[group('live checks')]
live-edge-host: build
    examples/live/edge-host.sh

# The macro test: what a project macro does to a version, a cluster copy, and a record, when it changes (#72). Needs live-up; undoes each change.
[group('live checks')]
live-macros: build
    examples/live/macros.sh

# The masked default test: cluster A moves to a version with a required sensitive variable with a default value (#997). Needs live-up and kubectl; undoes each change.
[group('live checks')]
live-masked-default: build
    examples/live/masked-default.sh

# The image digest test: what cluster A pulls when a digest sits in the image list of a pack alone, and when it sits in the manifest that the workload reads (#630). Needs live-up, kubectl, and crane; undoes each change.
[group('live checks')]
live-image-digest: build
    examples/live/image-digest.sh

# The hand edit test: what Palette does with a Deployment of a manifest layer that kubectl changes, and then deletes, on cluster A (#691). Needs live-up and kubectl; takes about 2.5 hours, and removes the profile and the Deployment that it makes.
[group('live checks')]
live-hand-edit: build
    examples/live/hand-edit.sh

# The undeclared variable test (#970): what Palette does with a manifest that names a variable that its profile does not declare. Needs live-up and kubectl; removes the profiles and the ConfigMaps that it makes.
[group('live checks')]
live-undeclared-variable: build
    examples/live/undeclared-variable.sh

# The macro repave test: a macro in a field that repaves cluster A, and what a change of its value alone does (#72). Needs live-up; ends with a repave that waits for approval, so live-down follows it.
[group('live checks')]
live-macro-repave: build
    examples/live/macro-repave.sh

# The repave test: compare --repave asks Palette if a change repaves cluster A (#73). Needs live-up; takes no update on the cluster.
[group('live checks')]
live-repave: build
    examples/live/repave.sh

# The registry move of a running cluster: the OS pack of the release moves to another registry, and cluster A takes it (#135). Needs live-up; billable: up to two repaves of cluster A.
[group('live checks')]
live-registry-move-nodes: build
    examples/live/registry-move-nodes.sh

# The scripts run in order from the baseline: verify.sh, in-place.sh off, in-place.sh on (against
# that off run), and registry-move.sh. The recipe stops at the first script that fails. Billable:
# about 3 to 4 hours, with cluster B two times.

# Run the four live scripts under one runs/<UTC time>/ directory
[group('live checks')]
live-session: build
    #!/usr/bin/env bash
    set -uo pipefail
    session=examples/live/runs/$(date -u +%Y%m%dT%H%M%SZ)
    OUT=$session examples/live/verify.sh || exit 1
    OUT=$session/in-place/off examples/live/in-place.sh off || exit 1
    OUT=$session/in-place/on OFF_RUN=$PWD/$session/in-place/off examples/live/in-place.sh on || exit 1
    OUT=$session/registry-move examples/live/registry-move.sh || exit 1
    echo "live-session: all four passed; results in $session"

# The test opens and closes issues with the label strata-live-drift in this repository.

# Run the drift report test (#25) with the flag off and then on
[group('live checks')]
live-drift-report: build
    #!/usr/bin/env bash
    set -uo pipefail
    session=examples/live/runs/$(date -u +%Y%m%dT%H%M%SZ)
    OUT=$session/drift-report/off examples/live/drift-report.sh off || exit 1
    OUT=$session/drift-report/on examples/live/drift-report.sh on || exit 1
    echo "live-drift-report: both passed; results in $session"

# The cluster tiers test: what a cluster record keeps beside the release, and compare of two cluster records (#76). Needs live-up; builds and removes cluster B.
[group('live checks')]
live-tiers: build
    examples/live/tiers.sh

# The limited key test: the status and the error code that Palette answers to a key that cannot read config/rbacs of cluster A (#276). Needs live-up and STRATA_LIVE_LIMITED_KEY; reads only.
[group('live checks')]
live-tiers-limited: build
    examples/live/tiers.sh 6

# The pool override test (#515): an override on a machine pool of cluster A. It checks the shape tier of a new record, and compare of an older record. Needs live-up; sets both overrides on the worker pool through the API, and then restores the pool.
[group('live checks')]
live-tiers-pool: build
    examples/live/tiers.sh 7

# The narrow key test (#665, #620): the answers of Palette on three routes of cluster A to a key whose role does not give cluster.get. It also shows what strata list prints with that key. Needs live-up and STRATA_LIVE_NARROW_KEY; reads only.
[group('live checks')]
live-tiers-narrow: build
    examples/live/tiers.sh 8

# The unknown key test (#620): the error of strata with a key that no tenant has holds no copy of it. Needs live-up; reads only.
[group('live checks')]
live-tiers-unknown-key: build
    examples/live/tiers.sh 9

# The second user test (#838): what Palette answers to the keys of two users for a role binding of the system of cluster A. It also runs compare of a record with each key. Needs live-up with k8s_identity_provider = "palette" (#915), and STRATA_LIVE_SECOND_KEY; reads only.
[group('live checks')]
live-tiers-second-key: build
    examples/live/tiers.sh 10

# What clusters A and B still have in the cloud that terraform.tfvars names; 0 on every line after live-down
[group('live')]
live-inventory:
    examples/live/inventory.sh

# The recipe also deletes the versions that skip_destroy kept out of the OpenTofu state. When the
# destroy fails, examples/live/diagnose.sh saves what holds each cluster.

# Remove the live example and every version of each profile name that it uses
[group('live')]
live-down:
    #!/usr/bin/env bash
    set -uo pipefail
    outputs=$(examples/live/tf.sh output -json) || { echo "live-down: no tofu outputs" >&2; exit 1; }
    # After a full `--down` of preflight-plan.sh, the state holds no output, and so names no profile.
    export PALETTE_PROJECT_UID=$(jq -r '.project_uid.value // empty' <<<"$outputs")
    names=$(jq -r '.profile_names.value[]?' <<<"$outputs")
    # Palette now and then refuses one read of a profile with OperationForbidden, and the next
    # read passes: a destroy that fails gets one more try before the diagnostics.
    examples/live/tf.sh destroy || examples/live/tf.sh destroy || { examples/live/diagnose.sh; exit 1; }
    [ -z "$names" ] || examples/live/api.sh delete-named $names

# ---- release --------------------------------------------------------------------------------

# The recipe refuses a dirty tree or a tag that exists. Push the tag to start the release workflow.

# Set the version everywhere it appears, and write the outputs of the book that print it again, for example: just version 1.2.3
[group('release')]
version VERSION:
    scripts/dev/set-version.sh {{VERSION}}

# Tag the version in Cargo.toml as v<version>
[group('release')]
release:
    scripts/dev/tag-release.sh
