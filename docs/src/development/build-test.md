# Build and test

```bash
just build             # strata, strata-preflight, and strata-tui in target/release/
just observer-build    # target/observer/strata-observer, a static Go binary
just observer-contract # the documents of this build of strata go through the allow-list of the observer
just observer-dev      # the page of the observer, from test data: see The server of the observer
just observer-image    # strata-observer:dev, the image, from the static binary of this tree
just observer-manifests # kubectl kustomize deploy/observer holds four objects
just observer-manifests-pods # examples/observer-pods, which lists the base and the component: six objects and the flag --read-pods
just observer-manifests-alerts # examples/observer-alerts, which lists the base and the component: five objects and the flag --alerts
just observer-playground # the observer against the stand-in, and its page at http://127.0.0.1:8080
just lint              # cargo fmt --check, clippy with -D warnings, rustdoc with -D warnings of the public and of all items, gofmt and go vet of the observer and of the request counter
just comment-words     # each comment sentence that the change adds has 25 words or fewer
just copies            # each copy of a closed set, a const, a route, or a helper that the change adds
just test              # the unit, library, binary, and script tests, the tests of xtask, and the Go tests of the observer
just library-example   # examples/library and examples/library-preflight, crates that use the libraries
just examples          # examples/ from the tracked registry data
just docs-check        # docs/src/output/ and the seed corpus are current, each jq line of Questions for a record gives its output, and each screen of strata tui holds the documents of its commands
just docs-lint         # each link of the book resolves
just docs              # the book builds, and mdbook prints no warning
just bench             # the benchmarks of benches/, with the time of each
```

`just --list` shows each recipe.

The observer needs Go. The line `go` in `observer/go.mod` names the version, and
the job `check` of CI installs that version from the file. `just lint` fails when
a line of `observer/go.mod` starts with `require`, because the observer uses the
standard library only.

`just observer-contract` gives the documents of the strata binary of this commit
to the allow-list of the observer. It builds `strata` and the stand-in. It
serves five chapters of the book one at a time, and runs the commands of the
observer against each one. Then it runs the contract tests of `internal/docs` on
the documents. One test fails when a field of the allow-list is not in the schema of
the binary. One test fails when the clear value of a cluster variable passes the
allow-list.

The script also checks the card "Check this yourself" of the page. It draws the page from
the routes of a real server. It runs each command of the card against the stand-in. It
also serves the set of the chapter `observer-clusters`, and draws the screen of the
shared versions from its routes. Each row of project scope must name its project. These
steps need `node`, as the render tests of `internal/web` do.

The script runs `compare` and `verify` with `--full`, as the cycles do, so the
documents hold the field `unified`. It also runs `behind --pin` once, as the click
does, and decodes the answer. One test fails when the compare of a move holds no
unified text. One test fails when the answer of `behind --pin` has no pin with a
`bump`.

The script also builds `strata-observer` and runs `once` with the real binary of
`strata`. It needs `jq` for these checks. It makes sure of four facts:

- On the chapter `cluster-release`, `payments` has no finding, and `ledger` has
  one `cluster-differs` finding with the pack `csi/csi-aws-ebs`.
- On the second chapter of `edited-in-place`, a record of the first chapter
  gives one `published-changed` finding with `who`.
- On the chapter `cluster-values`, the value `team-payments` is in the output of
  `strata compare` and not in the output of `once`. It is not in the field
  `unified` of `strata compare --full` either.
- With the stand-in stopped, two runs of `once` with one state directory give
  `page` `lost` and the error kind `transport`.

After each run, the script makes sure that the work directory is empty.

The script then starts `serve` on port 0, so the kernel gives it a free port. It
reads that port from the line `listening` of the log, and checks the status of some
requests. A `POST` to a summary route gets 405. A `Host` that is not loopback gets
421, and an unknown profile gets 404.

Three checks are for the click. A `POST` to `ask` without the header
`Sec-Fetch-Site` gets 403. A `POST` for an unknown move gets 404. `GET /v1/asks`
gets 200.

`just observer-playground` runs the observer on your machine against the stand-in,
and serves its page. It takes the records from the first state of the chapter
`observer`, before the edit in place. Then it serves the state that you name, and the
observer watches that one. The default is `observer-2`, with one finding and the
newer versions. `observer-1` is the tenant before the edit, with no finding.
`OBSERVER_CLUSTER` names another cluster, such as `ledger`.

`just observer-dev` serves the page from test data, with no `strata` binary. Its sets
`images`, `images-split`, `images-off`, and `images-unread` show the read of the pods.
Its sets `asks` and `text-too-large` show the answers of Palette and the cap of the text.
Its sets `alerts` and `alerts-unset` show the Alerts screen with rules and with no alert.
Its set `moved-drift` shows a finding on a version that the cluster no longer runs. Its
set `moved-unchecked` shows a cause of "Not checked" on such a version.

The sets `update-checks` and `profile-checks` of `just observer-dev` show the checks of
strata. [Try each state](./observer-api.md#try-each-state) lists every set.

`scripts/observer-lib.sh` holds the functions that start and stop the stand-in.
It also holds `cluster_uid`, which gives the uid of a cluster by its name. The
contract script and the playground script both source it.

`just docs-examples` and `just docs-check` build `strata-observer` first, because a
step of the chapter `observer` runs it. The runner puts it on the `PATH` of a step.
The job `docs` of CI installs Go for this step.

`just observer-contract --write` also copies seven documents to
`observer/internal/docs/testdata/`. They hold made-up data of the stand-in. Do
not edit them by hand. `go test` reads them, so it needs neither the binary nor
the network, and the contract tests skip. A test outside `internal/docs` reads
one with `testkit.ReadDoc`. The job `check` of CI runs `just observer-contract`
after `just examples`.

`just lint` builds the rustdoc of `strata-palette`, `strata-preflight`, `strata-tui`, `xtask`,
`strata-benches`, `strata-report-endpoint`, and `strata-fuzz` two times. It fails on a warning of each build. The first build
documents the public items, and it warns when a public item links to a private
item. The second build documents all items, so it reads the comments of the
private items too. The package `strata-fuzz` has code in tests only, and rustdoc
builds no test. So its crate is `#![cfg(any(test, doc))]` and its dependencies
are normal dependencies, and the build reads the comments of its tests.

`just docs` runs `scripts/dev/build-book.sh`. mdbook exits with code `0` when
it prints a warning, so the script reads the log. It fails on a line that
starts with `WARN` or `ERROR`. A note of a preprocessor is not such a line. The
version note of `mdbook-mermaid` is an example, and it does not fail the build.

The crate is edition 2024 and needs Rust 1.88 or later. `rust-version` in the
`[workspace.package]` table of `Cargo.toml` says so. Each package of the workspace takes it with
`rust-version.workspace = true`, and a test makes sure of this. The `msrv` job of CI builds with
that version.

## Where the code goes

[Where to look in the repository](./repository.md) gives the folders. This
table gives the files.

| Path | What it holds |
| --- | --- |
| `src/main.rs`, `src/cli/` | The command line, and nothing else. `main.rs` parses the arguments, runs the command, and gives the exit code. `cli/args.rs` holds the arguments, and `cli/<command>.rs` the run of each command. `cli/mod.rs` holds the parts that the commands share: the connection, the time, and the exit code of a comparison. |
| `src/lib.rs` | The library and its modules. The root holds the helpers of the whole crate, and a re-export for each module that moved to `model/`. |
| `src/api/` | Palette. `mod.rs` is the `PaletteApi` trait; `http.rs` sends it over HTTP, `retry.rs` tries it again, and `memory.rs` answers it from canned responses in tests. `raw.rs` holds the responses a snapshot is built from, and their directory on disk. `mask.rs` writes the mask over a secret value. `codes.rs` holds the codes of the answers of Palette that strata reads. `audit.rs` names the kinds of object in the audit log. |
| `src/api/palette/` | The reads of Palette. `profiles.rs` reads the profiles and the app profiles. `clusters.rs` reads the clusters, their events, the cloud accounts, the cluster groups, and the edge hosts. `listings.rs` reads the listings, the searches, and the audit log. `mod.rs` builds the routes and reads each page. |
| `src/api/registry.rs` | The registries of Palette: the listings, read one time for each command. The registry that a name or a uid names, the last sync of a registry, and the state that the listing gives a pack version. |
| `src/ops/` | One module for each command: `snapshot.rs`, `compare.rs`, `verify.rs`, `same_release.rs`, `consumers/`, `behind.rs`, `list.rs`, `packs.rs`, and `report.rs`. `snapshot.rs` takes a snapshot of a ref, and `compare.rs` reads the two sides of `compare` and compares them. `mod.rs` names the modules and the public items. `fleet.rs` finds the clusters of a query of labels and writes a record of each. |
| `src/ops/behind/`, `src/ops/packs/` | `behind/bump.rs` is a child of `behind.rs`. It asks the validate routes about the bump of a pin, for `behind`. `packs/tests.rs` holds the tests of `packs.rs`. |
| `src/ops/consumers/`, `src/ops/consumer_list.rs` | `consumers/app.rs` reads the consumers of an app profile, and `consumers/reads.rs` the reads beside the consumer list. `consumer_list.rs` reads the consumer list of a profile document. |
| `src/ops/repave.rs`, `validate.rs`, `live.rs`, `source.rs`, `holder.rs` | None is a command of its own. `holder.rs` makes the record of a cluster, an edge host, or a cluster group, for `snapshot`, `compare`, and `verify`. `repave.rs` asks Palette if a change repaves. `validate.rs` asks Palette if it takes the packs. `live.rs` reads the object of a record as Palette holds it now, for `verify`. `source.rs` chooses what `snapshot` and `candidate` read from their refs and flags, before any request. |
| `src/snapshot/` | A record: the document in `mod.rs`, the pack in `pack.rs`, the record of a cluster in `cluster.rs`, and the build from the responses in `build.rs`. `shape.rs` and `policy.rs` hold the fields of the `shape` tier and the `policy` tier of a cluster record. |
| `src/model/` | The types of Palette. A type that is a fact of Palette, and that two modules share, goes here. The crate root holds none. |
| `src/model/cloud.rs` | The cloud types of Palette as the closed set `Cloud`, and the rule for a pack that supports a cloud. |
| `src/model/cluster_state.rs` | The states of a cluster in `status.state`, as the closed set `ClusterState`. |
| `src/model/pack_type.rs`, `pack_state.rs`, `oci_provider.rs`, `profile_type.rs`, `scope.rs`, `conjunction.rs` | The closed sets of a document. `pack_type.rs` and `pack_state.rs` hold the type and the state of a pack, and `oci_provider.rs` the provider type of an OCI registry. `profile_type.rs` holds the type of a profile, `scope.rs` the scope of a version, and `conjunction.rs` the join of a search. Each is one enum. `impl_closed_set` gives it `ALL` and `as_str`, and the trait `ClosedSet` gives `parse`. |
| `src/model/layer.rs` | The layers of Palette, in the order that Palette applies them. |
| `src/model/validation.rs` | The answer of Palette to a validate route, which a record and a comparison share. |
| `src/model/repave.rs` | The reasons of Palette for a repave, and a repave that waits for approval. |
| `src/model/cluster_template.rs` | The cluster templates of Palette, which link profile versions to clusters. |
| `src/closed_set/` | The closed sets of a document. `mod.rs` holds the trait `ClosedSet`, its public macro `impl_closed_set`, and `Open`. `legend.rs` holds the legend of a document: the meaning of each value of a closed set, by its name in the documents. `strata-preflight` uses the macro and the legend for its own sets. |
| `src/closed_set/unknown.rs`, `src/closed_set/unknown/` | `unknown.rs` holds what strata does with a value that a set does not name: the watch, the note, and the line of the log. `unknown/sighting.rs` holds the facts that a line and an entry both state, and the checks of them. `unknown/log.rs` holds the line and the read of the log. `unknown/report.rs` holds the report and its check, `unknown/hint.rs` the hint, and `unknown/send.rs` the send. |
| `src/diff/` | The comparison of two snapshots. `mod.rs` holds the document and `compute`, and `leaf.rs` the comparison of a leaf. `pack.rs` compares the packs, `variables.rs` the variables, and `cluster.rs` the cluster records. `verify.rs` holds the verify report. `unified.rs` holds the unified text of the values and of the manifests, which `--full` prints and the field `unified` carries. `impact.rs` holds the impact of a change to a pack: the rules table and its levels. |
| `src/render/` | The output: `terminal/`, `markdown.rs` with `markdown/behind.rs`, and `json.rs`. `terminal/lines.rs` paints the lines of a change for the terminal, `terminal/behind.rs` the report of `behind`, and `terminal/list.rs` the tables of `list`. `terminal/table.rs` holds the tables of the terminal: the width of each column, and the cells that match a query. A line that two renderers show is in the module of its command: `list.rs`, `behind.rs`, `consumers.rs`, `report.rs`, `same_release.rs`, or `verify.rs`. Other shared lines are in `notes.rs` for the notes of a comparison, in `changes.rs` for the lines of a change, or in `mod.rs`. `unified.rs` prints the unified diffs of `--full` in the terminal and in markdown. |
| `src/candidate/` | The candidate file. `mod.rs` holds the format, `rules.rs` the check of the file, and `resolve.rs` the resolve of each layer. `pack.rs` finds the versions of a pack in the registries, and `presets.rs` holds the options of a pack template. `export.rs` reads the profile export of Palette as a candidate, and `gaps.rs` holds the rules that only the create of a profile version checks. |
| `src/json.rs` | The reads of a document of Palette: text, arrays, flags, values, the items of a listing, and the first text that is not empty. Each module reads a document with them. The helpers that `crates/strata-preflight/` and `crates/strata-knurl/` use are public, so that those packages write no read of their own. |
| `src/file.rs` | The read and the write of a file, with the path in each error. Each layer reads and writes its files with them. |
| `src/text.rs`, `src/text/` | The texts that a message builds. A list of names, such as `a, b, and c`. A text cut to a length, and `-` for an empty text. A text in the cell of a markdown table, and a text as a value in a query string. `text/terminal.rs` holds a text on a terminal, with each control character and each mark of direction as a visible escape. `strata-preflight` calls the public ones. |
| `src/config.rs`, `src/error/` | The settings, and the error kinds with their exit codes. `error/class.rs` holds the class of a failure for a retry, and `error/json.rs` the JSON of an error. |
| `src/term/` | The terminal. `color.rs` holds the color decision for a stream, and `progress.rs` the progress notes on standard error. `ask.rs` asks a question with a yes or no answer. `strata-preflight` uses the same decision. |
| `src/content/` | The content that the hashes read. `canon.rs` holds the canonical form. `hash.rs` holds the content digest and the root of a record. |
| `src/reference/` | What a ref means. `version.rs` holds the version order. |
| `xtask/src/palette.rs`, `xtask/src/palette/`, `xtask/src/tenant/` | The development tools. `palette.rs` is the stand-in for the Palette API. `palette/download.rs` serves the download of a profile version. `palette/reader.rs` answers a request for the export or the download that accepts JSON. `palette/report.rs` is the stand-in for the endpoint of the report. `tenant/` builds the tenant of each chapter of the book, with one file for each kind of object. |
| `xtask/src/chapters/`, `xtask/src/book.rs` | `chapters/` holds the chapters, with one file for each group of pages. `chapters/fields.rs` holds the documents that no page shows: see [The fields of the stand-in](./facts.md#the-fields-of-the-stand-in). `book.rs` is the runner that writes `docs/src/output/`. |
| `xtask/src/checks.rs`, `xtask/src/files.rs`, `xtask/src/size.rs` | `checks.rs` holds the rules that the pages must keep, and `files.rs` holds the scans of a directory. `size.rs` holds the tests of the size limits of [Write the code](./code.md#the-size-of-a-module), for `xtask`, `src/`, and the other packages. |
| `xtask/facts/`, `xtask/src/facts/`, `xtask/src/contract/` | `facts/` holds the list of the facts of Palette and of the clouds, and `src/facts/` holds the check of it: see [The facts of Palette](./facts.md). `src/contract/` holds the contract run. It compares the facts with a real tenant, and it sends the read-only calls of the clouds. See [The weekly contract run](./facts.md#the-weekly-contract-run). |
| `tests/` | The tests of the crate, in one crate: `main.rs` names each file as a module, and `common/mod.rs` holds each helper that two files use. `routes.rs` makes sure that the routes of the tests are the routes that strata builds. `cargo test verify::` runs the tests of `verify.rs`. |
| `tests/common/palette.rs`, `tests/common/answer.rs` | `common/palette.rs` names the routes of Palette and builds the documents of a profile: the pack ref, the pack manifests, and the variables with their masks. It also builds the entry of a pack and a page of the pack listing, and the body and the message of a denial. The generator of `benches/`, the package `fuzz/`, the tests of `strata-preflight`, a unit test of `src/api/http.rs`, and the stand-in of `xtask/` include that file too. So the routes, the documents, the masks, and the denials have one source. `common/answer.rs` holds the check of an answer and the check of a ref. `tests/fuzz.rs` and `fuzz/` use it, so one rule decides what an answer is. |
| `tests/common/download.rs` | It writes the download of a profile version, as Palette writes it. The download holds the list of the packs and the archive of each pack. The tests, the unit tests of `src/api/download.rs`, the seeds of `fuzz/`, and the stand-in in `xtask/` include it, so the layout has one writer. |
| `tests/common/closed_set.rs`, `tests/common/walk.rs`, `tests/common/process.rs`, `tests/common/toml.rs` | `common/closed_set.rs` holds the checks of a closed set, and `common/walk.rs` holds the walk of a directory. `crates/strata-preflight/tests/` includes both. `common/process.rs` holds the lock for the processes of the tests: see [Write the code](./code.md#tests). The tests of `strata-preflight` and of `xtask` include it too. `common/toml.rs` holds the readers of a TOML file: the lines of a table, and the entries `key = "value"`. `xtask` and the tests of `strata-report-endpoint` include it. |
| `tests/common/git.rs` | `common/git.rs` gives each git command of a test no setting of the machine and one author. The runner of the book in `xtask` includes it too, so a chapter of the book starts git with the same settings. |
| `tests/common/route.rs` | `common/route.rs` matches a route of Palette with a pattern, such as `v1/clusterprofiles/{uid}`. `xtask` and the tests of `strata-preflight` include it, so each package matches a route in one way. |
| `tests/common/variants.rs`, `tests/common/table.rs` | `common/variants.rs` holds the macro `one_of_each!`. It makes the list of one value of each variant of an enum. The build fails on a variant that the list does not hold. The tests of `src/error/`, of the edits of the stand-in in `xtask`, and of `Check` in `strata-preflight` include it. `common/table.rs` reads a markdown table: the cells of a row, the rows of a table, and the first cell of each row. The tests of the root package, the tests of `src/error/`, and the check of the facts in `xtask` use it. |
| `tests/common/code_span.rs`, `tests/common/code_block.rs` | `common/code_span.rs` reads the code spans of a markdown text, and the text outside them. The tests of the root package and the check of the facts in `xtask` use it. `common/code_block.rs` reads the fenced code blocks of a markdown text, the lines outside them, the headings, and the section under a heading. The tests of the root package and the checks of `xtask` use it, and `strata-report-endpoint` includes it in `tests/common/mod.rs` and in `src/merge/tests.rs`. Both files read a fence as GitHub reads it, and the unit tests of `src/text.rs` and of the report of `strata-preflight` include both. So each package reads a code span and a code block in one way. |
| `tests/common/answer_tags.rs` | `common/answer_tags.rs` holds eight texts of an answer, with tags of HTML, marks of markdown, mentions, and references to issues of GitHub. They also hold bare addresses, an address at the end of a line, control characters, and a mark of direction. Its checks make sure that a markdown output shows each such tag, mark, mention, and reference as text, and each such address as it is. It also holds the checks that a terminal output and a markdown output show each such control character as a visible escape. The unit tests of `src/text.rs`, and of the report and the run of `strata-preflight`, include it too. So the tests have one text of each kind, and one list of the tags that strata writes. |
| `tests/common/sentences.rs` | `common/sentences.rs` reads the sentences of a text and counts their words, as [The style rules](./documentation.md#the-style-rules) count them. It also gives the marks of the comments of a kind of file, and the comment blocks with the number of each line. The tests of the book use it, and `xtask comment-words` includes it. So the tests and the check count a word in one way. |
| `tests/common/code_name.rs` | `common/code_name.rs` holds `name_char`, which tells a character of a name of code: a letter, a digit, or `_`. The tests of the root package use it, and the check of the copies in `xtask` includes it. The check reads a name of Go with it, and a word of a value with it and `-`. So the tests and the check read a name in one way. |
| `tests/common/server.rs` | `common/server.rs` holds a small HTTP server on this machine, which keeps each request that it takes. `serve` answers each request with a function, and `serve_each` gives a list of answers in turn. `read_request` reads the request line, each header, and the body, and `write_answer` writes the form of an answer. The stand-in of `tests/common/stand_in.rs` and the unit tests of `src/api/http.rs` use it. So do the tests of the send of the report, the tests of `strata-preflight`, and the stand-in in `xtask/`. So each package reads the `ApiKey` and the `ProjectUid` of a request in one way. |
| `tests/common/pages.rs` | `common/pages.rs` names each page of the book that a check of `xtask` also reads, such as `LIVE_RUNS_PAGE`. A const names the page from `docs/src/`. The tests of the root package use it, and `xtask` includes it. So the tests and the checks keep one path of each page. |
| `benches/` | `strata-benches`, a package of its own in the workspace: see [The benchmarks](#the-benchmarks). `src/` holds the generator of the input, and each other `*.rs` file is a benchmark. |
| `crates/strata-knurl/` | The adapter for knurl, a package of its own: see [The knurl adapter](../automation/knurl.md). |
| `observer/` | `strata-observer` is a Go program in its own module: see [The checks of the observer](./observer.md) and [The server of the observer](./observer-api.md). `main.go` holds the command line, and `main_test.go` holds its tests. `internal/docs`, `internal/media`, `internal/runner`, `internal/baseline`, `internal/seed`, `internal/model`, `internal/check`, `internal/kube`, `internal/alert`, `internal/api`, `internal/web`, and `internal/testkit` are its packages. `scripts/observer-contract.sh` gives them the documents of the binary, and `scripts/observer-playground.sh` runs the observer against the stand-in. `just observer-build` writes the static binary at `target/observer/strata-observer`. `just lint` and `just test` check the module. |
| `examples/live/count-requests/` | A small Go program in a module of its own, with the standard library only. It runs a command and sends each request of the command on to Palette. It writes one line for each request, with no query and no key. `examples/live/observer.sh` uses it to count the requests of a cycle of the observer. `just lint` and `just test` check the module. |
| `deploy/observer/`, `scripts/ci/observer-records.sh` | The manifests and the Dockerfile of the observer, with the components `pods/` for the read of the pods and `alerts/` for the alerts. See [The image and the manifests of the observer](./observer-deploy.md). The script writes the records of the observer as Secrets. `.github/workflows/observer-image.yml` builds and signs the image. `tests/observer_deploy.rs` ties the manifests to the code of the observer. |
| `crates/strata-preflight/` | `strata-preflight`, a package of its own in the workspace: see [How preflight works](../internals/preflight.md). `catalog.rs` and `rules/*.yaml` hold the catalog, and `jq.rs` holds the jq engine. `curl.rs` holds the start of a `curl` to Palette, for a line to run by hand. `world/` holds the world. `confidence.rs` and `evidence/runs.yaml` hold the confidence and the ledger, and `fixture.rs` and `rules/fixtures/` the fixtures of the tests. |
| `crates/strata-preflight/src/rule/` | `rule/` holds the rule format: `mod.rs` holds the rule and the catalog, `check.rs` the four kinds of check, and `validate.rs` the checks of the loader. |
| `crates/strata-preflight/src/probe/` | `probe/` holds the checks. `mod.rs` runs a check, and `backend.rs` holds the backends. `palette.rs` and `exec.rs` run a check of Palette and of a command. `outcome.rs` holds the answer. |
| `crates/strata-preflight/src/run/` | `run/` holds the run: `mod.rs` holds the run, `watch.rs` the watch, `verbose.rs` the lines of `--verbose`, and `rules.rs` the listing of the rules. |
| `crates/strata-preflight/src/report/` | `report/` holds the report, and `html.rs` the page. In `report/`, `mod.rs` holds the document, `scorecard.rs` the counts, and `label.rs` the word, the color, and the class of a label. `terminal.rs` and `markdown.rs` hold the text forms, and `reproduce.rs` holds the lines to run by hand. |
| `crates/strata-preflight/tests/` | `tests/closed_set.rs` of the package makes sure that each closed set of the rule format gives the text that serde writes, with the checks of `tests/common/closed_set.rs`. `tests/cli.rs` and `tests/catalog.rs` of the package serve a stand-in for Palette with `serve` of `tests/common/server.rs`. |
| `crates/strata-report-endpoint/` | `strata-report-endpoint`, a package of its own in the workspace: the service that takes the report of the unknown values. `accept.rs` checks a request, and `limit.rs` limits the rate. `digest.rs` keeps the hash of each report that the service took, and `merge.rs` merges a report into the issues. `tracker.rs` writes to GitHub, and `server.rs` holds the rules and the loop. No release carries it: see [The endpoint of the report](./report-endpoint.md). |
| `fuzz/` | `strata-fuzz`, a package of its own in the workspace: the fuzz targets and the property tests of `strata`, `strata-preflight`, and `strata-report-endpoint`, see [The fuzzing](#the-fuzzing). `src/` holds one module for each part, such as `mask.rs`, and `support.rs` holds what the targets share. `src/__fuzz__/<module>__<test>/` holds the corpus and the crashes of one target. The package has no code outside its tests. |
| `fuzz/src/seed.rs`, `fuzz/src/seed/`, `fuzz/src/lib.rs` | `seed.rs` holds the table of the targets, their seed corpus, and `Case`, the one shape of a regression case. `seed/catalog.rs` holds the seeds that come from the catalog of `strata-preflight`, and `seed/downloads.rs` the downloads of a profile version. `seed/regressions.rs` holds the regression cases. `seed/corpus.rs` writes the files of the corpus, and holds the checks of them. `lib.rs` includes `tests/common/palette.rs`, `tests/common/answer.rs`, and `tests/common/download.rs` with `#[path]`. So the fuzz package has no second list of the routes, check of an answer, or writer of a download. |

`api/palette/tests.rs`, `candidate/tests.rs`, and `error/tests.rs` hold the unit
tests of their directory. In `crates/strata-preflight/src/`, `probe/`, `report/`, `rule/`,
`run/`, and `world/` each have a `tests.rs` for the same job.

A new read of Palette goes in `api/palette/`. A new command gets a module in
`ops/`. A new field of a record goes in `snapshot/`, outside the root unless it
is content: see [What the root does not cover](../internals/hashes.md#what-the-root-does-not-cover).

A new command that reads Palette takes `--project` and `--project-name`. Add it
to `READS_PALETTE` in the unit tests of `src/cli/args.rs`, and to `commands` in
`tests/projects.rs`. Add a command that reads no Palette to `READS_NO_PALETTE`
in the two files. The tests of each file fail on a command that its two lists
do not name.

## Where a script goes

| Who runs it | Directory | Examples |
| --- | --- | --- |
| A user, in a pipeline | `scripts/ci/` | `install-strata.sh`, `merge-gate.sh`, `verify-report.sh` |
| A maintainer, for the repository | `scripts/dev/` | `build-book.sh`, `deny-list.sh`, `fuzz.sh`, `merge-group-verify.sh`, `set-version.sh`, `tag-release.sh` |
| A maintainer, for one crate or one example | beside that crate or example | `examples/live/`, `crates/strata-knurl/scripts/` |

A script in `scripts/ci/` is a product: a page under Automation documents it, and
`tests/ci_scripts.rs` tests it. A script beside a crate or an example is a
harness for that one thing, and a `just` recipe runs it.

`sign-blobs.sh` in `scripts/ci/` is the exception. The release workflow runs it
from the checkout of the tag, and no release carries it. `tests/ci_scripts.rs`
tests it with a stand-in `cosign`.

Each reusable workflow in `.github/workflows/` and each job of
`examples/ci/gitlab/strata.yml` wraps one script or one command. When that
script or command gets a new option, `tests/ci_scripts.rs` fails until the
table `WRAPPERS` names it. For each option, the table gives an input and a
variable, a value that the workflow sets, or the reason to omit it.
The same test file checks that a script passes the options of `verify` and
`behind` that a pipeline sets.

`tests/workflows.rs` runs the `run` script of each such step with a stand-in for
the tool, because `act` is not in every container. The expressions of GitHub
(`${{ ... }}`) do not run there. It also runs the first step of each workflow
that takes `strata-version`, with each required input empty.

`tests/ci_scripts.rs` also runs the install lines of the GitLab drop-in, as a
job runs them. A stand-in `curl` serves the release, and the test gives no
token. It also runs each job that reads `STRATA_RECORDS`, with no value and
with a pattern, and `strata-comment` with no `STRATA_A` or `STRATA_B`.

The development tooling is the `xtask` crate. A `just` recipe wraps each command
that the book and the examples need, and `cargo xtask <command>` runs the same
command directly. `cargo xtask` with no command prints its usage and exits `2`. The alias is in
`.cargo/config.toml`, and the crate reaches no release.

## The tests

`just test` runs seven commands, one after the other:

- `cargo test`
- `cargo test -p strata-preflight`
- `cargo test -p strata-tui`
- `cargo test -p xtask`
- `cargo test -p strata-benches`
- `cargo test -p strata-fuzz`
- `cargo test -p strata-report-endpoint`

The workspace builds only the root package by default. So `cargo test` alone
does not run the tests of `xtask`, which hold the routes of the stand-in for
Palette. It does not run the tests of the generator of the benchmarks or the fuzz
targets either. When one test fails, `just test` stops and exits with a code that
is not zero. CI runs `just test`, so CI runs the tests of the stand-in, of the
benchmarks, and of the fuzz targets with the others.

`cargo test` runs:

- the unit tests
- the library tests against `MemoryApi`, a Palette API in memory
- the tests of the binary over fixtures with the shape of the API responses
- the tests of the scripts in `scripts/` and `examples/live/`, with stand-ins
  for `gh` and `tofu`, and for a `jq` older than 1.7
- the fuzzing in `tests/fuzz.rs`

`cargo test -p strata-fuzz` runs the fuzz targets and the property tests of
[The fuzzing](#the-fuzzing).

No test uses the network.

### The tests send no report

The release names the address of the endpoint of the report. A run of strata with the setting
`STRATA_REPORT=1`, or with a saved answer of yes, posts to that address. These rules stop it:

- A test starts strata with `strata_command` of `tests/common/mod.rs`, and gives the binary to a
  script with `give_strata`. Both set `STRATA_REPORT=0`, and set `STRATA_REPORT_URL` to an address
  that refuses a connection. The environment has priority over `~/.palette.env` and over a saved
  answer. `strata_bin` is private, and a test fails on a file that names the binary itself.
- A test that sends sets `STRATA_REPORT=1`, and sets `STRATA_REPORT_URL` to its stand-in endpoint.
- A test of the address that the release names removes both variables. It sends each request that
  leaves the machine to a stand-in proxy with `through_proxy`. The proxy refuses the request, so no
  address receives it, also when the code is wrong. The tests for `CI` and for `--offline` do this.
- A script of this repository that runs strata sets `STRATA_REPORT=0`, or it sources
  `examples/live/lib.sh`, which sets it. A test fails on a script that does neither. The runner of
  the book gives each step the address of its stand-in endpoint. The drop-ins in `scripts/ci/`
  and `examples/ci/` obey the settings of the user.

### The tests get no git setting of the machine

Git reads `GIT_CONFIG_COUNT` and `GIT_CONFIG_PARAMETERS` after the config of a repository, so
their settings win. A session container sets its git user with them. With these rules, git gets
no setting of the machine:

- A test starts git with `git` or `isolate_git` of `tests/common/`. `isolate_git` sets
  `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_SYSTEM` to `/dev/null`, and gives one author. It also
  removes each variable whose name starts with `GIT_CONFIG`, such as each `GIT_CONFIG_KEY_<n>`.
  A test that gives such a variable on purpose gives it after the call.
- The runner of the book includes `tests/common/git.rs` with `#[path]`, and gives each step the
  same settings. A chapter adds only the dates of its commits.
- A live script that makes a repository calls `isolate_git NAME` of `examples/live/lib.sh`. It
  gives the same settings, with the author `NAME`.
- A test fails on another file of the tests, of xtask, or of `examples/live/` that sets
  `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`, or the name of an author.

### The waits of the live scripts in a test

`tests/live_scripts.rs` runs a script of `examples/live/` with a stand-in for each tool. The
stand-in `sleep` returns at once, so a test does not wait for the seconds of a live run. With
these rules, a test gives the same result on each run, on a fast machine and on the runner of CI:

- A wait that counts its looks ends in less than a second. On a test machine, the 30 looks of a
  wait took 54 ms. So a count of looks limits a wait only when its state comes from an earlier step.
- A wait for a process that runs in the background has a limit of time. `pf_start` of `lib.sh`
  waits 30 seconds for the line `Forwarding from` of `kubectl port-forward`. In `observer.sh`, each
  look for the observer that runs in the background waits up to 5 seconds in the stand-in `curl`.
- `FAKE_PORT_FORWARD` of `tests/common/mod.rs` stands for each port-forward. It can print its line
  half a second late, or end with no line. A test shows that each step still gets the right result.
- A step that fails shows its output in the log of the test. The test prints the files `<id>.out`
  and `<id>.err` of each check that failed, and the harness shows them when the test fails.

### The stand-in of strata in a live script test

A stage of `tests/live_scripts.rs` gives the script a stand-in for strata in `STRATA_BIN`. The
stand-in answers each command line from the rules of the test. It refuses the two old names of
`list --detail` that
[release 0.35.0 removes](../reference/compatibility.md#release-0350-changes-that-need-action)
(#862). As strata does, it gives the exit code `2` and the text `unexpected argument`. It takes
each other call, and gives the exit code `0` and no output when no rule matches. So it cannot
show that strata takes a command line.

The stage also gives the binary of the tests in `REAL_STRATA`, with no send of the report. A
stand-in can give a call to that binary, which asks a stand-in Palette. The test of
`slash-several` of `registry-kinds.sh` does this (#916).

### The fuzzing

Two kinds of test send hostile input to strata. `tests/fuzz.rs` sends random
input from a generator with a fixed seed. The package `fuzz/` sends bytes that a
fuzzer chooses from the code that each input reaches. The first kind finds a
fault in a command. The second kind finds a fault deep in a parser.

#### The random input of `tests/fuzz.rs`

`tests/fuzz.rs` sends random and hostile input to each entry point that reads a
ref, a file, a directory, or an answer from Palette. The cases are:

- refs of punctuation, and text that is not ASCII
- records of junk bytes
- a path that names a directory
- API answers with the right keys and the wrong types
- the binary itself with random arguments, against an address that refuses the
  connection

The run of the binary gives junk to each command that the help of strata lists,
except `preflight`, which runs another binary. Each case has a home of its own,
and no setting of the machine that names a project or a tenant. So a case
never reads the `~/.palette.env` of the person who runs the tests.

One property holds everywhere: strata answers, or it errors with a kind and
exit `2`. It never panics.

The generator is deterministic, so a failure repeats. Each case names its seed,
and a seed runs alone:

```bash
STRATA_FUZZ_SEED=1337 cargo test fuzz::
```

The default seed is fixed, so each run of CI fuzzes the same cases. Give a new
seed to look for more.

One test measures itself, because a fuzz test that stops reaching the code it
fuzzes still passes. `a_profile_of_junk_gives_a_record_that_round_trips`
fails when 50 or fewer of its 2000 cases build a record.

#### The targets of `fuzz/`

`fuzz/` is the package `strata-fuzz`. It holds one fuzz target for each parser
of text from a user or from Palette, and the property tests. A target is a test
that calls `bolero::check!`. [bolero](https://github.com/camshaft/bolero) runs it
with one of two engines:

- `cargo test` runs the target on stable Rust. It reads each file in the
  `crashes` and `corpus` directories of the target, and then it tries random
  bytes for one second.
- `cargo bolero` runs the same test under libFuzzer on nightly Rust. libFuzzer
  sees which code an input reaches. It changes the inputs that reach new code.
  So it finds the input that passes the next check of a parser.

So `just test` runs each target on its corpus on every push, and a scheduled job
fuzzes each target for a fixed time. A target calls the public API of `strata`,
`strata-preflight`, and `strata-report-endpoint`. The API does not grow for a target. A private parser,
such as the mask or a read of the log of the unknown values, runs through the public read that
calls it.

The first column of each table is the name of the test, with the module of
`fuzz/src/` before it. A target reads bytes. A target that reads text skips an
input that is not UTF-8. An error with a kind is an answer of strata, and it is
not a fault. A panic is the only fault.

| Target | Input | What the target makes sure of |
| --- | --- | --- |
| `candidate::a_candidate_file_loads_as_the_candidate_it_writes_or_is_refused_with_a_kind` | A candidate file | The parse and the check give a candidate or an error with a kind. The YAML of a candidate that loads loads as the same candidate. |
| `canon::any_text_has_a_stable_canonical_form_as_values_and_as_a_manifest` | YAML text | The text is the values and the manifest of a pack. The record is the same each time. The canonical text of the values is YAML, and it gives the same hash when strata reads it again. A key of more than 1024 characters is the exception: YAML cannot read it again. |
| `download::a_download_of_a_profile_gives_the_archive_of_each_pack_or_is_refused_with_a_kind` | The file of the download of a profile version | Strata reads the gzip, the tar, the two lists, and the archive of each pack, or refuses the file with a kind. A file gives the same download each time, and each file of an archive has a digest. |
| `mask::a_draft_pack_keeps_no_secret_in_clear_and_nothing_else_changes` | YAML text | The read of a draft masks the text. Each secret that a schema names has the mask, and no other value changes. A second mask changes nothing. The read of a published version gives the same text. |
| `mask::a_saved_cluster_keeps_no_password_of_its_group_values_in_clear` | YAML text, or JSON | `RawCluster::save_dir` masks each password in the values of a cluster group, also under a key that is not text. The directory loads again, and a second save changes nothing. |
| `mask::a_saved_profile_keeps_no_password_of_its_pack_values_in_clear` | YAML text, or JSON | `RawProfile::save_dir` masks each password in the values of a pack of a published profile, in the profile and in `packs/manifests`. It masks a value also under a key that is not text, or saves no file. The directory loads again, and a second save changes nothing. |
| `mask::a_saved_profile_keeps_no_value_of_a_secret_of_its_manifests_in_clear` | YAML text, or JSON | `RawProfile::save_dir` masks each value of `data` and `stringData` of each Secret in the content of a manifest, at each depth, or saves no file. The manifest keeps its digest when its content stays. When the mask changed the content, the entry and the reference of the template get the mask over each field that holds the digest. A second save changes nothing. |
| `reference::the_text_of_a_ref_parses_as_a_ref_that_prints_the_same_text` | A ref | The text of a ref parses as a ref, and the text that the ref prints parses as the same ref. |
| `reference::the_version_order_is_a_total_preorder` | Three versions, apart by a NUL byte | The version order is reflexive, reverses with its arguments, and is transitive. |
| `record::a_record_file_holds_what_each_record_holds_or_is_refused_with_a_kind` | A record file | The read gives a record or an error with a kind. A record writes and reads again with the same root. It compares equal to the record that strata read, in each part of the comparison and in each renderer. |
| `record::a_comparison_writes_the_document_it_reads` | A `strata-diff/1` document | Strata reads the document or refuses it with a kind, and writes the same document again. |
| `record::a_raw_directory_of_a_profile_builds_a_record_or_is_refused_with_a_kind` | The files of a raw directory of a profile, in the order of their names, apart by a NUL byte | The directory loads and builds a record, or it gives an error with a kind. |
| `record::a_raw_directory_of_a_cluster_builds_a_record_or_is_refused_with_a_kind` | The files of a raw directory of a cluster, in the order of their names, apart by a NUL byte | The same, for each profile that the cluster applies. |
| `behind::a_behind_report_is_the_since_of_a_run_or_is_refused_with_a_kind` | A `strata-behind/1` document, the file that `--since` names | `BehindReport::load` gives a report or an error with a kind. The JSON that `--json` writes for the report loads as the same report. The report is the `--since` of a run of `behind` on one record. A pin of the run names as arrived each newer version that the report does not know for its pack and registry. Each renderer shows the run. |
| `palette::an_answer_of_palette_of_any_shape_gives_a_record_or_an_error_with_a_kind` | A JSON document | Each request answers with the document. Each ref, each listing, and each read of one object gives a record or an error with a kind. |
| `palette::an_error_of_palette_is_read_as_a_refusal_or_gives_an_error_with_a_kind` | The status of an HTTP error in two bytes, and its body as text | Each request answers with the error. No read gives a record, and no `--validate` question accepts. Each validate route reads the body as its table of codes says. The class of the error follows the rule of the retry. |
| `config::a_lookup_of_settings_gives_a_config_that_hides_its_key_or_is_refused_with_a_kind` | Lines of `NAME=value` | The lines are the lookup of `Config::from_lookup`. It gives a config or an error with a kind. The key is the first key of the lines, the address has no trailing slash, and the debug form shows no key. The reader of the file `~/.palette.env` is private and reads the home of the person, so no target runs it. |
| `report::a_request_body_is_refused_with_a_status_or_is_a_report_that_writes_as_itself` | The body of a request to the endpoint of the report | The check gives a report or a refusal with the status 400, 413, 415, or 422. A report that it takes passes the check of the library, and it writes as a body that gives the same report. |
| `unknown::a_log_of_unknown_values_gives_a_report_that_the_endpoint_takes_or_is_refused_with_a_kind` | The log of the unknown values, `strata-unknown.jsonl` | `ops::unknown_report` calls the private read that stops at the first line that is not valid. `ops::send_unknown_report` calls the private read that skips such a line, and then posts. The report of a valid log counts each line, and the endpoint takes each part of 100 entries of it. The send has no address, so it fails before a connection and marks no line. A send of a log with no valid line posts nothing, and names the lines that are not valid. The first of them is the line that the report refuses. |
| `unknown::an_answer_file_gives_a_choice_that_it_keeps_and_only_the_yes_sends` | The file of the answer to the question of the send, `strata-unknown.answer` | `read_answer` gives a choice only for the text of a choice, with blank space around it. Only the yes sends the report. With another text, a run in a terminal asks again. The file that `keep_answer` writes for the choice reads as the same choice. |
| `preflight::a_rule_file_loads_as_the_section_it_writes_or_is_refused_with_a_kind` | A rule file | The file loads or gives an error with a kind. A section that loads writes as YAML that loads as the same section. |
| `preflight::a_jq_program_compiles_and_runs_or_is_refused_with_a_kind` | A program, a NUL byte, and a JSON input | The program compiles with and without `$item`, and it reads as a template. It runs when it has no word that loops, because jq has no step limit. |
| `preflight::a_world_file_gives_the_document_of_a_run_or_is_refused_with_a_kind` | A world file, as a fixture and as the body of a create | The file loads or gives an error with a kind. A world gives the document of a run for a new cluster and for an existing cluster. An existing cluster has an error exactly when its entity, or its `metadata`, is neither an object nor `null`. |

The five properties hold for any input. A decoder builds the document of each
test from the bytes: a tree of YAML values, or a version. So the document is
always valid, and the same bytes give the same document.

| Property | The test |
| --- | --- |
| The root does not change when the order of the keys changes. | `properties::the_root_does_not_change_when_the_order_of_the_keys_changes` |
| The comparison of two records of one profile is empty. | `properties::the_comparison_of_two_records_of_one_profile_is_empty` |
| The canonical form and the mask are idempotent. | `properties::the_canonical_form_is_idempotent` and `properties::the_mask_is_idempotent_and_leaves_no_secret_in_clear` |
| The version order is a total preorder. | `properties::the_version_order_is_a_total_preorder` |
| A record written and read again gives the same root. | `properties::a_record_written_and_read_again_has_the_same_root` |

The version order is a total preorder: two spellings of one version, such as
`1.0.1` and `1.0.1+2`, compare equal.

#### Run a target

`cargo bolero` needs a nightly toolchain and the `cargo-bolero` command:

```bash
cargo install cargo-bolero --version 0.13.5 --locked
rustup toolchain install nightly
```

```bash
just fuzz-list                              # the name of each target and property test
just fuzz reference::the_text_of_a_ref 10m       # one target, for 10 minutes
FUZZ_TOOLCHAIN=nightly-2026-09-01 just fuzz mask::a_draft_pack
```

The first argument of `just fuzz` is the name of a test, or the start of one
name. The recipe stops with the list of names when two tests start with the
argument. The second argument is a duration, and the default is 60 seconds. The
script `scripts/dev/fuzz.sh` runs `cargo bolero test` with the `fuzz` profile of
`Cargo.toml`, and a limit of 64 KiB for an input.

A run that finds nothing exits with `0`. Run the same test with `cargo test` to
see the corpus alone:

```bash
cargo test -p strata-fuzz reference::
```

The random bytes of `cargo test` are different on each run. A failure prints
`BOLERO_RANDOM_SEED=<n>`, and the same variable repeats the run:

```bash
BOLERO_RANDOM_SEED=183116997329908360160763470704180534434 cargo test -p strata-fuzz palette::
```

#### The corpus

A target has up to two directories in `fuzz/src/__fuzz__/<module>__<test>/`.
bolero reads them, and nothing else:

- `corpus/` holds the inputs that a fuzzer starts from. The fuzzer adds the
  inputs that reach new code.
- `crashes/` holds a regression case: an input that made the target fail.
  `cargo test` runs it first. A target that never failed has no `crashes/`
  directory, because Git keeps no empty directory.

`just fuzz-seed` writes the seeds into `corpus/`. A seed is a real input. It is a
file of `examples/`, a rule of the catalog of `strata-preflight`, or a file or an
output of this book. It can also be a report of `behind` that
`just observer-contract --write` writes for the tests of the observer. A seed can also be a
document that the library builds from them. Such a document is a record, a line of
the log, or a file of the answer.

The name of a seed file is a hash of its bytes, so a second run changes no file.
The recipe writes only a seed that the corpus does not hold, and it removes no
file. So a file that a fuzzer added stays. The recipe runs
`just examples` first, because it reads the profiles and the cluster that
`just examples` builds. `.gitattributes` marks the corpus as `-text`, so Git
keeps each byte of a seed, also a line ending.

A document that strata writes names the version of the build. A seed names the
fixed version `SEED_VERSION` of `fuzz/src/seed.rs` in its place. So a release
changes no seed, and `just version` does not touch the corpus.

Run `just fuzz-seed` after a change to the source of a seed, and commit the files
that it writes. Such a change is a change of a schema, of a case in
`fuzz/src/seed.rs`, or of a file that a seed reads. A file of `examples/`, a rule
of the catalog, and an output of this book are such files. `just docs-check` fails
when the corpus does not hold a seed that `just fuzz-seed` writes. The message
names the path of each file.

The check is the test
`seed::corpus::the_corpus_holds_each_seed_that_the_writer_gives`. It reads the
profiles that `just examples` builds, so `just test` does not run it. The job
`docs` of CI runs `just docs-check`. The test
`the_check_of_the_corpus_names_each_stale_seed_and_the_write_makes_the_corpus_current`
shows that the check finds a seed that the corpus does not hold, or holds with
other bytes.

Two tests keep the seeds useful. The first makes sure that each target is a test
of its module. The second runs each seed. At least one seed in three must reach
the code of its target, and each regression case must pass. A change of a schema
id that makes the seeds useless fails the second test, with the name of the
target.

`cargo bolero reduce` removes the inputs of `corpus/` that add no coverage. A
maintainer runs it for a target, and commits the files that remain. A reduce can
remove a seed too, so run `just fuzz-seed` after it. Do not commit
the whole corpus that a long run grows. A small corpus keeps `just test` fast.

#### A crash

libFuzzer writes the input that fails to `crashes/`, and the command exits with a
code that is not zero. A crash is a bug of strata, unless the check of the target
is wrong. Make the fix in four steps:

1. Run `cargo test -p strata-fuzz`. The file in `crashes/` makes the target fail.
2. Fix strata, or the check of the target.
3. Write a unit test that fails without the fix. [Write the code](./code.md#tests)
   gives the rule.
4. Keep the file in `crashes/`, with a name that says what it found.

The tracked regression case of the mask is an example. Its file is
`wave-3-mask-slices-a-char`. The mask of a draft cut the values of a user at a
byte that is not the start of a `char`. The text `{{ .spectroévar.x }}` showed
it. The test `a_draft_value_with_a_non_ascii_variable_name_is_masked_and_does_not_panic`
in `fuzz/src/mask.rs` states the same case in words.

#### The scheduled run

`.github/workflows/fuzz.yml` runs each target of `just fuzz-list` once a week, on
Monday, and on demand. A person starts it from the Actions page of the
repository with the input `time`, and the default is `10m`. Each target is a job
of its own, on nightly Rust.

A crash fails its job. The log shows the crash as base64 text, and the run
summary has the same text with the steps to repeat it. The artifact `new-files-<n>`
of the job holds the crash and the inputs that reached new code. No pull request
runs this workflow. It needs a nightly toolchain and ten minutes for each
target.

#### Add a target

1. Write a function in a module of `fuzz/src/`. It takes `&[u8]` and returns
   `true` when the input reached the code that the target fuzzes.
2. Write a test in the same module with a name that is a sentence. The test calls
   `bolero::check!().for_each` and your function.
3. Add the target to the table `TARGETS` of `fuzz/src/seed.rs` with a function
   that returns its seeds.
4. Run `just fuzz-seed`, and then `just test` and `just docs-check`.
5. Add the target to the table of this section.

A property test does not read a corpus. Write it in `fuzz/src/properties.rs` with
the decoder of that file.

## The benchmarks

`benches/` is the package `strata-benches`. Its benchmarks measure the time of the steps on the main
path of strata. The input has the size that Palette permits: 200 packs and 200 manifests in one
profile, and a fleet of up to 1000 clusters. The benchmarks measure time. They do not measure memory.

A benchmark is not a test. `just test` does not run it, and no check fails on a time.

```bash
just bench                       # each benchmark, with the default measure time of criterion
just bench canon_root/build/200  # the benchmarks whose name holds the text
just bench-short                 # a short measure time: the command of the CI job
```

`just bench` prints one block for each benchmark. The line `time:` gives three values for the time of
one run: the lowest estimate, the best estimate, and the highest estimate. The best estimate is the
one to read.

### What each benchmark measures

| File | Benchmark | What it measures |
| --- | --- | --- |
| `benches/record.rs` | `canon_root/build/1_packs`, `50_packs`, `200_packs` | The record of a profile of that many packs with no manifest, from the responses of Palette. It covers the canonical form of the values of each pack, the hashes, and the root. |
| `benches/record.rs` | `canon_root/content_digest/200_packs` | The content digest of a record of 200 packs. |
| `benches/record.rs` | `snapshot/from_raw/200_packs_200_manifests` | The record of the largest profile that Palette takes, from the responses of Palette. |
| `benches/compare.rs` | `compare/identical`, `compare/one_change`, `compare/every_pack` | The comparison of two records of 200 packs and 200 manifests. The records are the same, or one pack moves to the next version, or each pack moves and each manifest changes. |
| `benches/render.rs` | `render/terminal/summary`, `render/terminal/full`, and the same for `markdown` and `json` | Each renderer on the comparison with a change in each pack, without `--full` and with it. The JSON renderer adds the field `unified` to the document with `--full`. |
| `benches/fleet.rs` | `verify/1_clusters`, `100_clusters`, `1000_clusters` | `strata verify` of one record for each cluster, against an in-memory Palette. The time includes the read of each record file. |
| `benches/fleet.rs` | `consumers/1_clusters`, `100_clusters`, `1000_clusters` | `strata consumers` of a profile version that each cluster of the fleet runs. |
| `benches/resolve.rs` | `resolve/load/200_layers` | The read and the check of a candidate file of 200 layers. |
| `benches/resolve.rs` | `resolve/resolve/200_layers` | The resolve of those layers against the registry. |
| `benches/preflight.rs` | `preflight/full_catalog` | The jq engine of `strata-preflight` over the full catalog, for the entity of one create. The run has no Palette and no cloud, so the benchmark runs only the rules of the tier `static`. |

### The input

The generator is the library in `benches/src/`. It reads the real packs in `examples/packs/` and
tracks no large file of its own. It makes the same input on each run.

- A profile takes the five real packs in turn: the OS, Kubernetes, the network, the storage, and an
  add-on. After five packs, it takes the next version of each pack. So the values have the sizes and
  the shapes of real values.
- A manifest is a config map of 40 keys. The first packs of a profile hold the manifests.
- A change moves a pack to the next version of the same pack, with the values, the digest, and the
  uid of that version.
- A cluster of the verify fleet runs the OS, Kubernetes, and storage packs. A cluster of the
  consumer fleet states the profile that it runs, and no pack.
- Palette is `MemoryApi`. No benchmark uses the network.
- `tests/common/palette.rs` names the routes. The tests and the fuzz package use the same file, and so do the tests of `strata-preflight`.

Each benchmark checks its input before it measures. A change of strata that makes the input fail
stops the benchmark with a panic, and not with the time of an error path.

### The times on the CI runner

The job `benchmarks` of CI runs `just bench-short` on a runner of GitHub, and prints the times in its
log. The runner is a shared machine, and the speed of one runner differs from the speed of another.
So the table gives a range: the lowest and the highest best estimate of three runs of the job,
rounded to two digits. The input is the profile of the size that Palette permits.

| Step | Input | Time |
| --- | --- | --- |
| The record, with the canonical form and the root | 1 pack | 32 to 60 µs |
| The record, with the canonical form and the root | 50 packs | 29 to 49 ms |
| The record, with the canonical form and the root | 200 packs | 120 to 200 ms |
| The record, with 200 manifests | 200 packs | 130 to 220 ms |
| The comparison of two records | no change | 85 to 130 ms |
| The comparison of two records | one pack changes | 87 to 130 ms |
| The comparison of two records | each pack changes | 170 to 260 ms |

The time of a record grows with the size of the values, because strata parses and hashes each text.
The time of a comparison grows with the number of packs that differ. Use the table to see the order
of magnitude. To see a change of the code, use [a comparison of two commits](#compare-two-commits)
on one machine.

When a benchmark is slow, criterion warns that it cannot complete 10 samples in the measure time. The
warning is not an error. The job fails only when a benchmark does not build or panics.

### Compare two commits

criterion keeps the results of a run in `target/criterion/`, under the name of a baseline. Save a
baseline at the first commit. Then run the benchmarks at the second commit against that baseline:

```bash
git switch --detach <first commit>
just bench --save-baseline first
git switch --detach <second commit>
just bench --baseline first
```

For each benchmark, criterion prints the change of the time, and says if the change is significant.
Do not run `cargo clean` between the two runs, because it removes the baseline. Run both on one
machine, with no other heavy work. The time of one machine does not compare with the time of
another machine. To save time, add `--warm-up-time 1 --measurement-time 3` to both commands.

## Continuous integration

`.github/workflows/checks.yml` holds every check. The `ci` workflow runs it on each push to
`main`, on each pull request, and on each merge group of the merge queue. The release workflow runs
it before it builds a binary:

| Job | Runs |
| --- | --- |
| lint and test | `just lint`, `just comment-words HEAD^1`, `just test`, `just library-example`, `just examples`, `just observer-contract`, `just observer-manifests`, `just observer-manifests-pods`, and `just observer-manifests-alerts` |
| docs | `just docs-check`, `just docs-lint`, and `just docs`, which fails when mdbook prints a warning |
| build | the Linux musl binary, with the step that a release uses |
| the lowest Rust version | `cargo check --workspace --all-targets` with the `rust-version` of the workspace in `Cargo.toml`, so the number a reader trusts is the number CI builds with |
| benchmarks | `just bench-short`: each benchmark of [The benchmarks](#the-benchmarks), with a short measure time |

`ci` adds four jobs of its own. `deny list` scans each tracked file and its
path for the names that the public tree must not hold: see
[The deny list](#the-deny-list). `Gate` needs the checks and `deny list`, and
does no other work. It is the one check run that the verify reads: see
[How a change lands](./changes.md#the-verify). `publish the book` needs the
same two jobs and runs only on `main`, so the site is a build that every check
passed. The `docs` job builds the book once and passes it to the publish job, so
no job builds it twice.

`verify of the merge group` runs only on a merge group. It sets `riff/verify` on
the merge group commit from the status of the head commit: see
[The verify of a merge group](./changes.md#the-verify-of-a-merge-group).
[What runs on a merge group](./changes.md#what-runs-on-a-merge-group) names each
job that a merge group runs or skips.

No job that `Gate` needs runs `just adapter-test`, and no recipe of such a job
runs it. `tests/workflows.rs` reads the `just` steps of each such job, of each
workflow that it calls, and of each action of `.github/actions/` that it uses.
The test gives each input of an action the value of the `with` of the step, or
else the default of the input. No workflow and no action names the recipe or
the package of the adapter. The adapter needs knurl, a private repository. No
job of CI builds or tests the adapter: see
[The knurl adapter](../automation/knurl.md#test-it).

The checks are a workflow of their own because a caller cannot grant a called
workflow more than it has itself. `publish the book` needs `pages: write`, which
a release does not have. A release that called a workflow that asked for it
failed before it started.

Run the same recipes in a clean checkout before you push. A file that is not
tracked can hide a failure. The checkout builds into a target directory of its
own: see [A temporary worktree](#a-temporary-worktree).

```bash
git worktree add --detach ../strata-check HEAD
cd ../strata-check && export CARGO_TARGET_DIR="$PWD/target"
just lint && just comment-words && just test && just library-example && just examples && just docs-check && just docs-lint && just docs && just observer-contract
```

### A temporary worktree

Give each temporary worktree its own target directory. Set `CARGO_TARGET_DIR`
to a directory in the worktree, never to the `target/` of the main tree. The
rule is for each command that builds in a worktree. Examples are the clean
checkout above, and a test that must fail without its fix.

Cargo puts a build of the worktree and a build of the main tree in the same
place of a shared `target/`. The build of the worktree is newer than the files
of the main tree, so cargo does not build again in the main tree. The debug
builds of `xtask`, `strata`, `strata-preflight`, and `strata-report-endpoint`
then keep the path of the worktree. After you remove the worktree, `just
docs-check` fails with "No such file or directory" for a fixture under that
path.

```bash
d=$(mktemp -d) && git worktree add -q --detach "$d" HEAD
(cd "$d" && CARGO_TARGET_DIR="$d/target" cargo test -p xtask)
git worktree remove --force "$d"   # also removes the target directory of the worktree
```

When the shared `target/` already holds such a build, `cargo clean` removes it.

### The deny list

The repository is public, so a name in a tracked file, in its path, or in the
target of a tracked symlink is public. The job `deny list` of the `ci` workflow
scans the text and the path of each tracked file for each entry of a deny list.
It also scans the target of each tracked symlink. The list holds the names that
the tree must not hold. The notes of the lead give its classes. The job runs on
each push to `main` and on each pull request.

The list is the secret `STEP14_DENY` of the repository, with one entry on each
line. It is not a file of the tree, because a public file names what it denies.
The owner of the repository sets the secret. Write no entry in a file, a commit,
an issue, a pull request, or a thread.

The step gives the secret to `just deny-list` in a variable of the same name.
The recipe runs `scripts/dev/deny-list.sh`. The script:

- stops the trace of the shell, because a trace prints the value of a variable;
- writes the list to a file under `$RUNNER_TEMP`, and removes the file at the
  end;
- removes each empty line, because an empty pattern matches each line;
- removes the spaces at the two ends of an entry, also a carriage return;
- matches each entry as a fixed string, with no difference of case, in the text
  and in the path of each tracked file;
- reads the target of each tracked symlink, which `git grep` does not read, and
  matches it with the same rules;
- counts a symlink whose target holds an entry as a path that holds one;
- prints the number of tracked files that it scans;
- prints the path and the line number of each hit in a text, or the path alone
  for a hit in a binary file;
- prints the number of tracked paths that hold an entry, and no such path or
  target.

A path that holds an entry is a hit, and the log must not show it. For a hit in
the text of such a file, the script prints `<a path that holds an entry>` in
place of the path. These lines follow the other hits, so their place does not
show the start of the path. The script never prints an entry or the text of a
line. It does not read the commit messages or the body of a pull request.

| The list and the tree | The job |
| --- | --- |
| An entry in the text of a tracked file | Fails. |
| An entry in a tracked path | Fails, and gives the number of such paths. |
| An entry in the target of a symlink | Fails, as for an entry in a path. |
| No entry in a file, a path, or a target | Passes. |
| A list with no entry | Gives a notice that it did not scan, and passes. |

When the job fails, GitHub skips `Gate`, so the verify of a pull request cannot
pass. On `main`, `publish the book` does not run.

The list has no entry before the owner sets the secret. It also has no entry on
a pull request from a fork, because GitHub gives no secret to that run. A person
who holds the list can run the same scan before a push:

```bash
STEP14_DENY="$(cat <file of the list>)" just deny-list
```

The log does not show a path that holds an entry. A person who holds the list
finds each such path with the same match:

```bash
git ls-files -z | grep --null-data -F -i -f <file of the list> | tr '\0' '\n'
```

That match does not read the target of a symlink. This loop finds each tracked
symlink whose target holds an entry. Without `-z`, Git puts quotes around a path
with unusual characters, so the loop reads the index with `-z`, as the script
does:

```bash
git ls-files -s -z | while IFS= read -r -d '' entry; do
  # An entry is "<mode> <object> <stage>", a tab, and the path.
  read -r mode object _ <<< "${entry%%$'\t'*}"
  [ "$mode" = 120000 ] || continue  # 120000 is the mode of a symlink
  if git cat-file blob "$object" | grep -q -F -i -f <file of the list>; then
    printf '%s\n' "${entry#*$'\t'}"
  fi
done
```

Replace each hit with a made-up name, in the text, the path, or the target of a
symlink. See
[The rule of the names](./real-pipelines.md#the-rule-of-the-names). The push of
the branch made the name public, so also tell the lead.

### CodeQL

`.github/workflows/codeql.yml` runs CodeQL on each push to `main`, on each pull
request, and once a week. It analyzes the Rust code, the Go code and the
JavaScript of the observer, and the workflows, with the default queries of
CodeQL. The category of each analysis is `/language:<language>`, as the default
setup of GitHub gave it, so each alert keeps its history. GitHub refuses the
results of a workflow while the default setup is on, so the repository has the
default setup off.

The rule `rust/cleartext-logging` finds a sensitive value that goes to a log,
such as a `println!`, an `eprintln!`, or the message of an `assert!`. It knows a
sensitive value by the name of its variable, its field, or its function. To the
rule, a name with `uid`, `account`, a user name, a user id, or a session id is
account information. Strata prints the uid and the name of each object of
Palette by design. So the rule gave 197 alerts, and most of them named a uid
(#843).

`.github/codeql/rust.yml` gives the analysis of Rust a copy of the rule, in
`.github/codeql/rust/CleartextLogging.ql`. The copy has the same id and one more
tag, `strata`. The config drops each query with that id, and then keeps each
query with the tag. A later filter wins, so the copy stays. The copy has two
changes:

- A name that the rule reads only as account information is no source. A
  secret, a password, an API key, a certificate, and a private value stay
  sources. So the rule still gives an alert when the API key goes to a log.
- The copy does not observe the diff of a pull request. The rule of CodeQL
  does, and in a pull request it then gives only the alerts in the lines of the
  diff. The crate of the test is in no diff.

What the copy omits: an alert for a value whose name the rule reads only
as account information. A session id or a session key is in that set too, and
strata has no such value. A maintainer reads each alert that stays. An alert of
the code that masks a secret, or of a test, gets the reason "false positive" or
"used in tests".

A test of a mask does not print a text that the mask wrote. The name of a
function of the mask, such as `mask_secret`, makes its result a sensitive value.
The rule reads the message of an assert as a log. So a message that printed a
masked text gave an alert, and each new test of the mask gave two (#1096). The
message of such a test names the sample and the key:

- The sample is the text that the test gives to the mask, such as the values of
  a pack.
- The key is the path of the secret in the sample, such as
  `sync.adminPassword`.

The message does not print the masked text, a record, a saved file, or an error
of the mask. An error can quote the text. `kept_in_clear` of
`src/api/mask/tests.rs` writes such a message, and `keys_with` finds the keys in
the sample. The rule reads the message of `assert_eq!`, and not its two values.
So `assert_eq!` of a masked text and the text that the test expects gives no
alert.

The same rule holds for each other test that checks a text for a secret. An
example is a test of `strata-report-endpoint` that makes sure that a refusal
does not repeat a value of the body. The message names the field or the
sample, and does not print the text. A loop over the secrets of such a test
names its variable `clear`, and not `secret`.

The job `the test of the rule rust/cleartext-logging` runs the copy on the crate
that `scripts/dev/codeql-rule.sh crate` writes. Its lines send a uid, the name of
an account, a field `uid`, the result of `name_or_uid`, and the API key to
`println!`. Its asserts send the result of `mask_secret` to a message, and name
the sample and a key in a second message. `assert_eq!` takes the result as a
value. The last assert checks a refusal that holds the API key, and its message
names the field.

Then `codeql-rule.sh check` reads the results. It passes only when they hold one
rule with the id and the tag `strata`, and two alerts. One alert is on the line
of the API key, and one is on the message that prints the result of
`mask_secret`. The results stay in the job, so the alerts of the crate are no
alerts of the repository.

When a release of CodeQL changes the rule, copy the new rule, and keep the two
changes. The pack depends on `codeql/rust-all` at any version, so the copy
builds with the library of the CodeQL that the action runs. When a change of
that library stops the build of the copy, the analysis of Rust and the test
fail.

### Dependency updates

`.github/dependabot.yml` asks Dependabot for pull requests of version updates
each Monday. Each package ecosystem gets one pull request for its minor and
patch updates, and one pull request for each major update.

| Ecosystem | Folders |
| --- | --- |
| Cargo | the workspace at the root |
| Go | `observer` and `examples/live/count-requests` |
| GitHub Actions | the workflows, and each action of `.github/actions/` |
| Docker | `deploy/observer` and `deploy/report` |

Dependabot reads no other package:

- `crates/strata-knurl` needs knurl, a private repository.
- `examples/live/terraform` pins the provider of Spectro Cloud. A new provider
  needs a live run, and the contract run watches its releases.
- `deploy/session` is the image of the riff sessions, and it follows riff.
  When a Go update changes the `go` line of a module, its pull request must
  also change `GO_VERSION` of the image. If not, its checks fail. See
  [The session image](./changes.md#the-session-image).
- `examples/library` and `examples/library-preflight` depend on the root
  package by its path. For them, Dependabot edits the manifests of the root, so
  each update opens a second pull request. `just library-example` builds them in
  CI with each update of the root.

Two pins stay. The test of the order of versions compares strata with the crate
`versions` at one exact release. A new minor release of `bolero` needs the same
`CARGO_BOLERO_VERSION` in `.github/workflows/fuzz.yml`, so Dependabot proposes
only its patch releases.

The security updates of Dependabot are on in the settings of the repository, so
an alert can also open a pull request. Each pull request of Dependabot goes to
the milestone Backlog, so no wave counts it. riff does not take it, so it gets
no `riff/verify`, which the ruleset of `main` needs. So the verify of its merge
group is failure, and the merge queue removes it. An admin merges it past the
queue, with the bypass of the ruleset, when its checks pass.

## A change to how strata reads Palette

The fixtures follow the shapes of the Palette API, but only a real tenant proves
them. A change to cluster refs, consumers, candidates, or the API client also
needs [the live example](./live-example.md). It builds a billable cluster, so it
runs by hand and never in CI.
