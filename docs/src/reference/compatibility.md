# Versions and compatibility

Strata has three interfaces. Each has its own version rules.

## The Rust library

The crate follows semantic versioning over the public API that `cargo doc` shows
under `strata::`. While the version is 0.x, a minor release, such as 0.4 to
0.5, can change that API. A patch release, such as 0.4.0 to 0.4.1, can add to
it. A patch release removes nothing from it, and changes nothing in it. Code
inside the crate, such as the mask of a secret, is not part of the API.

Each release has the tag `v<version>`. The crate builds with Rust 1.88 or later.
The package is `strata-palette`, and Rust code names the crate `strata`. A
dependency names the tag and the package: see
[The library](../automation/library.md#add-the-dependency).

Sixteen sections list the changes that need action. The newest are
[Release 0.43.0](#release-0430-changes-that-need-action),
[Release 0.42.0](#release-0420-changes-that-need-action),
[Release 0.41.0](#release-0410-changes-that-need-action),
[Release 0.40.0](#release-0400-changes-that-need-action),
[Release 0.39.0](#release-0390-changes-that-need-action),
[Release 0.38.0](#release-0380-changes-that-need-action),
[Release 0.37.0](#release-0370-changes-that-need-action),
[Release 0.36.0](#release-0360-changes-that-need-action),
[Release 0.35.0](#release-0350-changes-that-need-action), and
[Release 0.34.0](#release-0340-changes-that-need-action). The older are
[Release 0.33.0](#release-0330-changes-that-need-action),
[Release 0.28.0](#release-0280-changes-that-need-action),
[Release 0.27.0](#release-0270-changes-that-need-action),
[Release 0.26.0](#release-0260-changes-that-need-action),
[Release 0.25.0](#release-0250-changes-that-need-action), and
[Release 0.24.0](#release-0240-changes-that-need-action). They cover the command
line, the documents, the CI drop-ins, and the two libraries.

After 0.25.0, `error::Error` has three new variants: `StaleRecord`,
`ClusterTemplateGoverns`, and `NoCloudConfig`. A `match` on `Error` with no
wildcard arm must name them. `ops::palette_repave` and `api::Palette::cloud_config`
gave `Error::Usage` for these cases, and a caller that matched `Usage` must
match the new variants. `ops::PaletteQuestions` and `ops::check_verifiable` are
new. `ops::verify_with` makes the same check as `check_verifiable`, so its
errors do not change.

After 0.25.0, `error::Error::PackUnavailable` holds its `state` as a
`model::pack_state::PackState`, not as text. Its message and its JSON stay the same.
`ops::ListedProfile::profile_type` is an `Option<Open<ProfileType>>`, not an
`Option<String>`. `Open::as_str` gives the text. `text::plural` is public, and
it takes any type, so it picks a verb or an ending as well as a noun.
`text::schema_json` and `json::value_or_empty_object` are new.

After 0.25.0, `term::color::Paint::resolve` has a second argument,
`term::color::Stream`: `Stdout` or `Stderr`. Give `Stream::Stdout` to get the
behavior of 0.25.0. `api::codes::ValidateRoute::refuses_answer` takes the body
of the error as `&serde_json::Value`, in place of text. Parse the text one time,
and give the value.

After 0.25.0, `ops::RUNNING_STATE`, `ops::ERROR_STATE`, and `ops::DELETED_STATE`
are gone: release 0.26.0 deprecated them, and release 0.27.0 removed them.
`model::cluster_state::ClusterState` names each state, and
`ClusterState::Running.is(text)` replaces `text == RUNNING_STATE`.
`ClosedSet::parse` reads the text of a state.
`closed_set::impl_closed_set` is the public macro `strata::impl_closed_set`. Its
table takes an expression for each text, and a literal is one.

After 0.25.0, `reference::version::compare` follows Semantic Versioning 2.0.0
for two versions that parse: see
[The order of versions](#the-order-of-versions). `reference::version::is_pre_release`,
`reference::version::numbers`, and `reference::version::pick` are new.
`ops::BehindOptions` has the field `pre_release`. A struct literal must set it,
or use `..Default::default()`.

After 0.25.0, `diff::Diff` and `diff::PackDiff` have the field
`version_move: Option<diff::VersionMove>`. A struct literal or a pattern with no
`..` must name it. `diff::VersionMove` is a new enum with the values `Forward`
and `Back`.

After 0.25.0, `content::canonical_json` is public. The fuzz package of strata
calls it. It gives the text that each hash covers. A change to that text moves
the hashes, so a program must not compare it between releases. Read the hashes
of a record instead.

After 0.25.0, `json::set_at` is public. It puts a value at the object keys of a
document, and it never panics. `strata-preflight` calls it.

After 0.25.0, the types of Palette are in the new module `model`. The root of the
crate holds no module of them. Each old path stayed as a `pub use` for one minor
release, and release 0.27.0 removed the old paths. Use the new path:

- `strata::cloud` is now `strata::model::cloud`.
- `strata::cluster_template` is now `strata::model::cluster_template`.
- `strata::conjunction` is now `strata::model::conjunction`.
- `strata::oci_provider` is now `strata::model::oci_provider`.
- `strata::pack_state` is now `strata::model::pack_state`.
- `strata::pack_type` is now `strata::model::pack_type`.
- `strata::profile_type` is now `strata::model::profile_type`.
- `strata::repave` is now `strata::model::repave`.
- `strata::scope` is now `strata::model::scope`.
- `strata::validation` is now `strata::model::validation`.
- `strata::content::layer` is now `strata::model::layer`.

`strata::cluster_state`, which is new after 0.25.0, is `strata::model::cluster_state`
and has no old path. The module `registry` was private, and it is now
`api::registry`. It is not part of the API.

After 0.25.0, these items are no longer public, because no program outside the
crate uses them. Use the public function that reaches each one:

- `candidate::pack_snapshot`: `ops::snapshot_for` reads a `pack:` ref.
- `candidate::warn_preset_options`: `ops::snapshot_from_candidate` and
  `ops::snapshot_from_loaded` give the warning.
- `ops::app_consumers`: `ops::consumers_with` reads an app profile.
- `api::codes::REFUSAL_CODES`: `Error::class` applies the codes.
- `api::Palette::virtual_clusters`, `api::Palette::cluster_search_with_virtual`,
  and `api::SearchedClusters`: `api::Palette::virtual_cluster_search` reads the
  virtual clusters.

After 0.25.0, `ops::expand_records` and `ops::is_pattern` are public. `expand_records`
gives the record files that a command line names, and it gives `Error::Pattern` for
a pattern that no file matches. `api::connect_from_env`, `api::connect_with`, and
`api::project_uid_named` are public. They build the client that `strata` and
`strata-preflight` use, from the environment.

After 0.25.0, `Ref::parse` reads `cluster:<uid>@pending/` as the ref of
`cluster:<uid>@pending`. It read the uid `<uid>@pending`, and that ref printed as
the text of another ref. `Ref::parse` reads `tag:+` and any tag text with no label
as a uid, as it reads `tag:`. It read a set of clusters with no label.

After 0.25.0, the library of `strata-preflight` changes in these ways:

- `rule::release_in_range` orders a release that names three numbers with
  `reference::version::compare`, so `1.0.1-g0123456789ab` is below `1.0.1`. A
  bound must start with a number that parses: `>=4.x` is not a range now.
- `rule::require_release` is new. It gives `Error::Usage` for a release that does
  not parse. The command calls it for `--release`. `rule::release_in_range` still
  puts a release that does not parse in each range.
- `rule::Fix::line` and `confidence::Confidence::text` are new. They give the fix
  line and the confidence text that the three forms of the report write.
- `run::RunInputs` and `run::WatchInputs` have the field `paint: Paint` in
  place of `color: bool`. `Paint::off()` replaces `false`.
- `report::render` and `report::terminal` take `&Paint` in place of `bool`.
- `probe::LiveBackend` has private fields. `LiveBackend::new(palette, no_exec)`
  builds it. It keeps the answer of each request, and it is a `PaletteApi`, so
  `Palette::new(&backend)` reads through it.
- `report::label_for` is gone. `CheckResult::label` gives the word.
- `rule::Tier::name`, `Level::name`, `Severity::name`, and `Status::name` are
  gone. `ClosedSet::as_str` gives the same text, and `Tier::ALL` is the constant
  of the trait. Both need `use strata::closed_set::ClosedSet`, because
  `strata-preflight` does not export the trait. `Tier::parse` is `Tier::from_input`.
- `rule::Check::kind` gives a `rule::CheckKind`, in place of text.
  `rule::Evidence::kind` is a `rule::EvidenceKind`, in place of `String`.
- `world::CLOUDS` is gone. `world::clouds()` gives the same texts in the same
  order, and `world::Engine` names each engine.
- `rule::Catalog::parse_section` compiles each program, and gives `Err` for a
  program that cannot run. `jq::Jq::check` and `jq::Jq::check_template` do the
  same compile.
- `rule::Check::Palette` holds a `rule::PaletteCheck`, with the fields `method`,
  `path`, `body`, `each`, and `expr`. `Check::Palette { .. }` becomes
  `Check::Palette(PaletteCheck { .. })` in a literal and in a pattern. The YAML
  of a rule and `preflight --schema rules` do not change.
- `world::World::to_value` gives a `Result<Value>` in place of a `Value`. It gives
  `Error::Input` when the world has a `clusterUid`, and its `entity` or the
  `metadata` of its `entity` is neither an object nor `null`. Release 0.25.0 gave
  the value. `run::run` and `run::watch` give the same error. Release 0.25.0 ran
  the checks.
- `fixture::load` gives `Error::Input` for a fixture, a base, or a `_patch` that
  is not a JSON object. It gives the same error for a world with a `clusterUid`
  and a `metadata` that is neither an object nor `null`. Release 0.25.0 gave a
  value in these cases. One case panicked: a base or a `_patch` that is not an
  object, in a file with a key such as `_note`.

After 0.26.0, the library of `strata` changes in these ways.
[Release 0.27.0](#release-0270-changes-that-need-action) gives the action for each one:

- `closed_set::unknown` is new. It holds the log of the values that strata does not know, the report
  of those values, and the send. Its `Report` and `report::Entry` refuse a field that they do not
  list.
- `ops::unknown_report`, `ops::send_unknown_report`, and `term::ask::yes_or_no` are new.
- `render::Renderer` has the new required method `render_report`.
- `error::Error` has the new variants `LogInvalid` and `ReportSend`.
- `api::codes::is_refusal_code` is new. `Error::class` gives `Terminal` to a 5xx with
  `AwsKeyPairNotFound` or `FeatureNotSupported`, where 0.26.0 gave `Transient`.
- The old paths of the types of Palette are gone: use `strata::model::<module>`. The constants
  `ops::RUNNING_STATE`, `ops::ERROR_STATE`, and `ops::DELETED_STATE` are gone too.
- The `Display` of `Error::Api` for a 403 with the code `ProjectUidIsNotEmpty` has new words. The
  kind and the exit code stay.

After 0.26.0, the library of `strata-preflight` changes in these ways:

- `confidence::promotion` takes a third argument, `release: Option<&str>`. Give
  `None` to get the result of 0.26.0. With a release, it counts only the runs of
  that release, and a rule that does not apply to the release has no entry.
- `confidence::Ledger::counts_for` counts a run with no release for no release.
  Release 0.26.0 counted such a run for each release. A run of an older release
  is not in the counts either. The ids of these runs are in the new field
  `confidence::Counts::older`.
- `confidence::Counts` has the field `older: Vec<String>`, and
  `confidence::Confidence` has the field `older_runs: u32`.
  `confidence::PromotionReport` has the field `release: Option<String>`. A struct
  literal must set each new field.
- `confidence::Confidence::text` gives `no runs` when the counts hold no run. It
  ends with `older runs <n>` when `older_runs` is not `0`.
- A `report::CheckResult` has a `confidence` for a rule that has runs of older
  releases only. It holds no run of the release, and its `older_runs` is not `0`.
- `rule::Check::Exec` holds a `rule::ExecCheck` in place of the four fields. A pattern that names
  `argv`, `needs`, `timeout`, or `expr` must read them from the `ExecCheck`. `ExecCheck` is new. It
  has the field `palette: Option<rule::PaletteRead>`, the `GET` request that the check sends before
  its command. A struct literal must set it to `None`.
- `probe::Ran::Exec` has the new field `request: Option<probe::Call>`. A struct literal must set it
  to `None`, and a pattern with no `..` must name it. `probe::Ran::requests` gives the one request
  for a command that has a read of Palette.
- `rule::PaletteRead` is a new type. A rule file takes `palette: { path: ... }` in the check of kind
  `exec`. The program of the check reads the answer as `.response`.
- `rule::ExecCheck` has the field `also: Vec<String>`, the second command of the check. A
  struct literal must set it to `Vec::new()`. A rule file takes `also: [...]` in the check of kind
  `exec`. The program of the check reads the output as `.also`.
- `probe::Ran::Exec` has the new field `also: Option<String>`, the line of the second command. A
  struct literal must set it to `None`, and a pattern with no `..` must name it. `probe::Ran::text`
  gives both lines, with `; ` between them. `probe::Ran::answer` is still the exit code of the first
  command.
- `rule::PaletteCheck` has the new field `refusal_codes: Vec<String>`, the codes of a 5xx that the
  check reads as an answer. A struct literal must set it to `Vec::new()`, and a pattern with no
  `..` must name it. A rule file takes `refusal_codes: [...]` in the check of kind `palette`. The
  JSON Schema of `preflight --schema rules` has the new key.
- `probe::Backend::palette` has a fourth argument, `refusal_codes: &[String]`, and an `impl Backend`
  must take it. A 5xx whose `code` is in the list is a `Response` with `ok: false`. So is a refusal
  of a validate route, such as `POST /v1/spectroclusters/{cloud}/validate`, as in 0.26.0. Each other
  5xx is an error. For `LiveBackend`, `&[]` gives the result of 0.26.0. For `FixtureBackend`, an
  entry with another 5xx is now an error, where 0.26.0 gave a `Response`: see
  [Release 0.27.0](#release-0270-changes-that-need-action).

After 0.27.0, the library of `strata` changes in these ways:

- `model::cloud::supports` and `model::pack_state::PackState::is_retired` are public.
  `strata-preflight` calls them. Their results do not change.
- `model::cluster_state::ClusterState::is_gone` is new. It is true for a document with the
  state `Deleted` or with `metadata.isDeleted`. `ops` reads a record with the same rule.
- `render::count_of` is public. It gives `1 probe`, `2 probes`, or `no probes`.
- `render::paint_state` is new. The terminal form of `consumers` and of `list` paints a state with
  it. `consumers` painted `Running` green and `unknown` yellow. `list` painted `Running` green.
  Now both paint a building state yellow, and `Error`, `Deleting`, and `Deleted` red. A text
  without color does not change.

After 0.27.0, the library of `strata-preflight` changes in these ways:

- `probe::is_answer` has a second argument, `probe::Reader`. `Reader::Check` gives the result of
  0.27.0. `world::unreadable(status)` is gone: `is_answer(status, Reader::World)` gives its result.
  A 403 is an error for `Reader::Check`, and the world holds `null` for it.
- `probe::palette_error_line` is gone. No code called it.
  `strata::model::validation::PaletteRefusal::from_error_body` reads the same body.
- `catalog::LEDGER` is private. `catalog::builtin_ledger()` gives the ledger of the binary as a
  `Result<confidence::Ledger>`.
- `rule::Fix::owner` is a `rule::Owner`, not `String`. A rule file with an owner that is not
  `palette`, `provider`, `lab`, `strata`, `operator`, or `none` fails at load, with the
  error `catalog`. The text of the report does not change.
- `confidence::RunResult` implements `ClosedSet`. `report::Format` derives `clap::ValueEnum`,
  and the command line reads it. The values and their texts do not change.
- `rule::Rule::bar` is new. `run::DEFAULT_EVERY_SECS` and `run::DEFAULT_LIMIT_SECS` are new. They
  hold the defaults of `--every` and `--limit`.
- `report::Summary::applies` is new. It counts the checks that ran and the checks that did not run.
- `world::World::to_value` and `fixture::load` add the field `packFacts` to the world. See
  [The world document](./preflight-rules.md#the-world-document). A rule or a custom probe can
  read it.
- `run::watch` ends when the document of the cluster has `metadata.isDeleted`, also when its state
  is not `Deleted`. Before, it read until the limit, and the report held an error for each rule
  that passed.

After 0.27.0, `timestamp` is a public module of `strata`. `timestamp::now_utc` gives the time
now as RFC 3339 in UTC, with whole seconds. `timestamp::utc_text` writes a number of seconds
since the Unix epoch in the same way. `strata`, `strata-preflight`, and the adapter of knurl
call them, so the three write a time in one way.

After 0.27.0, `render::Format` has `ALL`, `as_str`, and `from_text`, from one table. In
`strata-preflight`, the jq programs of a rule can call the new filter `semver_numbers`. It reads
a text as a version, as `reference::version::numbers` does. They can call `count_of` too: it
writes a count with its noun, as `render::count_of` does.

After 0.27.0, two items are new, and both only add to the API. `reference::version::line` gives the
release line of a version: its first numbers, joined by dots, such as `4.10` for `4.10.3-rc.1`.
`probe::FixtureBackend::outputs` in `strata-preflight` gives the output of each command that a
fixture holds under `_exec`, as `exec` answers them.

After 0.29.0, four types of the library of `strata` have a new field. A struct literal must set
each new field, and a pattern with no `..` must name it:

- `ops::BehindOptions` has the field `pin: Option<String>`, the key `<layer>/<name>` of the one
  pack to report. Give `None` to get the result of 0.29.0, or use `..Default::default()`.
- `ops::VerifyOptions` has the field `full: bool`. `ops::verify_many` reads it. Give `false` to
  get the result of 0.29.0, or use `..Default::default()`.
- `diff::ValuesDiff` has the field `unified: Option<String>`. Give `None`, or use
  `..Default::default()`.
- `diff::ManifestChange` has the field `unified: Option<String>`. The type has no `Default`, so a
  struct literal must set the field to `None`.

After 0.32.2, the module `curl` of `strata-preflight` is public. `curl::KEY_LINE_BREAK` is the
message of a `reproduce` line that runs no `curl`, because the key of Palette holds a line break.
`curl::Saves` is a new closed set, and `rule::PaletteCheck` has its field `saves`. The jq engine
has the filter `saves_comment`, named by `jq::SAVES_COMMENT`: see
[Release 0.33.0](#release-0330-changes-that-need-action).

After 0.32.2, `ops::SideProjects` is new. It gives the project of each side of `compare` and
`same-release`. `SideProjects::check` refuses a flag of one side for a count of refs other than
two. `ops::snapshot_pair` gives its `connect` the side that it reads: see
[Release 0.33.0](#release-0330-changes-that-need-action).

After 0.33.0, `diff::Impact` implements `Default`: the level `none` with no text. A pack whose
only difference is a pack uid that Palette mints has it: see
[Release 0.34.0](#release-0340-changes-that-need-action).

After 0.33.0, `render::RowState` is new: the state of a pin or of a profile version in the report
of `behind`. `text::shell_words` is public: a command as a person types it in a shell.
`shell_words` of `strata-preflight` calls it, and its rule of the quotes does not change.
`render::Renderer::render_behind` and `ops::PinnedBy` change: see
[Release 0.34.0](#release-0340-changes-that-need-action).

After 0.33.0, `snapshot::SecretLikeVariable`, `snapshot::Snapshot::secret_like_variables`, and
`render::secret_like_notes` are new. They name each variable that a cluster record holds in
clear and whose name reads as a secret. `ops::SetRecord` has a new field for them: see
[Release 0.34.0](#release-0340-changes-that-need-action).

After 0.33.0, `render::refusal_lines` and `render::acceptance_line` are new. They give the
answer of Palette in a record of `snapshot --validate`: one line for each error, or the line
of an accept. The command line prints the line of an accept last, after the record: see
[Release 0.34.0](#release-0340-changes-that-need-action).

After 0.33.0, `term::color::LineClass` and `term::color::Paint::line` are new. They give the
look of each class of line: a note, the report, the answer of a check, a warning, and an
error. `term::progress::Progress::painted` gives the notes and the warnings that look, and
`term::progress::error_line` gives the line of an error. See
[The look of each line](./formats.md#the-look-of-each-line) and
[Release 0.34.0](#release-0340-changes-that-need-action).

After 0.33.0, `reference::Ref::shell_word` gives a ref as a person types it in a shell.
`reference::Ref::cluster` gives `cluster:<uid>`, `reference::Ref::edge_host` gives
`edgehost:<uid>`, and `reference::Ref::pack` gives a pack ref, with a registry or with none.
`ops::ConsumerKind::noun` is public: the noun of the kind of a consumer in a report, such as
`cluster template`. See [The kind of each thing](./formats.md#the-kind-of-each-thing).

After 0.33.0, `ops::ProjectsRead`, `ops::UnreadProject`, and `render::Reading` are new.
`ops::ProjectsRead` names the projects that `consumers` searched one by one, and
`render::Reading` names each row of the block `searched:` of `consumers`. Three structs of
`consumers` have new fields: see [Release 0.34.0](#release-0340-changes-that-need-action).

After 0.33.0, `api::Palette::app_deployments` is new. `consumers` of an app profile lists the app
deployments of each project that can use the version with it: see
[Release 0.34.0](#release-0340-changes-that-need-action).

After 0.33.0, `api::MASKED` is public: the text `********` that Palette writes over a secret.
`model::input_type::InputType` is public: the input type of a profile variable, as Palette gives
it in `inputType`.

After 0.36.0, `render::Verdict` and `render::LabelWord` are new. `Verdict` names the word that
starts the verdict of `same-release`, such as `SAME RELEASE`, and the line `NOT CHECKED` of
`consumers`. `Verdict::line` gives the whole line. `LabelWord` names the word of a label of
`same-release --labels`: `SAME`, `DIFFERENT`, or `NOT CHECKED`. Each has `ALL`, `as_str`, and
`from_text`, from one table. The output does not change.

After 0.38.0, the module `report::reproduce` of `strata-preflight` is public.
`report::reproduce::NO_VALUE` is the start of a `reproduce` line in which a program of the rule
gives no value. `jq::Jq::render` changes: see
[Release 0.39.0](#release-0390-changes-that-need-action).

After 0.39.0, `render::record_word` is public. It gives the word of the verdict of a record of
`verify` for an `ops::RecordStatus`: `OK`, `DRIFT`, `UNVERIFIED`, or `ERROR`. The output does not
change.

After 0.41.0, `error::reason_answer` is new. It gives the HTTP status and the body of a reason
that a record keeps for a read that failed. `error::reason_words`, `error::unread_reason`, and
`error::Error::reason` are public. The output does not change.

After 0.41.0, the macro `impl_texts` is public, as `impl_closed_set` is. `TUI_BINARY` is new: the
name of the binary of the terminal UI, `strata-tui`. `strata-tui` uses each of them.

After 0.42.0, `api::Palette::key_user`, `api::Palette::key_roles`, and `api::KeyRoles` are new.
They read the user of the key and the names of its roles in the tenant and in a project. The header
of `strata-tui` shows them: see [The roles of the key](../internals/palette/clusters.md#the-roles-of-the-key).

After 0.42.0, `ops::record_files` is new. It gives the record files of one argument, and no file
for a pattern that matches none. `ops::expand_records` builds on it, and its errors do not change.
`strata-tui` reads its glob with it.

After 0.29.0, the JSON renderer reads the argument `full` of `render::Renderer::render`. With
`true`, it adds the field `unified` to the values and to the manifest changes of each changed pack.
It ignored `full` before. `ops::behind` gives `Error::Usage` for a `pin` that no record pins from a
registry. It gives the error before any request.

## The documents

Each JSON document has a schema id, such as `strata-snapshot/1`. The id changes
only when a reader of the old id reads the document wrong:

- a field is removed, renamed, or gets a new meaning, or
- a hash is calculated differently.

One exception is a field outside the root that only says why another field is
absent. It can move with no new id. Strata reads the older place in a record.
After 0.24.0, the read errors of a cluster moved in this way. A document that
strata only writes carries the move, and a script that reads it must change.

A new field keeps the id. Strata ignores fields that it does not know, so it
reads a record of its own id that a later release wrote. `source.projectUid` and
`source.cluster` joined `strata-snapshot/1` in this way. After 0.20.0,
`consumers` of `strata-list/1` counts the cluster templates with the clusters,
and `consumersByKind` joined it with the count of each kind.

`strata-unknown/1` and `strata-report/1` refuse each field that they do not list, because the log and
the report must hold nothing else. A new field of either takes a new id.

Two values changed after 0.21.0 with no new id. In `strata-packs/1`, a version
that the listing gives no type has the `type` `spectro`, where 0.21.0 wrote
empty text. The schema now gives the field the pack types. A record of a
cluster omits a label whose value is not text, where 0.21.0 kept it with
empty text. The labels are outside the root, so no root changes.

After 0.29.0, `strata-diff/1` has the new field `unified`. It is in `packs[].values` and in each
entry of `packs[].manifests[]`, and only with `--full`. The id stays. A document without `--full`
is as before. With `verify --summary --full --json`, the `diff` of each drifted row of
`strata-verify-summary/1` has the field. [The field unified](./documents.md#the-field-unified)
says what the text holds.

After 0.32.2, `strata-chain/1` has the new value `renumber` of `pairs[].status`, and the new
fields `allowRenumber`, `pairs[].renumbers`, `pairs[].archivesCompared`,
`pairs[].archivesChanged`, and `pairs[].archivesNotCompared`. Strata writes the fields only
with `same-release --allow renumber`. Each document has the new key `renumber`
in `legend.status`, because the legend names each status. `strata-diff/1` has the new field
`packs[].renumbered`, and `legend.impact.none` has a new text. The ids stay.

After 0.36.0, `strata-chain/1` has the new fields `labels`, `projects`, and `unread`. Strata
writes them only with `same-release --labels`, and the id stays. See
[Release 0.37.0](#release-0370-changes-that-need-action).

One value changes after 0.41.0 with no new id. In `strata-diff/1`, `packs[].upstream` is `true`
only when the version is the same on the two sides. Before, a new version set it too, because
its digest moves. `summary.upstreamChanges` and the `flags` of a bump in `strata-behind/1`
follow it. The hashes and the root do not change.
[Release 0.42.0](#release-0420-changes-that-need-action) gives the action.

After 0.41.0, `strata-diff/1` has the new field `packs[].values.versionDefaults`, with the
values `read`, `no-connection`, and `not-served`. Each entry of `packs[].values.diff[]` has the
new field `fromNewVersion`. Strata writes them only for a pack whose version moves and whose
values changed, and the id stays. The `diff` of each drifted row of `strata-verify-summary/1`
has them too. See
[The values that came with the new version](./impact.md#the-values-that-came-with-the-new-version).

Four values change after 0.27.0 with no new id. A new id breaks each reader of the document
for a case that is rare. [Release 0.28.0](#release-0280-changes-that-need-action) gives the
action for each one.

- In `strata-packs/1`, `latest` marks the version that `pack:<name>@latest` records. Before, it
  marked the highest version. The two differ only for a pre-release above the release, and for
  `--cloud`. The field stays a flag, and `paletteLatest` keeps the mark of Palette.
- In `strata-preflight/1`, `answer` of the check `iam-role-policy-quota` has the exit code of
  each command, such as `exit 0; exit 254`. It was `exit 0`. Only this rule has a second
  command, and `summary.exitCode` is the field that a script must read.
- In `strata-snapshot/1`, `valuesHash` of a cluster group with a password in values of no
  canonical form covers the masked text. Other values keep their hash. The tier is not part of
  the root, so no root changes.
- In `strata-unknown/1` and `strata-report/1`, the fields `palette`, `status`, and `errorCode`
  are gone. No release wrote them, so no reader of a document of a command sees the change.

After 0.26.0, three documents have new fields, and each keeps its id.
`confidence` of a check in `strata-preflight/1` has `olderRuns`, the number of runs
of older releases that the counts omit. `strata-preflight-promotion/1` has
`release`, and `olderRuns` in each entry of `confidence`. `olderRuns` is `0` when
the run names no `--release`. `strata-preflight-rules/1` has the new keys `refusal_codes` in a
check of kind `palette`, and `palette` and `also` in a check of kind `exec`. A reader that ignores
unknown fields reads all three.

After 0.32.2, `strata-preflight-rules/1` has the new key `saves` in a check of kind `palette`,
with the one value `console-address`. The id stays, and a reader that ignores unknown fields
reads it. The JSON Schema of `preflight --schema rules` has the new key.

After 0.32.2, `strata-behind/1` has the new field `profiles[]`, the profile versions of the
records. `summary` has the new counts `profiles`, `profilesBehind`, and `profileErrors`. The
id stays, and `--since` reads a report of 0.32.2 and before. The exit changes:
see [Release 0.33.0](#release-0330-changes-that-need-action).

After 0.33.0, each pack of `strata-snapshot/1` has the new field `registryName`, the name of
the registry of `registryUid`. Each pack of `strata-list/1` has the new fields `registryUid`
and `registry`, and the ids stay. `registryName` is outside the root, so no root changes. A
record of 0.33.0 and before has no `registryName`, and strata reads it as before. Take the
record again to name the registries: see
[The registry of each pack](../commands/snapshot/profile-version.md#the-registry-of-each-pack).

After 0.33.0, each row of `strata-verify-summary/1` has the new field `subject`.
It names the record in the words of the heading of `compare`, such as
`4 profiles on cluster payments`. The row keeps `name` and `version`, and the id
stays. See [Check many records](../commands/verify.md#check-many-records).

One value changes after 0.33.0 with no new id. In `strata-preflight/1`, `sections[].failed`
counts the counted failures alone, as `summary.failed` does. Before, it counted each failure but
a note. A new id breaks each reader of the document, and the sum of `failed`, `probeFailed`, and
`warned` is the old value. [Release 0.34.0](#release-0340-changes-that-need-action) gives the
action.

One value changes after 0.33.0 with no new id. In `strata-snapshot/1`, the policy tier of a
cluster names each role binding of the system in the new field `systemRbacs`, and not in `rbacs`.
So the `hash` of the tier changes for a cluster with such a binding. The tier is not part of the root, so no root changes. A new id breaks each reader of
the record, and the change touches only a cluster with such a binding.
[Release 0.34.0](#release-0340-changes-that-need-action) gives the action.

After 0.33.0, `strata-preflight/1` has four new fields: `sections[].probeFailed`,
`sections[].warned`, `summary.counted`, and `checks[].failedRequest`. The id stays, and a
reader that ignores unknown fields reads them.

After 0.33.0, an entry of `pinnedBy[]` of `strata-behind/1` can have the new field `owner`. A
record of more than one profile, such as a cluster, gives it. It is the title of the record with
only the profile that holds the entry. The id stays, and `subject` keeps the title of the record.
`--since` reads a report of 0.33.0 and before.

After 0.33.0, each entry of `records[]` of `strata-set/1` has the new field
`secretLikeVariables`. An entry has it only when its record holds a variable in
clear whose name reads as a secret. The id stays, and a reader that ignores
unknown fields reads it. The exit does not change: see
[What a cluster record holds](../commands/snapshot/cluster.md#what-a-cluster-record-holds).

After 0.33.0, a pin of `strata-behind/1` can have the new field `nextPatch`: the newest patch of
the minor version of the pin. Only a pin that is behind a newer minor version can have it. A pin
with no newer patch of its own minor version does not have it. The id stays, and `--since` reads
a report of 0.33.0 and before. See
[The next patch](./cases/behind.md#the-next-patch).

After 0.33.0, a bump of `strata-behind/1` can have the new field `updateChecks`, and so can a
comparison of `strata-diff/1` with `compare --validate`. The field holds two checks of a move
that no validate route makes: `requiredVariables` and `skippedMinor`. `skippedMinor` has no
`code`, because the skip is a check of strata. The ids stay, and `--since` reads a report of
0.33.0 and before. See
[The checks of an update](../internals/palette/profiles.md#the-checks-of-an-update).

After 0.34.0, a comparison of `strata-diff/1` of two versions of one profile has
`updateChecks` with no option, as the bump of `behind` does. The id stays. See
[The checks of a move](../commands/compare/versions.md#the-checks-of-a-move).

After 0.33.0, an option of a variable of `strata-snapshot/1` can have the new field `default`,
only when it is `true`. The mark is outside the root, so no root changes, and the id stays. A
record of 0.33.0 and before has no mark, and strata reads each option of it as an option with no
mark. [Release 0.34.0](#release-0340-changes-that-need-action) gives the action.

After 0.33.0, `strata-consumers/1` has the new fields `profile.scope`, `profile.projectUid`,
`profile.projectName`, `clustersRead.membersFound`, and `projectsRead`. The id stays, and a reader
that ignores unknown fields reads it. A profile of the tenant can exit `2` now: see
[Release 0.34.0](#release-0340-changes-that-need-action).

After 0.33.0, `strata-consumers/1` of an app profile has `profile.scope` and `projectsRead`. An app
deployment that the consumer list does not name has `unlisted`. The id stays. An app profile can
exit `2` now: see
[Release 0.34.0](#release-0340-changes-that-need-action).

After 0.33.0, `strata-list/1` has the new field `registries[]`, with `strata list
registries`. Each entry has `name`, `uid`, and `kind`. The id stays, and a reader that ignores
unknown fields reads it. See [List the registries](../commands/list.md#list-the-registries).

After 0.22.1, the descriptions of `method` in `preflight --schema rules` come
from the library of strata. The values `GET` and `POST`, and the default
`GET`, stay. A rule file reads the same, and the id stays.

After 0.23.0, a check of Palette in a rule file can have `each`. An entry of
`checks[]` in the report of `strata preflight` has `requests[]` for such a
rule, in place of `ran` and `answer`. Both are new fields, so the ids stay.
`preflight --schema rules` and `preflight --schema report` list them.

After 0.23.0, the world that a rule reads, and `world.json` of `--out`, have the
fields `accountKind` and `routeCloud`. A rule or a custom probe can read them in
place of its own map of the engine. No field changed.

After 0.23.0, a check of Palette with `each` and `reproduce` lines of its own has
no automatic `curl` line for each request. Before, `reproduce[]` of its entry in
the report showed each request two times. The `reproduce` lines that call Palette
read `PALETTE_API`, with the header `ProjectUid`, as the automatic lines do. Some
read `PALETTE_HOST`, which nothing set.

After 0.24.0, a record of a cluster holds why strata could not read the
notifications and the repave in `source.cluster.errors`, as `updatesPending`
and `pendingRepave`. A tier holds its read errors in its own `errors`, in the
same shape. Releases 0.8.0 to 0.24.0 wrote `updatesPendingError`, and releases
0.19.0 to 0.24.0 wrote `pendingRepaveError`. Strata reads an older record into
`errors`, so `compare`, `verify`, and the notes give the same answer for it. The
id stays, because the root does not cover these fields. An older strata that
reads a new record shows no reason, and the record still compares.

After 0.25.0, a read of a `Snapshot` with serde moves the two older fields into
`errors`. So `serde_json::from_str::<Snapshot>` of a record of 0.24.0 gives the
same `errors` as `Snapshot::load`. Release 0.25.0 moved them in
`Snapshot::load` alone. A `ClusterSource` that serde reads alone does not move
them, because it is not a record.

The record of a cluster is also in `strata-diff/1` and in
`strata-verify-summary/1`, so both carry the same rename. `compare --format
json` has it in `a.cluster` and `b.cluster`. `verify --summary --format json`
has it in `diff.a.cluster` and `diff.b.cluster` of a row of `records[]`. The ids
stay. Strata only writes these two documents, so it reads no older place there.

A script that reads `updatesPendingError` or `pendingRepaveError` in a record or
in one of these two documents must read `errors` too. In the library,
`ClusterSource` has no field `updates_pending_error` or `pending_repave_error`.
Its methods `updates_pending_error()` and `pending_repave_error()` give the same
text. The keys of `ClusterSource::errors` are `Open<ClusterRead>`, so a key of a
later release loads too.

After 0.24.0, the schema states the shape of each field that it left open. See
[The shape of each open field](documents.md#the-shape-of-each-open-field).
A record that strata takes from Palette stays the same. So the ids stay, no root
changes, and a variable has its keys in the same order.

After 0.25.0, two descriptions of the tier `shape` and the description of
`source.cluster.errors` have new words in `strata schema`. No key, type, or id
changes.

After 0.25.0, `strata schema` and `strata-preflight --schema` write a link of a
doc comment as a plain code span in each description. The description of the
method `GET` read ``[`PaletteApi::get_json`]``, and now reads
`` `PaletteApi::get_json` ``. No key, type, or id changes.

After 0.25.0, `type` of a profile in `strata-list/1` takes each profile type or
any other text, as `registryProviderType` does. `strata schema list` says so
with `anyOf`. The text in a document stays the same, and the id stays.

One case differs. A variable with no `name` has an empty `name`. Before, its
`name` was `null`. Palette requires a name, so only a raw directory or a
profile export that a person made gives such a variable. Its record has another
`variablesHash`, `root`, and `contentDigest`.

Strata does not read a record that holds `name: null`. `verify`, `compare`,
`behind`, and `same-release` stop on it with `snapshot-schema` and exit `2`. The
id stays. Palette requires a name, so only a raw directory that a person made
gave such a record.

After 0.25.0, the message of `snapshot-schema` names the field that does not
match, such as `variables[0].name`, and says to take the record again.
Before, it gave the serde error alone. In the library, `Error::SnapshotSchema`
has the new field `field`. It holds the path of the field, and it is empty when
the whole document does not match. A `match` with no `..` must name it.

In the library, `Snapshot::variables` and `Candidate::variables` are
`Vec<Variable>` in place of `Vec<Value>`. `Leaf::segments` is `Vec<Segment>` in
place of `Vec<Value>`. The function `diff::group_variables` takes
`&[Variable]`.

After 0.25.0, a pack of a record holds no `masked`. Release 0.25.0 and before
wrote it for a pack whose values hold a mask. Strata finds the paths in the
values, so `compare`, `verify`, and `same-release` give the same paths as before.
Strata ignores `masked` when it reads a record of 0.25.0 or before. The id stays,
because the root does not cover the field. Strata 0.25.0 that loads a new record
finds the paths in the values too.

A script that reads `packs[].masked` of a record must read `valuesCanon`:
each value that is the text `********`. In the library, `Pack` has no field
`masked`. Its method `masked_paths()` gives the same list.

After 0.24.0, strata reads the variables of a candidate file by type. Before, it
changed each value of the wrong type into the default of the field. Four cases
differ:

- A variable with no `name`, or with `name: null`, gives `candidate-invalid`.
  Before, it loaded with `name: null`.
- A flag that is not a boolean gives `candidate-invalid`, as in
  `required: "yes"`. Before, it loaded as `false`.
- A list or a map in a field of text gives `candidate-invalid`, as in
  `defaultValue: [a]`. Before, it loaded as empty text.
- A number or a flag in a field of text keeps its text: `defaultValue: 8080` is
  `8080`. Before, it was empty text. The record has another `variablesHash` and
  another root: the root of the text that Palette holds. `--create` and
  `--validate` send that text.

`format` and `inputType` are the exception to the last case. Each holds a name
of a set of Palette, so a number or a flag there is the default. A null in a
field is the default of the field: `null`, `~`, and a field with no value. This
is as before.

After 0.24.0, a param of a layer of a candidate must be text, and `installOrder`
must be an integer. Another value gives `candidate-invalid`, which names the
layer and the param. Before, the candidate took any value.

After 0.24.0, a tier of an app profile whose `installOrder` is not an integer
has no `installOrder` in its record. It sorts as a tier at 0. Before, the
record kept the value, and the tier sorted first. Palette gives an integer, so
no record changes in practice.

A field can also become absent, and that keeps the id as well. For most fields
absent is a value. Strata omits a field that is false, empty, or zero, and each
such field says so at its own definition in
[JSON documents](./documents.md). Eight fields are different. For these,
absent means unknown: `source.consumers`, `rootLive`, `maxImpact`,
`packsChanged`, `error`, `updatesPending`, `repavePending`, and the `value`,
`old`, or `new` of a sensitive variable.

- `updatesPending` joined `source.cluster` in 0.8.0, and `strata-list/1` in the
  same release. Absent means that strata could not read the notifications, and
  `errors.updatesPending` says why.
- `repavePending` joined `source.cluster` in 0.18.0. Absent means a record of an
  older release, or of an object that is not a cluster.

In 0.7.0 `source.consumers` became absent on a record that no consumers request
produced, where 0.6.3 wrote `count: 0` and stated a count that nothing counted.
A reader that takes absent for zero reads such a record wrong. So this page
names each field that changed this way, with the release that changed it. The
id stays, because the root does not cover these fields and every record of the
id still compares.

One root changed in 0.18.0 with no new id. A record of an app profile now
holds the install order of each tier, and lists the tiers in that order. See
[The params of an app tier](./cases/snapshot.md#the-params-of-an-app-tier).
So when the tiers of an app profile have an install order, its root differs
from the root that 0.17.0 gives. `verify` of such an older record shows a
change. An app profile whose tiers have no install order keeps its root.

One root changes after 0.25.0 with no new id. The canonical text of a string
now writes `\uXXXX` for these characters: DEL, U+0080 to U+009F, U+2028,
U+2029, U+FFFE, and U+FFFF. A YAML parser does not read them again as
themselves: see [The canonical form](../internals/hashes.md#the-canonical-form).
Each hash that covers such a character changes. These are `valuesHash`,
`contentHash`, `variablesHash`, `hash.authored` and `hash.node` of a pack,
`contentDigest`, and the `hash` of a tier. So the `root` changes.

The policy tier of a cluster sorts its role bindings, their subjects, and its
namespaces by the same text, so their order can change too. `verify` of an older
record that holds such a character shows a change. A record with none of them
keeps each hash.

`compare`, `same-release`, and the gates show the change for two records of one
release that two releases took. `same-release` of such a pair gives `different`
and exit `1`. [Release 0.26.0](#release-0260-changes-that-need-action)
gives the action.

One saved directory changes after 0.25.0, with no new id. Some values of a
cluster group have no canonical form, because a key is a map or a list. An
example is a template with no quotes. `RawCluster::save_dir` now writes
`********` over each password in such values. A directory that an older version
saved holds such a password in clear. The new `save_dir` gives `serialize` for
values that it cannot mask.

[Release 0.26.0](#release-0260-changes-that-need-action) says who has such a
directory, and what to do with it.

The tier of a cluster group is not part of the root, so no root changes. The
`valuesHash` of such values covers the text. So a record of a new directory has
another `valuesHash` than a record of an old directory.

After 0.26.0, each pool of the tier `shape` keeps `overrideClusterAPIConfig` and
`overrideHealthCheckConfiguration` when the pool sets them. Before, the tier
kept neither, so a change of one on a pool did not show. `strata schema` lists
both keys in `pools[]`. A pool that sets neither gives the same tier and the
same hash as before. The tiers are not part of the root, so no root changes and
the ids stay.

A cluster with a pool that sets an override has another hash of the tier
`shape` than its record from 0.18.0 to 0.26.0. `compare` of that record with
the cluster names the override in the tier `shape`. The exit stays the same,
because a tier difference does not change it. Record the cluster again to keep
the override. A record of 0.17.0 or before has no `cloudType`, so `compare`
reads the older fields alone and shows no change.

One root changes after 0.38.0 with no new id. The canonical form keeps the text
of a number that a float of 64 bits does not hold exactly: see
[Numbers](../internals/hashes.md#numbers). Each hash that covers such a number
changes. These are `valuesHash`, `contentHash`, `hash.authored` and `hash.node`
of a pack, `contentDigest`, and the `hash` of the tier `policy`. So the `root`
changes. A record with no such number keeps each hash.

One more root changes after 0.39.0 with no new id. Values and manifests with an
integer that 128 bits hold and 64 bits do not now parse: see
[Numbers](../internals/hashes.md#numbers). Before, the hash covered their text.
So each hash in the list above changes for such a version, and the `root` too.
A record with no such integer keeps each hash.

Roots are comparable only within one snapshot schema id. Strata refuses a
snapshot of another id with `unsupported-schema`, which names both ids. A file
whose id names another document, or no document, is not a snapshot. The report
that `behind --since` reads follows the same rule. The JSON Schema of each
document holds its id as a `const`. So a validator that reads
`strata schema <kind>` refuses a document of another id too.

After 0.35.0, `strata-snapshot/1` has the new field `source.scope`: the scope of the profile of
a record of a profile version, from its document. It is outside the root, and the id stays. See
[strata-snapshot/1](./documents.md#strata-snapshot1).

### The fields of release 0.18.0

Release 0.18.0 added the fields below to the records, and kept the id
`strata-snapshot/1`. The root covers none of them, except the two params of an
app tier. A field of a tier is a key of `fields` in that tier, in
`source.cluster.tiers`. For each field, absent or null means an older record,
or a part that strata could not read. The table tells which. `repavePending` is
in the list of eight fields above.

| Field | What absent or null means |
| --- | --- |
| `pendingRepave` | No repave waits. When `repavePending` is `true`, strata could not read the repave, and `errors.pendingRepave` says why. |
| `rbacs` and `namespaces` of `policy` | `null`: strata did not read the route. Palette answered HTTP 404 or 405, or `--from-raw` read a directory that an older version saved. Absent: Palette answered another error, and `errors` of the tier names the field. A record of strata 0.19 holds `null` in that case. |
| `resources` and `rbac` of `policy` | A record of 0.18.0 or later. Only a record of 0.17.0 or before holds them, in place of `rbacs` and `namespaces`. |
| `updateWorkerPoolsInParallel`, `controlPlaneHealthCheckTimeout`, `clusterMetaAttribute`, and `applySetting` of `policy` | A record of 0.17.0 or before. A newer record holds all four. When Palette gives no value, the value is `false` or empty text. |
| `agentUpgrades` of `policy` | A record of 0.17.0 or before, or of 0.19.0 or later. Only 0.18.0 wrote it, as `allowed` or `paused`. From 0.19.0, `spectroComponentsUpgradeForbidden` replaces it, only when the cluster has the annotation. |
| `cloudType` of `shape` | A record of 0.17.0 or before. |
| `policy` of a cluster group | A record of 0.17.0 or before. The group had no `policy` tier. |
| `invalid` and `invalidReason` of a pack | Palette does not mark the pack invalid. A record of 0.17.0 or before cannot say. |
| `masked` of a pack | A record of 0.25.0 and before holds it, only when a value of the pack holds the mask. A new record never holds it: strata finds the paths in the values. |
| `installOrder` and `containerRegistryUid` in the `params` of an app tier | Palette gives the tier none. A record of 0.17.0 or before holds neither, so a tier with an install order has another root. |

`compare` and `verify` read an older record on the fields that it holds, and a
record without a tier still verifies. See
[The policy tier of an older record](./cases/snapshot.md#the-policy-tier-of-an-older-record) and
[The shape on each cloud](./cases/snapshot.md#the-shape-on-each-cloud).

### A value that strata does not know

A later release can also add a value to a closed set, such as a new `template`,
and keep the id. Strata reads such a value with no error, and keeps its text.
Each document that strata writes from the record holds the same text. These
fields take a value of a later release:

- `tool.impl` of a record and of `strata-behind/1`.
- `source.template`, `source.cluster.kind`, the name of each tier in
  `source.cluster.tiers`, and the key of each entry in `source.cluster.errors`,
  in `strata-snapshot/1`.
- `upstreamSource` in the `hash` of each pack, in `strata-snapshot/1`.
- `registryProviderType` of each pack, in `strata-snapshot/1`.
- `bump.impact` and each value of `bump.flags[]`, in `strata-behind/1`.
- `pinnedState` of a pin, and `state` of a newer version, in `strata-behind/1`.

A release does not rename or remove a value of these sets and keep the id.

The commands do this with such a value:

- `compare` compares the text. Two records of the same new `kind` compare their
  tiers, as two cluster records do. Two records that carry the same new tier
  compare its `fields`. Only two cluster records compare the values of their
  variables, so two records of a new `kind` do not.
- `verify` refuses a record whose `source.cluster.kind` it does not know, with
  `usage` and exit `2`. Strata cannot read such an object from Palette, so it
  sends no request, and the run needs no key.
- `verify` does not compare a tier that it does not know, because Palette gives
  strata no such tier. A note in the report names the tier.
- A record with a new `template` is not a draft. A pack with a new
  `upstreamSource` has a digest, so strata does not call its upstream unknown.
- `behind --since` reads the time of the previous report, and the pinned and
  the newer versions of each pin. It does not read the `bump` of a pin.

`strata schema` agrees: each of these fields takes each value of its set, or
any other text. The other closed sets of these two documents are text, so
strata reads each value of them:

- the `type` and the `layer` of a pack
- the `type` of a profile
- the `status` of a sync

Strata only writes its other documents, such as `strata-packs/1` and
`strata-diff/1`, and does not read them. So their closed sets stay closed, except
in three fields that take any text. The first is the `state` of a version and of
a registry in `strata-packs/1`. The other two are the `type` of a profile and the
`kind` of a registry in `strata-list/1`. A program can read such a document with
the types of the library, such as `ops::PackBuild`. Then a value of a later
release gives an error, except in those three fields.

### The note for a value that Palette gives

A later Palette release can add a value to a closed set that strata reads from Palette. Strata
keeps the text of such a value, and also writes a note. When a read of a document of Palette gives
a value that this release does not know, strata writes one note on standard error:

```text
{{#include ../output/unknown-value-note.txt}}
```

A run writes the note one time for each set and value. The set is the name that `strata schema`
gives to the definition of the set. These reads can give such a value:

- the `state` of a pack version in the pack listing
- the `providerType` of an OCI registry, and the provider type in a pack ref
- the `type` of a profile version
- the `kind` of a registry in the registry listing

`--quiet` and `STRATA_QUIET` hide the note:

```text
{{#include ../output/unknown-value-quiet.txt}}
```

The note changes no output. Standard output, the exit code, and each JSON document stay the same.
A value that strata reads from a record or from a report has no note. A later release of strata
wrote it, and Palette did not give it.

#### The log of the unknown values

Strata also appends one line for each new value to the file `strata-unknown.jsonl`. The file is in
the state folder of the user: `$XDG_STATE_HOME/strata/`, or `~/.local/state/strata/` when the
variable is not set. A run adds one line for each set and value. `--quiet` hides the note and does
not stop the log.

The log needs no network. It stays on the machine, and no command sends it. Only the setting
`STRATA_REPORT=1`, or your answer of yes, lets a run send the report of the log: see
[Send the report by itself](./report.md#send-the-report-by-itself). A line holds only the
fields of [`strata-unknown/1`](./documents.md#strata-unknown1). It holds no name, no uid, no host,
no free text, and no value of a pack.

[`strata report`](../commands/report.md) reads the log and prints a report that you can read and
send. In a terminal, the note can end with a hint to run it. The hint shows one time in a day at
most. See [What strata can report](./report.md).

The maintainers of strata find such values in a real tenant too, with the weekly contract run. See
[What to do with a new value](../development/facts.md#what-to-do-with-a-new-value).

## The command line

These do not change in a release, so a script can use them:

- the exit codes `0`, `1`, and `2`
- the JSON documents
- the error `kind` names: see [Errors](./errors.md)

After 0.21.0, the kinds `transport` and `not-json` give the field `method`, and
their message names the method of the request. In 0.21.0, the message said
`GET` also for a `POST`.

After 0.22.1, `world.json` of `preflight --watch --out` holds `events: []` when
Palette gives `items: null` for the events of the cluster. It held `null`
before. This is the case at the start of a build, when the cluster has no event.
A jq program that reads `.events[]` now works in that case.

After 0.22.1, `preflight cluster:<c>/<profile>` and `preflight
cluster:<c>@pending` give a `usage` error and exit `2`. The checks read the
whole cluster. These two forms failed before with a name lookup.

After 0.22.1, an entry of `evidence[]` in the report of `strata preflight`
has no `ref` when its reference is empty. It had `"ref": ""` before. The
output of `preflight --schema report` no longer lists `ref` as required. A
program that reads `ref` must read an absent `ref` as empty text.

After 0.22.1, `behind` writes its report when strata cannot connect for the
project of some pins. Each pin of that project has `error`, the run goes on, and
the exit code is `2`, as for each pin error. Before, the run could stop with no
report.

After 0.22.1, `preflight cluster:<name>` no longer takes a source of 24 hex
digits as a uid with no check. Strata tries each id as a uid first, and then as
a name, as `strata snapshot` does. A name costs one more request, a 404.

After 0.24.0, the reusable workflow `preflight.yml` has the optional inputs
`no-exec`, `rule`, `verbose`, `watch`, `every`, `limit`, and `out`. It asks for
the same permission as before, `contents: read`, so a caller that ran it before
runs it as before. The new reusable workflow `preflight-comment.yml` posts the
report as a comment, in a second job. Only that workflow asks for
`pull-requests: write`.

After 0.24.0, the input `allow` of `promote-gate.yml` is a list, separated by
spaces or new lines. A caller that gives one value runs as before.

After 0.36.0, the reusable workflow `verify.yml` has the optional input
`version-labels`. With `version-labels: true`, the job also runs
`strata same-release --labels`, and it fails when the command exits `1` or `2`.
The GitLab drop-in has the job `strata-version-labels`, which runs when
`STRATA_VERSION_LABELS` is `true`. Both are off by default, so a caller runs as
before. See [Check each night](../loop.md#4-check-each-night).

After 0.25.0, three refusals have a kind of their own. Before, each gave
`usage`. The exit code `2` and the message stay. A script that reads
`error.kind` must read the new kinds. The fields are in
[Errors](./errors.md#the-refusals-that-a-record-or-a-cluster-causes):

- `stale-record`: `compare --repave` of a record `cluster:<c>@pending` that
  holds a profile that the cluster does not run now.
- `cluster-template-governs`: `compare --repave` of a cluster in a cluster
  template, when the change gives pack values to a profile that the cluster
  runs.
- `no-cloud-config`: `snapshot --shape` of a cluster whose document names no
  cloud config.

After 0.25.0, `compare --repave` and `compare --validate` refuse a pair that
the refs show to be wrong before any request. Strata reads a record file first,
and that read is no request. Before, strata refused after the reads of both
sides, so a run with no key gave `missing-credential`. The kind is `usage` and
the message stays. One case stays after the reads: `cluster:<a>` and
`cluster:<b>@pending` that name two clusters.

After 0.25.0, `verify` gives the error of a record that it cannot check before
it needs a key. A record of an object that a later release wrote gives `usage`.
A record with no uid, such as the record of a candidate, gives `no-uid`. Before,
a run with no key gave `missing-credential` for such a record. With several
records, the row of that record holds the error, and the other rows stay as
before.

After 0.25.0, `strata-preflight` decides the color as `strata` does. The order
is in [Colors](./formats.md#colors). An empty `NO_COLOR` no longer removes the
color: `NO_COLOR` needs a value. `CLICOLOR_FORCE` forces the color, and
`TERM=dumb` removes it under `--color auto`. The report on standard output and
the progress lines on standard error each get their own decision. `--no-color`
and `--color never` work as before.

After 0.25.0, the line `images` of `compare` writes `no charts`, not `0 charts`,
and `no images`, not `0 images`. The markdown form of the line changes in the
same way.

After 0.40.0, `compare` has the option `--no-comments`. With `--full`, it omits
from each unified diff the lines that are only a comment or only blanks. Without
`--full`, strata refuses it with exit `2`. See
[See the full diff](../commands/compare/versions.md#see-the-full-diff).

After 0.25.0, the markdown table of `strata` writes a line break in a cell as a
space. A line break, such as one in an error message, ended the row. The markdown
report of `strata-preflight` did this already. That report and the HTML report
now write `Palette release 4.10`. They wrote `Palette 4.10`.

After 0.25.0, `strata-preflight` compiles each program of a rule file that you
give with `--probes`, with the variables that the program has when it runs. A
rule that reads `$item` in `each`, `expr`, `when`, an `argv`, or a `reproduce`
line gave `ERROR` or `SKIP` in a run. Now the file fails with the kind
`catalog` and exit `2`. A POST with `each` and no `body` fails in the same way.
It sent the entity one time for each item. The rules in the binary are as before.

After 0.25.0, `evidence[].kind` of a rule is one of `run`, `source`, `doc`, and
`report`. A rule file with another kind fails at load. `preflight --schema rules`
and `preflight --schema report` list the four values. The report holds the same
values as before, so `strata-preflight/1` stays.

After 0.25.0, the world that a rule reads, and `world.json` of `--out`, have the
fields `edgeHosts` and `validateBody`. See
[The world document](./preflight-rules.md#the-world-document). The six rules
that read each edge host have `each: .edgeHosts`, which `--rules --json`
shows. The `reproduce` lines of the rules that call the validate route read
`.validateBody`. A rule or a custom probe can read both fields.

After 0.39.0, each entry of `packFacts` in the world has the field `annotations`: the
annotations of the pack. `world.json` of `--world` holds it too. The engine of
`strata-preflight` loads five shared definitions in jq. A rule or a custom probe can read the
field and name the definitions. See
[The shared definitions](./preflight-rules.md#the-shared-definitions).

After 0.25.0, `pack-dependency` and `ecr-oci-images` send the body of
`palette-validate`. They sent the entity with its own name. For `cluster:UID`,
the route refuses the name of a cluster that Palette holds, and these two rules
read the refusal as no fault. Now the name has the suffix `-preflight`, and they
find the fault.

After 0.25.0, a run sends each request one time. The backend keeps the answer of
each request, by its method, its path, and its body. The four rules that ask the
validate route send one request. The six rules that read each edge host send one
request for each host. `template-outside` reads the profile that the world read.
The backend keeps no 5xx that is not a refusal, and the next rule asks again.

After 0.25.0, `strata-preflight` refuses a `--release` that is not a version, such
as `4.11.x`. The error kind is `usage`, the exit code is `2`, and the command
sends no request. Release 0.25.0 read the numbers at the start of the text, so
`4.11.x` was `4.11`. Give `4.11` now. [The order of
versions](#the-order-of-versions) says which text is a version.

After 0.25.0, the three forms of the report of `strata-preflight` show the fix in
one way. The fix shows for a check that failed, and for no other check. The
terminal form did this already. The markdown and the HTML form also showed the fix
of a check that was not checked or gave an error. The markdown form showed a fix
only for a check with `reproduce` lines.

Each form writes the fix as `fix: <text> (<owner>)`, with `Fix:` in the markdown.
Before, the markdown and the HTML form wrote `Fix (<owner>): <text>`. The markdown
section for the lines to run by hand is now `Reproduce by hand and fix`. It lists
each check that shows a `reproduce` line or a fix.

After 0.25.0, the three forms write the confidence as `catch <rate>, clean <rate>`.
The terminal form wrote no comma, and the HTML form put the two rates on two
lines. A check with no confidence has `no runs` in a table, and no text in the
terminal. The JSON report does not change.

After 0.25.0, `strata-preflight --records` gives the error kind `pattern` for a
pattern that no file matches or that is not valid, as `strata verify` does. It
gave `usage`, and the exit code `2` stays. The message is
`'<pattern>' matched no files`, and the error has the field `pattern`.
`strata-preflight` also finds the uid of `PALETTE_PROJECT` as `strata` does. It
warns when `PALETTE_PROJECT_UID` is set and the two name two projects. A quiet
run does neither.

After 0.26.0, `strata-preflight` counts only the runs of the release that you
name with `--release`. This changes the level of a rule on that release:

- `strata-preflight --promotion --release 4.10` counts the runs of `4.10` alone.
  A rule that no run proved on `4.10` is a probe. When the rule file says
  `level: preflight`, the advice is `demote`, and the exit code is `1`. After a
  run on `4.10` is in the ledger, the rule is a preflight check again.
- A run with no release counts for no release. Release 0.26.0 counted it for each
  release. The ledger of the lab has no release in its runs, so with `--release`
  the lab proves no rule. The rule `gke-no-release-channel` is `demote` for each
  release below 4.11, the range of the rule. It stays so until the ledger holds a
  run of the lab with a release.
- The report of a check shows the same counts. A rule with runs of older releases
  only shows `no runs, older runs <n>`. Release 0.26.0 showed the counts of those
  runs.
- A rule whose `releases` range does not include the release has no entry in the
  promotion report.
- With no `--release`, each run counts, as in 0.26.0. The level that a rule file
  states, the exit code of a check, and `--strict` do not change.

Do these steps in a gate of CI. Write the Palette release in `release:` of each
run that you add to a ledger of your own. Add `--release` to `--promotion`, and
run it after each upgrade of Palette. [The runs of one
release](../commands/preflight/promotion.md#the-runs-of-one-release) shows the
steps.

After 0.26.0, `strata-preflight` asks Palette first for five rules that ran the tool of a cloud.
Palette lists the fields that these rules read, or a part of them:

- **`static-subnets` and `sg-name-collision` are in the `palette` tier.** They read the VPC route and
  the security group route of Palette. Before, they were in the `cloud` tier and ran `aws`.
  - A run with `--tier cloud` does not run them now. A run with `--no-exec` and the key runs them.
  - They need the field `spec.cloudAccountUid` in the entity. A run without it skips them.
  - `static-subnets` fails a subnet that no VPC of the account lists. It fails a subnet in another
    VPC, and a subnet in another zone than the pool says.
  - The messages stay the same, and the rules need no tool.
- **`aws-quotas`, `gcp-quotas`, and `azure-vcpu-quota` read the vCPUs of a pool from Palette.**
  - The rules stay in the `cloud` tier, because no route of Palette lists a quota.
  - Each rule reads the instance type route first, and then runs the tool of the cloud for the
    quota. The report shows the command, and the request in `requests[]`.
  - Before, a rule counted the vCPUs from the name of the type: 4 for an `xlarge` type, and 2 for a
    smaller one. Now it counts the `cpu` that the route lists, so the sum can differ from 0.26.0.
  - The three rules need the key and the field `spec.cloudAccountUid`. A run with no key shows
    `NOT RUN` for them. Before, a run with the tool and no key checked the quota.
  - Each rule sends the query `cpuGtEq=0&memoryGtEq=0` with `cloudAccountUid`. When the query says
    nothing, the route lists only the types with 2 vCPUs or more and 4 GiB of memory or more. The
    query lifts that filter, so a pool of `t3.small` counts.
  - A pool whose type the route still does not list, such as an old family, fails the rule. The
    message names the pool and the type. Before, the rule counted the vCPUs of that pool from the
    name of the type. The message of a short quota counts the listed pools alone.
  - When Palette answers with an error, the rule fails and gives the code of Palette.

After 0.26.0, `instance-offering` sends the same query: `cpuGtEq=0&memoryGtEq=0`. The list holds the
small types now: the types with fewer than 2 vCPUs or less than 4 GiB of memory. Before, the rule
reported such a type as not in the list of the region.

After 0.26.0, the message of `api` for a 403 with the code `ProjectUidIsNotEmpty` says that the
route is of the tenant scope. The kind `api` and the exit code `2` stay.

After 0.27.0, the text of `strata-preflight` agrees each noun with its count. The report said
`1 probe(s) failed`, and now it says `1 probe failed`, `2 probes failed`, or `no probes failed`. The
same holds for the warnings, the notes, the errors, the rules, the checks, and the readings of a
watch. It holds for the events of `--verbose` and for the message of each rule too. A message that
wrote `2 key pair(s)` now writes `2 key pairs`. A run of one rule says `1 rule applies` and
`0 of 1 check passed`.

`summary.verdict` in the JSON changes in the same way, for example `FAIL: 2 checks failed: a, b`.
`--promotion` says `1 level disagrees with the ledger`, `2 levels disagree with the ledger`, or
`no levels disagree with the ledger`.
A script must read `summary.exitCode`, and not the text. These words change no exit code.

After 0.27.0, a watch of `strata-preflight` ends when the document of the cluster has
`metadata.isDeleted`, also when `status.state` is not `Deleted`. Before, it read until the limit,
and each rule that passed became an error with exit `2`. Now the exit code is `0` when no counted
rule failed, as it is for the state `Deleted`. The verdict says that the cluster is gone: see
[the watch](../commands/preflight/watch.md).
The terminal form of `strata consumers` and `strata list` colors a cluster state as
`strata-preflight --verbose` does. Green is `Running`, yellow is a build, and red is `Error`,
`Deleting`, or `Deleted`.

After 0.29.0, `compare --json --full` writes the field `unified`. `--json` ignored `--full`
before, so the document was the same with and without it. The text is the text that `--full`
prints. A secret that Palette masks stays `********` in it, and no value of a cluster variable is
in it. See [The field unified](./documents.md#the-field-unified).

After 0.29.0, two options are new, and both only add:

- `verify --full` gives the unified diffs of a record that drifted, as `compare --full` does. For
  one record, the report prints them, and `--json` writes `unified` in `packs[]`. With many
  records or `--summary`, it changes the JSON alone.
- `behind --pin <layer>/<name>` reports the pins of one pack, such as `addon/cert-manager`. It
  compares the move and asks Palette about it, and it reads no other pack. A key that no record
  pins from a registry gives the error `usage` and exit `2`, before any request. `--pin` with
  `--no-impact` gives a usage error of the command line and exit `2`.

After 0.32.2, the error kind `not-archive` is new. `same-release --allow renumber` gives it when
Palette answers the download of a profile version with a file that strata cannot read. See
[Errors](./errors.md).

After 0.32.2, each command that reads Palette takes `--project <uid>` and `--project-name
<name>`, and each one only adds. Before, `list` and `verify` alone took them. `compare` and
`same-release` also take `--project-a`, `--project-name-a`, `--project-b`, and
`--project-name-b`, the project of each side. Each side flag of `same-release` takes two refs:
with three refs or more, it gives the error `usage` and exit `2`, before any request. See
[Environments in the projects of one tenant](../use-cases/projects.md).

After 0.33.0, `list` takes the singular of each kind: `profile`, `cluster`, `project`, and
`filter`. Each one sends the requests and prints the output of its plural, so it only adds.
Before, strata refused it with a usage error of the command line and exit `2`, before any
request. See [What to expect](../commands/list.md#what-to-expect).

After 0.33.0, `behind --behind-only` is new, and it only adds. The terminal report and the
markdown omit each pin and each profile version that is current. The first line, the exit, and
the JSON do not change. See
[Only the rows that are behind](../commands/behind.md#only-the-rows-that-are-behind).

After 0.33.0, `snapshot` of a cluster or of a set can write a new note on standard error. It
names each variable in clear whose name reads as a secret, and never gives its value. `-q`
hides it, and the exit and the root do not change. `snapshot --help` says it after the options.
See [What a cluster record holds](../commands/snapshot/cluster.md#what-a-cluster-record-holds).

After 0.33.0, `list` takes the kind `registries`, and its singular `registry`. It lists each
registry that the key can see, with one request, so it only adds. `list --detail` is new too:
see [Release 0.34.0](#release-0340-changes-that-need-action) for the two flags that it replaces.

The terminal text and the markdown can change in any release. The candidate
file rejects fields that it does not know. So a file with a field from a later
release fails on an older strata with `candidate-invalid`. A new value of a
closed set, such as a new `type` of a layer, fails in the same way. A person
writes the file, so strata refuses the value and does not guess.

### The order of versions

After 0.25.0, strata orders two versions as Palette does, by Semantic Versioning
2.0.0, when both parse. A version parses when it has one to three numbers. It can
have a `v` before them, a pre-release after `-`, and build data after `+`. A
pre-release is below its version: `1.0.1-rc.1`, `1.0.1-mr12.345`, and
`1.0.1-g0123456789ab` are below `1.0.1`. Build data has no precedence, so `1.0.1+2`
equals `1.0.1`. Before, strata put a pre-release above its version.

A string that does not parse keeps the natural order of its numbers and its text.
`22.04`, `1.30.6`, and `LTS__24.x` keep their order. A string that does not parse
is above each version that parses, and the empty string is the lowest. Three
results change:

- **`behind` names no pre-release as a newer version of a pin that is not a
  pre-release.** `1.0.1-g0123456789ab` is no newer version of the pin `1.0.1`.
  The option `--pre-release` names them. A pin that is a pre-release has its final
  version and each later version as newer versions. Before, a registry with such a
  pre-release made `behind` exit `1`. Now it exits `0` when nothing else is newer.
- **`<name>@latest` is the highest version that is not a pre-release.** A name
  that has pre-releases only gives its highest pre-release. This holds for a
  profile, an app profile, and `pack:<name>@latest`. An exact version still names
  a pre-release.
- **`strata packs` lists a pre-release below its version.** `latest` marks the
  highest version by the new order. A live check compares it with the version
  that Palette marks with `latestVersion`. `paletteLatest` stays in the document.
  `--latest` adds the version of Palette only when it is not the highest. This
  can happen for a version that does not parse. Release 0.28.0 changes `latest`:
  see [the section of release 0.28.0](#release-0280-changes-that-need-action).

Three more results follow from the order:

- **Two versions that differ only by a `v`, a missing `.0`, or build data are one
  version.** `1.2` equals `1.2.0`, and `v1.2.3` equals `1.2.3`. When a profile
  holds both, `<name>@latest` gives `profile-name-ambiguous`. `versionMove` is absent
  for such a pair.
- **A version that does not parse is above each version that parses.** Examples
  are `1.2.3.4` and `1.0.0-a_b`. So `<name>@latest` gives `1.2.3.4` in place of
  `2.0.0`, and `strata packs` lists it first. `behind` names no three-number
  version as newer than the pin `1.2.3.4`. Release 0.33.0 reads such a version
  by its first three numbers: see
  [the section of release 0.33.0](#release-0330-changes-that-need-action).
- **`strata list` orders the profiles by the same order.**

Release 0.33.0 follows the order of Palette for a version that does not parse.
The code of Palette gives that order, and no live run shows it: see
[The order of versions](../internals/palette/profiles.md#the-order-of-versions).
Where Palette gives no order or reads no version, release 0.33.0 follows the
order of the Rust crate `versions` 8.0.1. So `1.2.develop` is a pre-release of
`1.2.0`, and `develop` is below each version.

`strata-diff/1` has the new field `versionMove`, in the document and in each
entry of `packs[]`. It is `forward` when side B has the higher version, and `back`
when side B has the lower. It is absent when a side has no version, and when the
two versions have the same precedence. The id stays, because a reader ignores a
field that it does not know. `scripts/ci/merge-gate.sh` reads `versionMove`, and
it does not sort the versions as text now. A move between a version and its
pre-release gives the other verdict: see
[Release 0.26.0](#release-0260-changes-that-need-action).

## Release 0.43.0: changes that need action

Release 0.43.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **The terminal UI has four more screens, and its header shows the roles of
  the key.** See [strata tui](../commands/tui.md).
  - The screen `:profiles` shows each profile version in the scope. `--print
    :profiles --json` writes the documents of `list`, `behind`, and `consumers`.
    See [The screen `:profiles`](../commands/tui.md#the-screen-profiles).
  - The filter `/` keeps a row when one of its cells holds the text. Before, it
    read the path and the subject of a record only.
  - The screen `:clusters` shows each cluster and each saved tag filter.
    `strata tui --print :clusters` prints it.
  - The header of the UI has a second line, with the roles of the key. At its
    start, the UI sends three more requests at tenant scope, such as
    `GET /v1/users/info`. See
    [The roles of the key](../internals/palette/clusters.md#the-roles-of-the-key).
    `--print` sends none of them, and its output and its exit do not change.
  - The UI has the screens `:registries` and `:packs` too.
    `strata tui --print` takes a screen as `:` takes it, such as
    `':packs NAME'`.
- **The terminal UI judges each read as its command does. Only the key `R` asks
  the repave question.** See
  [The reads and the questions](../commands/tui.md#the-reads-and-the-questions).
  - `strata tui --print` exits `2` when a command of the screen exits `2` on its
    document. So a `consumers` document with no consumer and a cluster that
    strata could not read fails now. A row with an error no longer fails when
    its command exits `0` or `1`, such as a cluster that `list` could not read.
  - A glob that matches no file makes no read fail. Before, `--print :clusters`
    exited `2`, with `matched no files` for each cluster. A glob that is no
    valid pattern does not change: each read of the glob fails, as
    `strata verify` of that glob fails. So `--print :records` exits `2`.
  - `--print :clusters --json` no longer writes the documents of
    `compare RECORD cluster:NAME --repave`. Enter on a cluster no longer asks
    Palette that question: the key `R` asks it.
  - Each screen reads `behind` with `--no-impact`, so `--print SCREEN --json`
    writes `behind ... --no-impact`. On the detail of a profile version, the
    key `a` asks `behind GLOB` for the impact of each move.
  - The header names the read that failed, as the status line does.
- **`d` in the terminal UI opens the diff of two marked rows of each screen,
  side by side.** See
  [Compare two marked rows](../commands/tui.md#compare-two-marked-rows).
  - Space marks a row of `:records`, `:profiles`, or `:clusters`, or a version
    of a pack. Before, it marked each row, also a registry.
  - The diff of two versions of a pack gives each line of the two sides. Before,
    it gave one line for each pack that changed.
  - `--print ':packs NAME A B' --json` names the screen
    `:compare pack:NAME@A pack:NAME@B`. Before, it named it `:packs`.
  - `R` in a diff with a cluster side asks Palette the question of
    `compare --repave`. `S` shows the answer of `same-release` for the marked
    records. `--print` takes `':compare A B'` and `':same-release A B'`.
- **The terminal UI writes a local file on a key. `a` on a record asks about
  one move.** See
  [The keys that write a file](../commands/tui.md#the-keys-that-write-a-file).
  - `s` writes a record, `c` a candidate file, and `o` the report of a screen,
    as `snapshot -o`, `candidate -o`, and `--format` write them. A file that
    exists needs a second yes.
  - The detail of a record reads `behind RECORD --no-impact`, so its document
    has no `bump`. `a` on a pack line of the detail asks about one move, with
    `behind RECORD --pin LAYER/NAME`. See
    [The reads and the questions](../commands/tui.md#the-reads-and-the-questions).
  - `strata tui --print` takes `--keys`. It exits `2` when a write of a key
    fails.
- **`strata consumers pack:<name>@<version>` gives the profile versions that pin
  the pack version, and the consumers of each one.** See
  [Where a pack version runs](../commands/consumers.md#where-a-pack-version-runs).
  - Before, a pack ref gave the error `profile-ref-required` and exit `2`. Now
    the exit is `0`, `1`, or `2`, as for a profile version.
  - `--json` writes the new document
    [`strata-pack-consumers/1`](./documents.md#strata-pack-consumers1).
    `strata schema pack-consumers` prints its schema.
  - A pack ref with `@latest`, or in a project, gives the error `usage`.
- **`strata packs` gives the cloud types of a version in name order.**
  - Before, `cloudTypes` of [`strata-packs/1`](./documents.md#strata-packs1)
    and the column of the clouds kept the order of the answer of Palette.
  - For a pack of the cloud type `all`, that order changes on each read: see
    [A pack that supports a cloud](../internals/palette/packs.md#a-pack-that-supports-a-cloud).

### For a user of the library of strata

- **`render::Renderer` has the new method `render_pack_consumers`.** A type
  that implements the trait must implement it. `ops::pack_consumers`,
  `ops::PackConsumersReport`, `ops::PinningProfile`, `ops::ConsumedPack`, and
  `ops::PACK_CONSUMERS_SCHEMA` are new.
- **`render::move_lines` is new.** It gives the bump of a pin of `behind`, the
  checks of strata, and the answer of Palette.

## Release 0.42.0: changes that need action

Release 0.42.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **`strata` with no arguments on a terminal opens the terminal UI.** When
  standard input and standard output are terminals, `strata` runs `strata-tui`
  beside it. See [strata tui](../commands/tui.md).
  - With no terminal, `strata` prints the usage and exits `2`, as before. So a
    script or a pipeline sees no change.
  - On a terminal, `strata --help` prints the usage.
  - When `strata-tui` is not installed, `strata` prints the usage and one line
    that says how to install it. Then it exits `2`.
- **A binary that strata cannot run gives a new message.** `strata preflight`
  says that the installer puts each binary in one directory. Before, it said
  both. The kind `usage` and the exit `2` stay.
- **`UPSTREAM` lights only for other content under the same version.** A new
  version, a moved floating tag, and a renumber give no `UPSTREAM`. They give
  `IDENTITY`. The line `upstream digest` under the pack still shows the new
  digest. See [The change flags](./impact.md#the-change-flags).
  - A script that reads `packs[].upstream` of `compare --json` as a move of the
    digest must compare `packs[].a.upstream` and `packs[].b.upstream`.
  - The impact level of each change stays the same.
  - Release 0.41.0 set `UPSTREAM` for each move of the digest.
- **A pack uid that Palette mints prints `uid minted by Palette` in place of
  `IDENTITY`.** The terminal and the markdown report print it.
  `packs[].identity` and `packs[].mintedUidOnly` of the JSON stay.
- **The version of a pack names its floating tag when the tag names another
  version now,** such as `1.65.x: 1.65.0 -> 1.65.1`. The terminal and the
  markdown report print it. A script that reads the version column must skip
  the tag. The JSON does not change.
- **Two rules of `strata preflight` read the fields that the build reads.** See
  [A value that Palette reads](./preflight-rules.md#a-value-that-palette-reads).
  - `azure-private-api-server` reads no `infraLBConfig` on AKS. So an AKS body
    with an internal load balancer in `infraLBConfig` gives `PASS` now. Before,
    it gave `FAIL`.
  - On AKS, `azure-private-api-server` reads `privateDNSZone` from
    `managedControlPlane.apiServerAccessProfile` of the values of the Kubernetes
    pack. Before, it read the field of the cloud config. So a zone with another
    name gives `FAIL` in the values of the pack, and `PASS` in the cloud config.
    The modes `System` and `None` give `PASS` in any case.
  - `maas-os-image` gives `FAIL` for a `pack.osImageOverride` of `generic-byoi`
    that the build refuses, such as a file with a dot in its name. Before, it
    gave `PASS`.
  - An annotation `imageId` that names the file `.tar.gz` with no name now gives
    the `FAIL` of "unsupported image", as the build does. Before, it gave the
    `FAIL` of the form of the file.
- **The values line of a pack whose version moves counts the values from the new
  version,** such as `(25 from the new version)`. `compare`, `verify`, and the
  markdown report print it at the end of the line. See
  [The values that came with the new version](./impact.md#the-values-that-came-with-the-new-version).
  - When strata does not read the default values, the line says why, such as
    `(default values not read: no connection to Palette)`. Two record files
    connect to nothing.
  - With `--full`, each value that came with the new version ends with
    `(from the new version)`.
  - A script that reads the line of the values must skip the text in
    parentheses.
  - `compare` with a side that Palette answers, and `verify`, send
    `GET /v1/packs/{uid}` for the two versions of each such pack. An error of
    the read, apart from 404, stops the command, as an error of the read of the
    schema of a pack does.
  - The flags, the impact level, and the exit code do not change.

### For a user of the library of strata

- **`diff::PackDiff::upstream` is `true` only when the version is the same.**
  For a move of the digest, compare `upstream` of the two sides, `a` and `b`.
  No signature changes.
- **`diff::Leaf` has the new field `from_new_version`, and `diff::ValuesDiff`
  the new field `version_defaults`.** A struct literal or a pattern with no `..`
  must name them. `diff::VersionDefaults`, `diff::ValuesDiff::from_new_version`,
  and `ops::read_version_defaults` are new. `ops::compare` reads nothing from
  Palette, so it reads no default values: call `ops::read_version_defaults`
  after it. `ops::verify` reads them.

## Release 0.41.0: changes that need action

Release 0.41.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **`same-release`, `compare`, and `verify` name a masked value of a Secret in a
  manifest.** The path is under the manifest, such as
  `manifests[name=db].stringData.token`. See
  [A Secret in the content of a manifest](../internals/palette/profiles.md#a-secret-in-the-content-of-a-manifest).
  - `masked` of a pack of `compare --json`, and `pairs[].masked[].paths` of
    `same-release --json`, hold such a path. So a pack with no mask in its
    values can have `masked` now.
  - A script that reads each path as a path of the values must skip a path
    that starts with `manifests[name=`.
  - Release 0.40.0 named only the masked values in the values of a pack.
- **Seven rules of `strata preflight` follow the code of Palette in more cases.** See
  [A value that Palette reads](./preflight-rules.md#a-value-that-palette-reads).
  - `pack-cloud-support` reads each pack against the cloud type of its profile, and skips a
    profile of the cloud type `all`. So a pack of such a profile gives `PASS`. Before, it gave
    `FAIL` when the pack did not list the cloud type of the cluster. The title of the rule is "Each
    pack version supports the cloud type of its profile", and the owner of its fix is `none`. See
    [The checks that wait for a call of the route](./preflight-rules.md#the-checks-that-wait-for-a-call-of-the-route).
  - `edge-overlay-cidr` reads an IPv4-mapped IPv6 host, such as `::ffff:100.64.128.1`, as its
    IPv4 address. Before, such a host gave `FAIL` with `EdgeNativeConfigNotSupported`. It reads an
    IPv4-mapped CIDR with a prefix of 96 or more as an IPv4 range. A prefix that Palette does not
    take, such as `/33` for IPv4, now gives `FAIL` with `InvalidCidr`.
  - `aws-quotas` does not count an AWS pool with the annotation `node-tenancy: dedicated-host`. It
    counts an AWS control plane pool with the capacity type `spot`. Before, it did the opposite
    for both.
  - `maas-os-image` reads the image annotations of a `generic-byoi` pack. Such a pack with no
    image annotations gives `FAIL` with `MissingPackImageAnnotations`. Before, the rule read only
    the three values of the pack.
  - Each message of `edge-two-node` names `ClusterCreationFailed`, the code of the create, and the
    code of its cause. The message of the k3s engine also names `TwoNodeClusterPackMissing` of the
    validate route.
  - `api-endpoint-reach` applies to AWS and EKS alone. Before, it named GCP and GKE too, and gave
    `PASS` there.
  - The message of `edge-vip-multi-node` for the type `DDNS` with no host says that no route
    refuses it, and that no live run shows the build.
  - `rules[].title`, `rules[].engines`, `rules[].check`, `rules[].what`, `rules[].fix`, and
    `rules[].evidence` of `--rules --json` hold the new texts and programs.
- **`compare --repave` sends another body for a move.** It names the profile that the cluster
  runs, with the uid of the version in `replaceWithProfile`. `packValues` holds each pack of the
  version, with the values as the record holds them. Each variable and macro stays as text.
  Palette then gives the values of the cluster to the variables of the two sides. See [The body
  of a move](./cases/compare.md#the-body-of-a-move).
  - Before, the body named the version by its uid alone. Palette gave each variable of the
    version its default. So the same OS and Kubernetes text could get a repave, at each key that
    reads a variable with another value on the cluster.
  - When the move changes the version or the name of an OS or Kubernetes pack, the body names
    the version by its uid, as before. Palette takes a pack with another tag from the profile that
    the cluster runs, so only that body shows the new version.
  - A version that reads a variable that the cluster does not give now can get a repave at that
    key. The route of a cluster template takes the profiles by uid, as before.
- **A key from a profile variable has a mark.** The `palette` line gives `from a variable` after
  the key. `paletteRepave.reasons[].variableKeys` lists the key. See [A key from a
  variable](./cases/compare.md#a-key-from-a-variable).
- **A repave of Palette below the level `may-repave` has its own note.** The note names the two
  answers. The impact table finds no OS or Kubernetes change that repaves. The note replaces the
  note "the table does not describe its upgrade engine" for that case. That note stays for the
  level `repave` and no repave of Palette.
- **Each record masks the password fields of the schema.** Strata reads the
  schema of each pack, and writes `********` over each such value. The route is
  `GET /v1/packs/{uid}`. This holds for a published version, a
  draft, a cluster, an edge host, a cluster group, and the update that waits for
  a cluster. It holds for a candidate too. The record of a pack of a registry
  reads no schema. See
  [Secrets in the values](../internals/palette/profiles.md#secrets-in-the-values).
  - Release 0.40.0 masked only the packs of a draft by the schema. For each
    other pack, it kept the values as Palette served them.
  - The `valuesHash`, `hash.authored`, `hash.node`, `contentDigest`, and `root`
    of a record change when a pack holds such a value in clear. This holds also
    under a key that names no password. `verify` of an older such record shows a
    change. A value that holds `********` already keeps its text, so the
    other records do not change.
  - A record of a published version or of a cluster now reads the schema of
    each pack, one time in a command. Each failure of that read but a 404 stops
    the record.
  - The record of a candidate, from `snapshot --from-candidate`, reads the
    schema of each pack of a registry too. Its root changes when the values of
    the file hold such a value in clear. The root then equals the root that
    strata records for the version after the publish.
  - A pack with a password field and values that the parser cannot read gives
    `serialize` in each such record. The message names the template, such as
    `the values of the published pack grafana`.
  - The progress note of the read is now
    `reading the schema of pack <uid> to find its password fields`.
- **The check of the binary tag decodes each escape of a tag token.** A token
  that decodes to `!!binary` can be the tag. See
  [The tag of binary data](../internals/palette/profiles.md#the-tag-of-binary-data).
  - A text whose tag token decodes to `!!binary` gives `serialize` in each mask
    that reads keys. Release 0.40.0 recorded some such texts.
  - Release 0.40.0 refused each tag token that starts with `!!` and holds a
    `%`, such as `!!str%20`. Such a text now gives a record when its tag is not
    the tag of binary data.
- **`--raw-dir` masks each field that holds the digest of the content of a
  Secret manifest.** See
  [A Secret in the content of a manifest](../internals/palette/profiles.md#a-secret-in-the-content-of-a-manifest).
  - This holds for the saved answers of a published version, a draft, a
    cluster, an edge host, and a cluster group.
  - A directory that an earlier release saved can hold such a field in clear.
    Save it again with `--raw-dir`, and delete the old directory.
  - The record and its root do not change.
- **A `pack:` ref beside another kind of ref compares its layer alone.** See [Compare a pack
  version with its layer in a
  profile](../use-cases/pack-versions.md#5-compare-a-pack-version-with-its-layer-in-a-profile).
  - The other side holds only the pack of that name, and the variables that its values use.
    `rootA` or `rootB` of that side covers only these, so it is not the root of its record.
  - Each pack has the impact `none`, so `summary.maxImpact` is `none`.
  - The exit follows the layer: `0` when the layer holds the pack as the registry gives it.
    Before, the exit was `1` for each such pair.
  - A note names the pack. It replaces the note "the two sides are not releases of each other"
    for this pair. That note stays for two packs of two names.
- **The leaves of a list compare by the longest common run.** This holds for each leaf of
  `compare`, `verify`, and `same-release`. See [The diff document](./documents.md).
  - One item that goes from the middle of a list is one `removed` leaf. Before, each item after
    it was a `changed` leaf too. The counts `changedCount`, `addedCount`, and `removedCount` agree.
  - An item that only side A holds has its index on side A. Each other item has its index on
    side B. Before, the two sides had one index.
  - A list of objects with a unique `name` uses `[name=<value>]` only when the items of both
    sides have one. Before, each side read its own list.
  - A scalar or an empty container against a list or a map with items is one `changed` leaf. `old` and `new` hold the whole value of each side. Before,
    the path was a `removed` leaf, and each item was an `added` leaf.
  - The leaves sort by their segments, so an index sorts as a number: `images[4]` comes before
    `images[10]`.
- **`compare --full` and `verify --full` show each long value whole.** Before, they cut a value of
  more than 120 characters.
- **The unified text has no line `\ No newline at end of file`.** Each side ends with a line break
  in the diff. So the last line of a text with no line break does not show as changed. This holds
  for the text of `--full` and for the field `unified`.
- **A value that becomes a profile variable ends with `(from a variable)`.** The terminal report
  and the markdown comment show it. It marks a changed value that reads a variable on side B
  alone. The JSON document does not change.

### For a user of the CI drop-ins

- **An option with no value, or with an empty value, stops `observer-propose.sh` and
  `observer-records.sh` with exit `2`.** A value of only spaces is empty too. The message names
  the option, and the script calls nothing. Before, bash stopped the script with exit `1`, and the
  script used a value of only spaces. See
  [Approve the records with a pipeline](../automation/observer.md#approve-the-records-with-a-pipeline).
- **An empty secret `kubeconfig` stops `observer-propose.yml` and `observer-publish.yml` before
  the first checkout.** The first step exits `2`, and the message names the secret. A value of
  only spaces and new lines is empty too. Before, the job wrote an empty kubeconfig, and the
  error of kubectl named no secret. See
  [The reusable workflows](../install.md#the-reusable-workflows).

### For a user of the library of strata

- **`snapshot::Pack::masked_paths` gives the masked values of the manifests
  too.** Each one has a path under its manifest, as above. No signature
  changes.
- **`api::Palette::fetch_profile`, `profile_raw`, `fetch_subject`,
  `subject_raw`, and `with_pending` read the schema of each pack.** They send
  `GET /v1/packs/{uid}` one time for each pack. The `Palette` value keeps each
  schema for its later reads. They write the mask over each password field
  of the schema, as above. No signature changes. A lock holds the schemas, so
  `Palette` stays `Sync` when its client is `Sync`, as `HttpApi` is.
- **`candidate::resolve`, `ops::snapshot_from_candidate`, and
  `ops::snapshot_from_loaded` read the schema of each pack of a registry.** They
  mask each password field of the schema, as above. The mask is in `raw` of
  `ResolvedCandidate` and in the record. Such a pack with values that the parser
  cannot read gives `Error::Serialize`. No signature changes.
- **`api::RawProfile::save_dir` and `api::RawCluster::save_dir` mask each field
  that holds the digest of the content of a masked manifest**, as `--raw-dir`
  does above. No signature changes.
- **`render::Renderer::render` takes a `diff::Full` in place of a `bool`.** Give
  `Full::Off` for `false`, and `Full::Lines` for `true`. `Full::NoComments` is the
  text of `--full --no-comments`, and `Full::of_flags` gives the value of the two
  flags. An implementation of the trait must take the new type.
- **`diff::leaf_diff` and `diff::compute` follow the new rules above.**
  `diff::Segment` has `PartialOrd` and `Ord`, in the order of the paths.

## Release 0.40.0: changes that need action

Release 0.40.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### First: the masks of a cluster group, of a draft, of a pack, and of a manifest now cover more values

- **The mask of a cluster group now covers keys that differ only in a tag.** An
  example is `!custom "password"` beside `password`. Strata keeps the two keys
  apart, and writes `********` over the value of each. See
  [The saved answers of Palette](./cases/snapshot.md#the-saved-answers-of-palette).
  - Releases 0.20.0 to 0.39.0 read such keys as one key. So a saved directory
    of such a group could keep the value of one key in clear.
  - Only a program that calls `RawCluster::save_dir` saves the directory of a
    cluster group.
  - The `hash` of the tier `policy` of such a group changes, because
    `valuesHash` covers the masked text.
- **The mask of a cluster group now covers values with an integer of 65 to 128
  bits.** An example is `size: 123456789012345678901234567` beside a password.
  Such values now parse, so strata finds each password in them. See
  [Numbers](../internals/hashes.md#numbers).
  - Releases 0.20.0 to 0.39.0 did not parse such values. So a saved directory
    of such a group kept each password in clear.
  - The `valuesHash` of such a group covered the text with each password in
    clear. Now it covers the canonical form with the mask, so the `hash` of the
    tier `policy` changes. A new password changes no hash now.
- **A saved directory of a cluster group holds no values that the parser cannot
  read.** Strata cannot find each password in them. Such values can have two
  equal keys, or a line that does not parse. So `save_dir` gives `serialize`,
  which names `cluster.json`, and writes no file. See
  [Values that the parser cannot read](../internals/hashes.md#values-that-the-parser-cannot-read).
  - Releases 0.20.0 to 0.39.0 saved such values as they are, with each password
    in clear.
  - The record of such a group does not change: it holds no values.
- **The mask of a draft reads the values as the canonical form reads them.** So
  it covers a value with a tag. It also covers a value beside an integer of 65
  to 128 bits, and each document of the values. It reads a merge key `<<` too.
  The mask of the console address of a pack of virtual machines reads the
  values in the same way. See
  [Secrets in the values](../internals/palette/profiles.md#secrets-in-the-values).
  - Releases 0.17.0 to 0.39.0 kept such values as they are. So a record of a
    draft, and a directory that `--raw-dir` saved, could keep a password in
    clear. Releases 0.34.0 to 0.39.0 could keep a console address in clear in
    the same way.
  - The `valuesHash`, `hash.authored`, `hash.node`, `contentDigest`, and `root`
    of such a record change, because the values hold the mask now. So do these
    hashes of a record of a profile, a cluster, or a candidate with such a pack
    of virtual machines. `verify` of an older such record shows a change.
- **A pack of a draft with a password field and values that the parser cannot
  read gives `serialize`.** The message names the pack. Strata writes no record
  of the profile, and `--raw-dir` saves no file.
  - Releases 0.17.0 to 0.39.0 kept such values as they are, with each password
    in clear.
- **The mask of a draft covers each key of a password field that differs only
  in a tag.** An example is `!custom token` beside `token`. See
  [Secrets in the values](../internals/palette/profiles.md#secrets-in-the-values).
  - Releases 0.17.0 to 0.39.0 masked the key with no tag alone. So a record of
    such a draft could keep the value of the other key in clear.
  - The `valuesHash` of such a record covers the masked text, so it changes.
- **Strata masks each password in the values of a pack by its key.** Palette
  masks only a value whose schema format is `password`. Now strata also writes
  `********` over each value whose key ends with `password`, in capitals or
  not, as for a cluster group. This holds for a published version, a draft, and
  a cluster. See
  [A key that names a password](../internals/palette/profiles.md#a-key-that-names-a-password).
  - Each release before 0.40.0 kept such a value in clear in a record, and in a
    directory that `--raw-dir` or `save_dir` saved.
  - The `valuesHash`, `hash.authored`, `hash.node`, `contentDigest`, and `root`
    of a record with such a value change, because the values hold the mask now.
    `verify` of an older such record shows a change.
  - `compare --repave` sends the value of the cluster in place of each such
    mask. See
    [A password of a pack](./cases/compare.md#a-password-of-a-pack).
- **The params of a pack get the same mask.** An example is the property
  `dbPassword` of a tier of an app profile.
  - Each release before 0.40.0 kept such a param in clear in a record.
  - The `hash.authored`, `hash.node`, `contentDigest`, and `root` of such a
    record change. `verify` of an older such record shows a change.
- **The masks of a cluster group and of a pack keep a user macro.** An example
  is `adminPassword: '{{.spectro.macro.db_admin}}'`. The name of a macro is no
  secret. In the values of a pack, `snapshot --macros` keeps the digest of its
  value. See
  [A key that names a password](../internals/palette/profiles.md#a-key-that-names-a-password).
  A record of a cluster group shows the name of the macro, with no digest: see
  [The config that a cluster group gives](./cases/snapshot.md#the-config-that-a-cluster-group-gives).
  - Releases 0.20.0 to 0.39.0 wrote `********` over such a value of a cluster
    group. So a record of such a group did not show which macro the value
    names.
  - The `valuesHash` of such a group covers the macro now, so the `hash` of the
    tier `policy` changes.
- **A pack whose values the parser cannot read gives `serialize` when they can
  hold a password.** Their text holds `password` or a backslash. `Password` and
  `PASSWORD` count too. The values of a pack of virtual machines can hold the
  console address, so they give it too. The message names the pack. Strata
  writes no record, and `--raw-dir` and `save_dir` save no file.
  - Each release before 0.40.0 kept such values as they are, with each
    password in clear. Releases 0.34.0 to 0.39.0 kept the console address in
    clear in the same way.
- **Strata masks each value of a Secret in the content of a manifest.** Palette
  serves the content with no mask. Now strata writes `********` over each value
  of `data` and `stringData` of each Secret, in each document and at each depth.
  It also writes `********` over the digest of such a manifest, because the
  digest is a digest of the content. This holds for a published version, a
  draft, a cluster, an edge host, a cluster group, and an app profile. See
  [A Secret in the content of a manifest](../internals/palette/profiles.md#a-secret-in-the-content-of-a-manifest).
  - Each release before 0.40.0 kept such a value and its digest in a record,
    and in a directory that `--raw-dir` or `save_dir` saved.
  - The `contentHash`, `hash.authored`, `hash.node`, `contentDigest`, and
    `root` of a record with such a value change, because the content holds the
    mask now. `verify` of an older such record shows a change. A new value of a
    Secret changes none of these hashes now.
  - `notifications.json` of a cluster directory holds `********` in place of
    each `manifestDigest` and `appTierManifestDigest` of an event. An event
    gives no content, so strata masks each such digest. No record changes.
  - Content that the parser cannot read gives `serialize` when its text holds
    `Secret` or a backslash. The message names the manifest. Strata writes no
    record, and `--raw-dir` and `save_dir` save no file. Each release before
    0.40.0 kept such content as it is.
  - The mask reads a merge key `<<` as Kubernetes reads it. So a Secret that
    gets its `kind`, `data`, or `stringData` from a merged map gets the mask.
- **Each mask covers each copy of a masked value that an alias makes.** An
  alias is a copy of its anchor. In a document that can hold an alias, strata
  writes `********` over each scalar that is the same as a masked value. This
  holds for the values of a pack and of a cluster group, and for a field of the
  schema of a draft. It also holds for the console address and the content of a
  manifest. See
  [An alias of a masked value](../internals/palette/profiles.md#an-alias-of-a-masked-value).
  - Each release before 0.40.0 kept such a copy in clear in a record, and in a
    directory that `--raw-dir` or `save_dir` saved.
  - The `valuesHash`, `contentHash`, `hash.authored`, `hash.node`,
    `contentDigest`, and `root` of a record with such a copy change. The
    `hash` of the tier `policy` of such a cluster group changes too.
  - A key that is the same as a masked value gives `serialize`, which names the
    pack or the manifest. So do such values of a cluster group with a key that
    is a map. Strata writes no record, and `--raw-dir` and `save_dir` save no
    file.
  - The read of a draft also writes the masks of a record over the values of a
    pack with a password field. So the mask finds each copy in the values as
    Palette gives them, also when the mask of a field writes the values again.
- **Each mask that reads keys refuses the tag of binary data.** Kubernetes and
  Helm read a scalar with the tag `!!binary` as other text. So a key or a
  `kind` with the tag can hide a secret from the parser of strata. Values of a
  pack or of a cluster group, and content of a manifest, that can hold the tag
  give `serialize`. The message names the pack, the manifest, or the values of
  the cluster group. Strata writes no record, and `--raw-dir` and `save_dir`
  save no file. See
  [The tag of binary data](../internals/palette/profiles.md#the-tag-of-binary-data).
  - Each release before 0.40.0 recorded such a text. A key or a `kind` with the
    tag could keep a secret in clear in a record and in a saved directory.
- **Save each such directory again with 0.40.0, and take each such record
  again.** Then search each repository that holds one. Look for a value in
  clear under a key that names a password, and in `data` or `stringData` of a
  Secret in a manifest. Look at each anchor and alias of such a value too, and
  at each text with the tag of binary data. A repository keeps an older
  directory and an older record in its history. Change each password and each
  value of a Secret that you find in clear.

### For a user of the command line or of a document

- **A map with two keys of one text does not parse.** An example is `1.5`
  beside `"1.5"`. Other examples are `true` and `"true"`, `null` and `"null"`,
  and two keys that differ only in a tag. The values or the manifest get
  `valuesParseError` or `contentParseError`, and the hash covers the trimmed
  text. Before, the canonical form kept the last of the two keys. So a change of
  the value of the first key changed no hash. See
  [Two keys with the same text](../internals/hashes.md#two-keys-with-the-same-text).
  - `valuesHash`, `contentHash`, `hash.authored`, `hash.node`, `contentDigest`,
    and the `root` of a version that holds such a map change. The `hash` of the
    tier `policy` of a cluster group with such values changes too.
  - `valuesCanon` is `null` for such values. Before, it held the map with one
    of the two keys. A pack with such values has no `presetOptions`.
  - `verify` of an older record that holds such a map shows a change.
  - `compare` of an older record and a new record of one release shows
    `AUTHORED` and "the version was edited in place". It exits `1`.
  - `same-release` of the two gives `NOT THE SAME RELEASE` and exit `1`.
  - Take each such record again with 0.40.0. A record with no such map keeps
    its root.
- **Values with an integer of 65 to 128 bits parse.** 128 bits hold such an
  integer, and 64 bits do not. It has about 20 to 39 digits, such as
  `123456789012345678901234567`. The canonical form holds it as it holds a
  larger integer: as its text in quotes, or as its float when the float holds
  it. Before, the values or the manifest got `valuesParseError` or
  `contentParseError`, and the hash covered the trimmed text. See
  [Numbers](../internals/hashes.md#numbers).
  - `valuesHash`, `contentHash`, `hash.authored`, `hash.node`, `contentDigest`,
    and the `root` of a version that holds such an integer change. The `hash` of
    the tier `policy` of a cluster group with such values changes too.
  - `valuesCanon` holds the values. Before, it was `null`. A pack with such
    values can have `presetOptions` now.
  - `verify` of an older record that holds such an integer shows a change.
  - `compare` of an older record and a new record of one release shows
    `AUTHORED` and "the version was edited in place". It exits `1`.
  - `same-release` of the two gives `NOT THE SAME RELEASE` and exit `1`.
  - Take each such record again with 0.40.0. A record with no such integer
    keeps its root.
- **A number of an answer of Palette keeps its digits.** Strata reads each JSON
  answer with the rule of [Numbers](../internals/hashes.md#numbers). It reads
  each file of a saved directory with the same rule. Before, it read a number
  that no 64-bit integer holds as its float. So two numbers that differ after
  the 17th digit had one value.
  - The `fields` of a tier hold such a number as a string, and its `hash`
    covers each digit. So the `hash` of a tier that holds one changes. `verify`
    and `compare` of an older record then name a change of that tier, with the
    same exit. Take the record again. The tiers are outside the root.
  - A directory that `--raw-dir` saves holds such a number as a string, in
    quotes. Before, it held the float.
- **`same-release` compares each digit of a number of `pack.json`.** It reads
  the file of a pack archive with the rule of
  [Numbers](../internals/hashes.md#numbers). Before, it read a number that no
  64-bit integer holds as its float. So two files that differ only after the
  17th digit of such a number had one digest. See
  [The archives of the two builds](./cases/same-release.md#the-archives-of-the-two-builds).
  - A renumber whose two `pack.json` differ only in such a number now gives
    `archive: other files`, and `archivesChanged[]` names `pack.json`. The pair
    is `different`, and `same-release` exits `1`. Before, it gave
    `archive: same files`.
  - The digest of a `pack.json` with no such number does not change. No record
    and no root change: a record holds no digest of an archive.
- **A header line of `--full` is one line.** Each control character of a pack key or a
  manifest name is an escape, such as `\n`. This holds on the terminal, in the markdown, and in
  the field `unified` of `--json`. Before, a line break or a carriage return of such a name
  started a new line in the header. The field `unified` held each name as Palette gave it. See
  [A control character of a text of Palette](./formats.md#a-control-character-of-a-text-of-palette).
- **A rule of `strata preflight` writes the states of an EC2 instance as a template.** Three
  rules do so. They are `conditions-not-cloud`, `force-delete-leaves-cloud`, and
  `leftovers-before-build`, which ask EC2 for the instances of a cluster that are not terminated.
  See [The checks](./preflight-rules.md#the-checks).
  - `rules[].reproduce` of `--rules --json` holds the template `{{ ec2_present_states }}` in
    place of the states. The report fills it with the same states as before.
  - `rules[].check.argv` of `leftovers-before-build` holds the same template. The check fills
    it, and runs the same command as before.
  - A script that fills a line of `--rules --json` itself must fill the new template.
- **A `when` of `strata preflight` reads an empty text as no value.** The rule is `SKIP` for it.
  An example is `cloudAccountUid: ""`, or a list of only empty texts, such as `subnetIds: [""]`.
  Before, such a rule ran. Its check gave `ERROR` and exit `2`, or `PASS` or
  `FAIL` on the empty value. See [When a rule applies](./preflight-rules.md#when-a-rule-applies).
  - `rules[].when` of `--rules --json` holds the new programs, such as
    `(.entity.spec.cloudAccountUid // "") != ""` in place of `.entity.spec.cloudAccountUid != null`.
  - The commands of `crane-empty-password` and `eks-fargate-private` skip an empty item of a
    list. `crane-empty-password` reads the first image that has a value.
- **A check of `strata preflight` reads an empty item or text as no value.** Examples are
  `tags: ["", "gpu"]`, a subnet with `id: ""`, and `region: ""`. See
  [When a rule applies](./preflight-rules.md#when-a-rule-applies).
  - A check skips an empty item of a list, and no message names it. Before, `maas-tags`,
    `maas-zones`, `global-policy-attach-silent`, `iam-role-policy-quota`, `private-egress`, and
    `static-subnets` gave `FAIL` for such an item. An example is "pool cp-pool asks for tag ,
    which no MAAS tag defines". Now each one gives `PASS` when the other items pass.
  - `eks-public-cidrs` and `pack-cloud-support` name no empty item in a message.
    `eks-public-cidrs` gives `PASS` for a list of only empty CIDRs, and `palette-validate` gives
    the refusal of Palette.
  - `ssh-key-format` and `eks-irsa-roles` still give `FAIL` for an empty item. Palette refuses an
    empty SSH key, and IAM refuses an empty policy ARN. The message says that the item is empty,
    such as "sshKeys entry 1 is empty".
  - `subnet-ips` and `lb-subnet-tags` put no empty id in the filter of their command, and
    `eks-public-subnet-mapping` puts none in its body. Before, the filter held `Values=,subnet-1`.
  - A rule is `SKIP` when a template of its check reads an empty text. Before, it gave `ERROR`
    and exit `2`. The texts are the region, the location, the project, the subscription, the
    resource group, the role ARN of the account, and the cluster name. They are also the uid of a
    profile, the datacenter, the version of the Kubernetes pack, and the name of an addon.
  - `eks-addon-version` is `SKIP` for a first addon with no name, on an account that is not Pod
    Identity. Before, it asked EKS for the addon `?`.
  - `gke-version-not-offered` and `gke-pool-roll` read the region in place of an empty
    location. A check of each edge host skips a host with an empty `hostUid`, and `edgeHosts` of
    `--world` does not hold it.
  - `rules[].when`, `rules[].check`, and `rules[].what` of `--rules --json` hold the new
    programs and texts.
- **`ssh-key-format` of `strata preflight` skips the marker `autogenerate` on vSphere alone.**
  Palette skips the marker, in lower case, on vSphere alone. Edge and MAAS refuse an SSH key that
  holds it with `SshKeyValidationFailure`. See
  [A marker that Palette skips](./preflight-rules.md#a-marker-that-palette-skips).
  - Before, the rule skipped a key that held `AutoGenerate` on each engine. It failed a key that
    held `autogenerate` and was no authorized key.
  - Now such a key with `autogenerate` gives `PASS` on vSphere and `FAIL` on Edge and MAAS. Such a
    key with `AutoGenerate` gives `FAIL` on each engine. The message names the marker.
  - `rules[].check` and `rules[].what` of `--rules --json` hold the new program and text. The
    `what` of `maas-tags` no longer says how MAAS reads an empty tag.
- **`maas-os-image` of `strata preflight` reads the pack name `generic-byoi` in any case.** See
  [A marker that Palette skips](./preflight-rules.md#a-marker-that-palette-skips).
  - It gives `FAIL` for a pack such as `Generic-BYOI` with a missing value. Before, it read
    `generic-byoi` in lower case alone, and skipped such a pack.
  - It reads a value of only spaces as missing. Before, such a value gave `PASS`.
  - `rules[].check` and `rules[].what` of `--rules --json` hold the new program and text.
- **Ten rules of `strata preflight` read a value in the place and the form that Palette reads.**
  See [A value that Palette reads](./preflight-rules.md#a-value-that-palette-reads).
  - `skip-k8s-upgrade` has the title "No worker pool skips the Kubernetes upgrade". It applies to
    AWS, GCP, Azure, MAAS, vSphere, and Edge, and not to EKS, AKS, and GKE. It notes a worker pool
    with the value `enabled` alone. Before, it also noted a control plane pool and the value
    `true`.
  - `aws-quotas` does not count an AWS pool with a `hostResourceGroupArn`. So such a pool gives
    `PASS` where the on-demand quota is short of its vCPUs. Before, it gave `FAIL`.
  - `edge-two-node` finds the k3s engine by the annotation of a pack, so this part needs the
    key. A pack with `k3s` in its name and no such annotation gives `FAIL` now. With the two-node
    mode off, a priority on a worker host gives `FAIL` too.
  - `maas-os-image` reads the image annotations of the OS and Kubernetes packs. So an OS pack
    that is not `generic-byoi` needs the key, and the rule is `SKIP` with no pack document. The
    name and the version of the pack play no part. The message for `generic-byoi` names each
    missing value alone.
  - `gke-csi-builtin` is a rule of strata: its status is `proposed`, and the owner of its fix is
    `operator`. It warns for a CSI pack that the catalog takes for GKE alone, so it needs the key.
    With no pack document, it is `SKIP`. A pack that the catalog does not take for GKE gives
    `FAIL` in `pack-cloud-support`.
  - `edge-vip-multi-node` gives `PASS` for an IPv6 VIP. It gives `FAIL` for a host that Palette
    refuses with `InvalidAddress`, such as `999.10.100.20` or a name with a capital letter. With
    an endpoint object, it gives `FAIL` for an empty host on one host too.
  - `edge-overlay-cidr` reads an IPv6 CIDR as a CIDR, and names the refusal of an IPv6 VIP,
    `EdgeNativeConfigNotSupported`.
  - `ntp-servers` takes a DNS name of one label, a name with `_` or with a `.` at its end, and an
    IPv4 address in an IPv6 address.
  - `vsphere-controlplane-endpoint` checks `ddnsSearchDomain` for each type of endpoint, and takes
    a DNS name of one label. With `staticIp` and an endpoint of no type, it checks nothing.
  - `vsphere-compute-resources`, `vsphere-datacenter`, and `vsphere-placement-fields` read an
    empty field of the placement of a pool as the field of the placement of the cluster. Before,
    `vsphere-placement-fields` gave `FAIL` for such a field.
  - `rules[].title`, `rules[].check`, and `rules[].what` of `--rules --json` hold the new texts
    and programs.
- **`api-endpoint-reach` of `strata preflight` does not read `controlPlaneLoadBalancer` on EKS.**
  See
  [The API server behind an internal load balancer](../internals/palette/clusters.md#the-api-server-behind-an-internal-load-balancer).
  - A live run shows that an EKS cluster with an internal load balancer and a public endpoint
    gets to `Running`. So such a cluster gives `PASS`. Before, it gave `FAIL`. An EKS endpoint
    that is private alone still gives `FAIL`.
  - The message for an internal load balancer on AWS says that the cluster stays
    `Provisioning`.
  - `rules[].check`, `rules[].what`, and `rules[].evidence` of `--rules --json` hold the new
    program, text, and live run.
- **After a restart, the pill of the content check gives the time of the row.** It does so
  on a `lost` or a `stale` page. The time is that of the last good check of a cluster of a set,
  as the splash and the bar give it. A `lost` page says "Palette lost · content checked" with the
  age, and a `stale` page says "Content" with the age. Before, the pill of a `lost` page gave no
  time, and the pill of a `stale` page said "Content not checked yet". See [The state of the
  page](../development/observer-api.md#the-state-of-the-page).
- **After a restart, the menu of the content pill gives the time of the row.** It does so on a
  `lost` or a `stale` page. The menu gives that time as "Last good end", with no "Next". While a
  cycle runs on a `stale` page, the pill also gives that age after "last". Before, the menu said
  "Last good end" with "none yet", and the pill of a cycle that runs gave no age. See [The state
  of the page](../development/observer-api.md#the-state-of-the-page).

### For a user of the CI drop-ins

- **An empty `strata-version` stops each reusable workflow before its first checkout.** Its first
  step stops the job with exit `2`. Ten workflows take the input. A value of only spaces and new
  lines is empty too. The message names the input and gives the tag of the release as its
  example. See [The reusable workflows](../install.md#the-reusable-workflows).
  - Before, the job checked out the default branch of this repository.
  - Then a workflow that installs strata stopped in its install step with exit `2`. The
    message named `STRATA_TOKEN`, and not the input.
  - `observer-propose.yml`, `observer-publish.yml`, and `preflight-comment.yml` ran the script of
    that branch, and not the script of a release.
- **`install-strata.sh` stops on an empty version before any request.** It exits `2`, and the
  message says that the version is empty. A version of only spaces is empty too. Before, it asked
  GitHub for the release with an empty tag, and the message named `STRATA_TOKEN`. See
  [One command](../install.md#one-command).
  - An option with no value after it, such as `--dir` at the end of the line, stops the installer
    with exit `2` too. The message names the option. Before, bash stopped it with exit `1` and
    `unbound variable`.
- **An empty `STRATA_VERSION`, `STRATA_REPO`, or `STRATA_KUBECTL_VERSION` stops a job of the
  GitLab drop-in before the first download.** The job exits `2`. A value of only spaces is empty
  too. The message names the variable and gives the default of the drop-in as its example. See
  [The pipeline](../automation/gitlab.md#the-pipeline).
  - Before, the job asked GitHub for the installer at an address with no tag or no repository.
    An empty `STRATA_KUBECTL_VERSION` gave an address of kubectl with no version. No message
    named the variable.
  - The template `.strata` now runs the check of the variables, and then the lines of the new
    template `.strata-install`. A job of your own that runs the lines of `.strata` gets the check.
- **An empty `--label` stops `pr-comment.sh`, `verify-report.sh`, and `upstream-report.sh`
  before any call.** The script exits `2`, and the message names `--label`. A label of only
  spaces is empty too. Before, the script went on with the empty label. `pr-comment.sh` posted the
  comment and set no label. See [Pull request comments](../automation/pr-comments.md#options).
  - An option with no value after it, such as `--label` at the end of the line, stops the three
    scripts with exit `2` too. The message names the option. Before, bash stopped the script with
    exit `1` and `unbound variable`. Exit `1` of a report script means a drift, or a pin behind.
- **A source of only spaces stops `preflight.sh` with exit `2`.** The message names the variable
  of the source, as for an empty value. Before, strata got a source of only spaces. See
  [On another host](../automation/preflight.md#on-another-host).
- **An empty label, path, or name stops a job of a drop-in before the install.** The job exits
  `2`. The message names the input or the variable. A value of only spaces is empty too. Before,
  the job installed strata and gave the empty value to a script. An empty rollback label allowed
  no rollback, and an empty `out` gave the artifact the path `/`.
  - On GitHub: the inputs `label`, `threshold`, `rollback-label`, `out`, `dir`, `namespace`, and
    the `records` of `observer-publish.yml`. See
    [The reusable workflows](../install.md#the-reusable-workflows).
  - On GitLab: each variable of a label, `STRATA_THRESHOLD`, the directory of the preflight
    report, and three variables of the observer. The table of
    [The pipeline](../automation/gitlab.md#the-pipeline) names each one.
  - The merge gate and the two reports of the GitLab drop-in now have lines of their own before
    the script. The template `.strata-records` still checks `STRATA_RECORDS` alone, for a job of
    your own.
- **`STRATA_VERSION: latest` installs the latest release in the GitLab drop-in.** The job
  downloads the installer from `releases/latest/download/`. Before, the job asked for a release
  with the tag `latest`, and the download failed. See
  [The pipeline](../automation/gitlab.md#the-pipeline).
- **`latest` stops a job where the version takes no `latest`.** A reusable workflow stops on
  `strata-version: latest` with exit `2`. It stops before its first checkout. Before, the checkout
  found no tag `latest`. `STRATA_KUBECTL_VERSION: latest` stops a job of the observer with exit
  `2` before the install. Before, the download of kubectl failed after the install of strata.

### For a user of the library of strata

- **`diff::ValuesDiff::unified` and `diff::ManifestChange::unified` have the same header
  lines.** `render::Renderer::render` with `full` writes them, and so does `ops::verify_many`
  with `full`. No signature changes.
- **`RawCluster::save_dir` keeps each key of a map with two keys of one text.** This holds for
  the values of a cluster group with a password. Strata changes the line of each password, or
  writes the values again from the parsed YAML. Before, it wrote the values again from the
  canonical form, with one of the two keys. No signature changes.
- **`HttpApi`, `RawProfile::load_dir`, and `RawCluster::load_dir` keep the digits of a number.**
  See [Numbers](../internals/hashes.md#numbers). Their `Value` holds a number that its float does
  not hold as a string. Before, it held the float. No signature changes.
- **`PackArchive` keeps the digits of a number of `pack.json`.** `PackArchive::files` gives
  another digest for a `pack.json` with a number that its float does not hold. So
  `PackArchive::changed_files` names the file when two such numbers differ after the 17th digit.
  No signature changes.
- **Four functions mask each value of a Secret in a manifest.** They are `Snapshot::from_raw`,
  `Snapshot::from_cluster`, `RawProfile::save_dir`, and `RawCluster::save_dir`. They write
  `********` over each value of `data` and `stringData`, and over the digest of the manifest. They
  give `Error::Serialize` for content that the parser cannot read and whose text holds `Secret` or
  a backslash. No signature changes.

## Release 0.39.0: changes that need action

Release 0.39.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **`verify --who` prints each entry of the audit log once.** An entry on two pages gets one
  line. `verify.who` of `--json` has one item for its `auditUid`. Before, the output gave
  that write twice, and the count of the line `who: <n> writes` counted it twice. See
  [Who changed it](../commands/verify.md#who-changed-it).
- **`position-zero` of `strata preflight` names two effects, not three.** It gives no message
  about the repave check now. That check of Palette reads no CNI or CSI layer, so an add-on
  profile at position 0 does not change its answer. Before, the fourth message named the repave
  check of CNI and CSI. Now the rule gives four messages for a create, and five for a cluster
  that Palette holds. A script that reads a message by its position must read the new
  positions. See [The order of the profiles of a
  cluster](../internals/palette/clusters.md#the-order-of-the-profiles-of-a-cluster).
- **A number that a float does not hold exactly changes the root.** The
  canonical form now keeps its text as a string. Such a number has more than
  about 17 significant digits, in the values or in a manifest. So two such
  numbers that differ after the 17th digit give two hashes. Before, they gave one
  float, one hash, and one root. See [Numbers](../internals/hashes.md#numbers).
  - `valuesHash`, `contentHash`, `hash.authored`, `hash.node`, `contentDigest`,
    and the `root` change. The `hash` of the tier `policy` of a cluster group
    changes too.
  - `valuesCanon` holds the text of such a number as a string. Before, it held
    the float, such as `3.3333333333333332e+41`.
  - `RawCluster::save_dir` writes the values of a cluster group with a password
    again from the canonical form. So such a number is a string in quotes in
    the saved directory of the group too. Before, it was the float.
    `--raw-dir` takes no cluster group.
  - `verify` of an older record that holds such a number shows a change.
  - `compare` of an older record and a new record of one release shows
    `AUTHORED` and "the version was edited in place". It exits `1`.
  - `same-release` of the two gives `NOT THE SAME RELEASE` and exit `1`.
  - Take each such record again with 0.39.0. A record with no such number keeps
    its root.
- **A check of `strata preflight` with `SKIP` has no `reproduce` line in `report.json`.** No
  other form showed one. Before, `report.json` held the lines of a rule that does not apply. A
  script that reads the lines of a check must read its `verdict` too. See
  [The reproduce lines](./preflight-rules.md#the-reproduce-lines).
- **Each `reproduce` line of the catalog names a placeholder for a value that is not there.**
  Before, such a line became words. Examples are `{{ .clusterUid }}` on a file, the role of the
  account offline, the subnets, and fields of vSphere and Azure. Now each one names a
  placeholder, such as `<cluster uid>`, `<role arn>`, or `<subnet>`. An empty text in a list now
  writes no `null` in a line, and makes no line words. A script that runs a line must put a
  value in place of each placeholder. See
  [A value that is empty or not there](./preflight-rules.md#a-value-that-is-empty-or-not-there).
- **A check of `strata preflight` never runs with an empty value in place of a value.** Now it
  stops before its request or its command. A program of `path`, `argv`, or `also` that gives no
  value stops it. The verdict is `ERROR`, the message names the program, and the run exits `2`.
  Before, the check filled an empty text, so it sent another request or ran another command. A
  rule of a file of `--probes` with such a program needs a `when` that is false for such a
  world. See [The checks](./preflight-rules.md#the-checks).
  - An argument of a role or a policy of the CAPA stack fills the whole name in one program.
    Each `reproduce` line does so since 0.37.0. An account with no `namePrefix` gives the names
    with no prefix, as before.

### For a user of the CI drop-ins

- **An empty required input stops `comment.yml`, `preflight.yml`, `promote-gate.yml`, and
  `retire-gate.yml` before the install.** The first step of each workflow stops the job with
  exit `2`. A value of only spaces and new lines is empty too. The message names the input and the
  form of its value. The inputs are `a` and `b` of `comment.yml`, `source` of `preflight.yml`,
  `records` of `promote-gate.yml`, and `version` of `retire-gate.yml`. See
  [The reusable workflows](../install.md#the-reusable-workflows).
  - Before, `comment.yml` installed strata, and then the script gave strata an empty ref.
  - `preflight.yml` installed strata, and then the script stopped with exit `2`.
  - `promote-gate.yml` installed strata, and then `same-release` stopped with exit `2` and its
    usage line.
  - `retire-gate.yml` installed strata, and then gave `strata consumers` an empty ref.

### For a user of the library of strata-preflight

- **`jq::Jq::render` gives `Error::Jq` for a program that gives no value.** Its output is `null`
  or an empty text, or it gives no output. The message names the program. Before, `render`
  filled an empty text. A program that must fill an empty text puts it in one program with the
  text after it.

## Release 0.38.0: changes that need action

Release 0.38.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **After a restart, the observer gives each finding of a part that it could not read.**
  The state keeps these findings. A good content cycle of a new process can fail to read a
  part of a record. Now `findings` gives each finding of that part with `unread` true, and
  `counts.findings` counts it. The status of its profile is `drift`, and the
  cause `read-error` still names the profile. Before, `findings` did not give it until a
  content cycle read that part. See [A failed read](../development/observer.md#a-failed-read).
  - `once` exits 1 in place of 0 when the state holds such a finding and the two cycles
    end well.
  - The page shows the finding with the badge "Not read now".
- **The observer names the cluster after a restart in an outage.** The state keeps the
  name of the cluster in the new field `clusterName`. Before the first good content cycle
  of a process, `cluster.name` of the summary gives that name. The message "Lost contact"
  names the cluster with it too. Before, `cluster.name` was empty, and the message
  named the uid of the cluster. A check that reads the first line of a message must read
  the name. See [The state](../development/observer.md#the-state).
- **After a restart, a refused key keeps the clusters of its project.** The state of each
  cluster names its project. At the first cycle of a new process, `/v1/clusters` keeps a
  row for each such cluster, with the error of the project in `lastError`. Their state and
  their open alerts stay. Before, these clusters left the set, and the observer removed
  their state and their items of the alerts. So a restart in an outage removed each
  cluster of the set but the cluster of the observer. See [When a read
  fails](../automation/observer-clusters.md#when-a-read-fails).
  - `strata-observer once` with `--clusters` reads its `--state` in the same way. A check
    that wants no row in the project of a refused key must accept these rows.
  - Before the first search of a new process, `projects` lists the project of each
    cluster of the state. Before, it was empty.
- **A cluster of a set that no read named has the name of its search.** `cluster.name` and
  `name` of its row give it. Before, they were empty until a read of the cluster ended
  well, and the page showed the uid.
- **After a restart, a row of a set gives the time of its last check.** The state
  keeps it in the new field `checkedAt`. Before a good check of a new process,
  `checkedAt` of the row gives the time of the last good check of the run before. Before, it
  was `null`, and the page said "not yet". See [The
  state](../development/observer.md#the-state).
  - `strata-observer once` with `--clusters` reads its `--state` in the same way.
  - A check that reads `checkedAt` of a row as a check of this process must read `status`
    too. `content.checkedAt` of the summary of the cluster stays `null` until a good
    check of the new process.
  - The screen of such a cluster says "No check ended well since the restart", with the
    time of its row. Before, it said that no check ended well.

## Release 0.37.0: changes that need action

Release 0.37.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **`same-release --labels` is a new output of `same-release`.** With no ref, it finds each
  label `<name>@<version>` that two or more profile versions answer. It reads each project of
  the key.
  It prints one line for each label, with each uid, its scope or its project, and `SAME`,
  `DIFFERENT`, or `NOT CHECKED`. The last line is the verdict of the labels. See
  [Find each label with two contents](../commands/same-release.md#find-each-label-with-two-contents).
  - The exit is `0` when each label is one release, and `1` when the versions of a label are
    not. It is `2` when strata could not read a project or a version, and the output then
    names each one with its error.
  - `--json` writes `strata-chain/1` with the new fields `labels`, `projects`, and `unread`.
    `records` and `pairs` are empty, and `summary` counts the compares of the versions of each
    label. A program that reads `records` or `pairs` must read `labels` when the document has
    it. See [strata-chain/1](./documents.md#strata-chain1).
- **`same-release` refuses a second `--project-name` with the error `usage` when it has refs.**
  Before, the parse of the command line refused it. The exit stays `2`, and the message now names
  `--labels`, which takes more than one `--project-name`.
- **The usage line of `same-release --help` shows `[RECORDS]`.** The refs are optional, because
  `--labels` takes none. With no ref and no `--labels`, the parse of the command line still
  refuses the command with exit `2`.
- **A `reproduce` line of `strata preflight` never holds an empty value.** A value that is empty
  or not in the world gets a placeholder. The rules name `<vpc id>`, `<kms key arn>`,
  `<host resource group arn>`, and `<image>`. A line with no placeholder for the value becomes
  words that start with `# no value in the world:`. Before, the report filled an
  empty text, so a line such as `--filters Name=vpc-id,Values=` ran another check, or failed. A
  script that runs the lines of `reproduce` from `report.json` must skip a line that starts with
  `#`. See
  [A value that is empty or not there](./preflight-rules.md#a-value-that-is-empty-or-not-there).
  - A line of a file of `--probes` with a program that gives an empty text on purpose, such as
    an empty prefix, now becomes words. Put the text after that value into the same program.
  - A check of Palette whose path did not fill sent no request, and its error says why. The
    report now adds no line for that request. Before, the line sent the request to the address
    of Palette with no path.

### For a user of the CI drop-ins

- **A GitLab job with no `STRATA_RECORDS` stops before the install, and names the variable.**
  `strata-merge-gate`, `strata-verify`, and `strata-upstream` stop with exit `2`. A value of
  only spaces is no value. The message names `STRATA_RECORDS` and the form of its value, such as
  `releases/**/*.json`. Before, a job with the variable not set installed strata, and then
  stopped with exit `1` and `STRATA_RECORDS: unbound variable`. With an empty value, the script
  stopped with exit `2` and only its usage line. See
  [GitLab CI](../automation/gitlab.md#the-pipeline).
- **The GitLab job `strata-comment` with no `STRATA_A` or `STRATA_B` stops before the install.**
  It stops with exit `2`, also for a value of only spaces. The message names the variable and the
  form of its value, such as `releases/dev.json`. Before, a job with a variable not set installed
  strata, and then stopped with exit `1` and `STRATA_A: unbound variable`. With an empty value,
  the script gave strata an empty ref. See [GitLab CI](../automation/gitlab.md#the-pipeline).
- **An empty input `records` stops `merge-gate.yml`, `upstream.yml`, and `verify.yml` before the
  install.** Their first step stops the job with exit `2`. A value of only spaces and new lines
  is empty too. The message names the input `records` and the form of its value, such as
  `releases/**/*.json`. Before, the job installed strata, and then the script stopped with exit
  `2` and only its usage line. See
  [The reusable workflows](../install.md#the-reusable-workflows).
- **The GitLab jobs give each pattern of `STRATA_RECORDS` to the script.** Before, the shell of
  the job expanded a pattern that found a file. That shell has no `globstar`, so it read
  `releases/**/*.json` as `releases/*/*.json`. Now the script expands the pattern as strata does,
  as on GitHub. So it also finds the records directly under `releases/`. A record that a job did
  not check before can now make it fail.
- **`merge-gate.sh` finds the records that strata finds for a pattern, on GitHub and on GitLab.**
  Git now reads each pattern with its magic `glob`. So `releases/**/*.json` also finds
  `releases/dev.json`, and `releases/*.json` does not find `releases/prod/eu.json`. Before, a `*`
  also matched a `/`. With records only directly in `releases/`, `releases/**/*.json` stopped the
  gate with exit `2` and `no record in the merge result matches`. A path or a folder finds the
  same records as before. A record that the gate did not check before can now make it fail.

### For a user of the library of strata

- `ops::Chain` has the new fields `labels`, `projects`, and `unread`. Code that builds a `Chain`
  must give them. `Chain::exit_code` gives `2` when `Chain::unread_any` is true.
- `ops::UnreadProject` moved to a module of its own. Its public path `strata::ops::UnreadProject`
  stays.
- The new `ops::same_release_labels` with `ops::LabelOptions` gives the document of
  `same-release --labels`. The new `ops::one_project_name` refuses a second project name for
  refs.

## Release 0.36.0: changes that need action

Release 0.36.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **A link to an issue in a text gets a zero width space.** It goes after the `#` of `#12`, and
  after the `-` of `GH-12`. So `owner/repo#12` reads `owner/repo#&#8203;12`. GitHub shows the
  same text, and the text links to no issue. Before, a `#12` in a message of Palette linked to an
  issue. A link to an issue of another repository also added an event to that issue. See
  [The markdown comment](./formats.md#the-markdown-comment).
  - A script that reads the markdown as text reads `#&#8203;12` in place of `#12`. A `GH-`
    after a letter or a digit of ASCII does not change, as in `high-12`.
  - `strata-preflight` writes its markdown in the same way.
- **The fold of a pack writes a zero width space in each mention and each link to an issue.**
  Its `<summary>` reads `@&#8203;name` and `#&#8203;12`. Before, a `@name` in a tag of a pack
  notified the person. The words get no `\` before a mark, as before, because GitHub reads no
  markdown in the `<summary>`.
- **A line of the markdown form keeps each `|` as it is.** Before, the line wrote `\|`. Such a
  line is a heading, a `Consumers:`, `Note:`, `Palette:`, or `Cluster tiers:` line, a verdict, or
  an item of the list `who`. GitHub shows the same text, and the link of a bare address with a
  `|` now keeps its target. A cell of a table still writes `\|`.
  - A script that reads such a line as text reads `|` in place of `\|`.
  - `strata-preflight` writes its heading, the line of the checks that did not run, and the line
    of each failed request in the same way.
- **The markdown escapes each control character.** An ESC is `\u{1b}`, a line break is `\n`, and
  a carriage return is `\r`, as on the terminal. A line and a cell write a `\` before the `\` of
  the escape, so GitHub shows the escape. Before, a line break was a space, and each other control
  character stayed as it was. So `--format markdown` on a terminal wrote the ESC itself, and a
  lone carriage return ended the row of a table. A code span, a fenced block, and the `<summary>`
  of a fold write the escape too. See
  [A control character of a text of Palette](./formats.md#a-control-character-of-a-text-of-palette).
  - A script that reads the markdown as text must read the escape in place of a space or of a
    control character.
  - `strata-preflight` writes its markdown in the same way.
- **Strata escapes each mark of the direction of a text.** It writes a mark such as U+202E as
  `\u{202e}`. The terminal report, the notes, the warnings, the line `strata: error:`, and the
  markdown do it. Before, strata wrote the mark as it was, and a terminal could show the text in
  another order. `--json` and the records keep each mark. A script that reads the text must read
  the escape.
- **`strata-preflight` escapes each control character of a text of Palette on the terminal.** Its
  report and its lines of `--verbose` do it. A name, a state, a condition, an event, and the
  message of a check are such texts. Before, these lines wrote each text as it was. A line break
  of an event was a space, and now it is `\n`. The JSON form keeps each text as Palette gave it.
- **A bare address in the markdown ends its link before an escape.** The markdown writes the tag
  `<wbr>` between the two, as in `https://example.com/a<wbr>\\nnext`. GitHub shows no character
  for the tag. Before, the link held the escape and the text after it. An address right after an
  escape such as `\u{1b}` now keeps its form. See
  [The markdown comment](./formats.md#the-markdown-comment).
  - A script that reads the markdown as text must read the tag.
  - `strata-preflight` writes its markdown in the same way.
- **`--full` shows each line of the diff on its own line.** A lone carriage return now ends a line
  of the diff with `\r`. The next line of the diff starts a new line. Before, the next line came
  right after the `\r`. The field `unified` of the JSON does not change.
- **The HTML report of `strata-preflight` escapes each mark of direction.** It writes U+202E as
  `\u{202e}`, as the terminal report and the markdown do. Before, the page wrote the mark as it
  was, and a browser could show a name in another order.
- **A ref that starts with `project:` and holds a `/` names its project.**
  `project:<project>/<ref>` reads the ref in that project. Before, strata read
  such a text as the path of a record file, and gave the error `io` when no file
  was there. A file at that path stays a file. A refusal of the key in that
  project is the new kind `project-denied`, which names the project. See
  [Refs](./refs.md) and [Errors](./errors.md).
  - When no project of the key has the text of the project, the error is
    `project-not-found`. For a text with the form of a uid, its message reads
    `no project with the uid '<text>'`. For each other text, it reads
    `no project named '<text>'`.
  - A ref in a project with no version, such as `project:dev/aws-stack`, is
    `usage`. Its message lists each version as a ref in that project, such as
    `project:dev/aws-stack@1.1.0`.
- **The filter "Not checked" of the observer shows more profiles.** It shows each profile that a
  cause of "Not checked" names. Before, it showed a profile only when the profile was
  `not-checked` or `no-record`, or when a pack of it was `not-checked`. It did not show a record
  that the cluster does not run, or a profile `newer` with a cause `pin-error`. The tile and the
  screen "Not checked" counted these causes. A check that reads the count of the filter must
  read the new count. See [Not checked](../development/observer.md#not-checked).
- **The card "Published version" of the observer has new words for `unverified`.** They say
  that strata read the version. Before, the card gave the words of `error`, which say that strata
  could not read it. A check that reads the words of the card must read the new words. See [The
  card "Published version"](../automation/observer.md#the-card-published-version).
- **The observer shows its findings after a restart in an outage.** The state
  keeps the kind, the profile, and the packs of each finding. Before the first good content
  cycle of the process, `findings` gives the findings of the state with `unread` true, and
  `counts.findings` counts them. Before, the list was empty until a good content cycle. See [The
  findings](../development/observer.md#the-findings).
  - `once` exits 1 in place of 2 when the state holds a finding and no content cycle ends well.
  - The page shows these findings under the bar of `lost` or `stale`, with the badge "Not read
    now".
- **A query of `list` with `--project` searches that project.** Before, it searched each
  project, and `projectUid` was empty. A script that gives
  `--project` with a query and wants each project must drop `--project`. The line of the query
  says `in this project`. See [The search of one project](./cases/list.md#the-search-of-one-project).
- **The observer gives a profile of the tenant the scope `tenant`.** A record of 0.36.0
  names its scope, and the observer reads it. Before, the observer gave `project` to each
  record with a `projectUid`, also to a profile of the tenant that a project recorded. A check that
  reads `scope` of `/v1/profiles` reads `tenant` for such a profile.
- **With no `--clusters`, a cluster rule with a `match` stops the observer.** It says
  `a cluster rule names a cluster in match only with --clusters`. Before,
  the parse of the file refused it with `a cluster rule has no match`. The exit stays `2`.

### For a user of the CI drop-ins

- **`verify-report.sh` and `upstream-report.sh` write a zero width space in each link to an
  issue.** They do it as the markdown form does. So a `#12` in a message of Palette links to no
  issue, and the issue adds no event to another issue.
- **`verify-report.sh` and `upstream-report.sh` keep each `|` of a line, and escape each control
  character.** They do it as the markdown form does. A line break is `\n`, and a carriage return
  is `\r`. The line of a closed issue, the line of an error, and the line that names a registry
  are lines. A cell of a table still writes `\|`. `observer-propose.sh` writes its markdown in the
  same way.
- **`verify-report.sh` and `upstream-report.sh` end the link of a bare address before an
  escape.** They write the tag `<wbr>` there, as the markdown form does. `observer-propose.sh`
  writes its markdown in the same way.

### For a user of the library of strata

- The new `text::markdown_line` writes a text as one line of markdown. `text::markdown_cell` is
  `markdown_line` with each `|` escaped. A program that writes a line of markdown, and not a cell
  of a table, must call `markdown_line`. Then the link of a bare address with a `|` keeps its
  target. The new `text::LINE_ENDS` holds the two characters that end a line.
- `text::markdown_cell` and `text::markdown_line` write the entity `&#8203;` after the `#` of
  `#12` and after the `-` of `GH-12`. A caller that compares the text with a quoted text must
  read `#&#8203;12` in place of `#12`.
- `text::markdown_line`, `text::markdown_cell`, `text::code_span`, `text::code_cell`, and
  `text::code_block` write each control character and each mark of direction as
  `text::terminal_text` does. A block keeps its line breaks. Before, a line and a cell wrote a
  line break as a space, and each other control character stayed as it was. A caller that
  compares the text with a quoted text must read the escapes, such as `\n` and `\r`.
- `text::terminal_text` writes each mark of the direction of a text as a visible escape. The new
  `text::DIRECTION_MARKS` holds the marks. A caller that compares the text must compare the
  escapes.
- `text::markdown_line` and `text::markdown_cell` write the tag of the new `text::ADDRESS_END`
  between a bare address and the escape of a character after it. A caller that compares the text
  with a quoted text must read the tag. The new `text::direction_text` writes only each mark of
  direction as its escape.
- `reference::Ref` has the new variant `InProject`, for
  `project:<project>/<ref>`. `Ref` has no `#[non_exhaustive]`, so a `match` on
  `Ref` with no wildcard arm must name it. `Ref::project` gives the project, and
  `Ref::without_project` gives the ref to read. For such a ref, the `connect` of
  `ops::snapshot_for`, `ops::snapshot_pair`, and `ops::consumers_with` gives a
  client of that project. `api::project_uid_of` finds the uid of the project.
- `error::Error` has the new variant `ProjectDenied`. A `match` on `Error` with
  no wildcard arm must name it.
- `error::Error::ProjectNotFound` has the new field `by`, an `error::Identifier`.
  `Identifier::Name` gives the message `no project named`, and `Identifier::Uid`
  gives `no project with the uid`. Code that builds the variant must give the
  field. A pattern of the variant with no `..` must name it. The JSON of the
  error does not change.
- `snapshot::Source` has the new field `scope`. A struct literal of `Source` must name it.
- With a query, `ops::ListOptions::project` keeps the search in that project. Before, a query
  searched each project of the tenant, whatever `project` named.

## Release 0.35.0: changes that need action

Release 0.35.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **`strata list` refuses the old names `--packs` and `--applied`.** Each one is an unexpected
  argument now, with the exit code `2` and no request. With `--json` too, the refusal is text
  and not an error document. Use `--detail` in place of each one. Name a kind to read that kind
  alone, such as `strata list clusters --detail`. The tip of the refusal of `--packs` names
  `--pack`, which keeps the versions with a pack whose name holds its text. See
  [Read each row deeper](../commands/list.md#read-each-row-deeper).
- **`strata snapshot` of one object takes `--json`.** Before, the command line refused `--json`
  without `--dir`, as a usage error in text. Now `--json` writes an error as one JSON line on
  standard error, also with `-o`, and the record does not change. A script can read
  `error.kind` of a snapshot of one ref, in place of a call of `compare --json`. With `--json`
  and `--validate`, strata prints no `palette    refuses:` line: the error holds each one in
  `errors`. See [Errors](./errors.md).
- **`compare` of two versions of one profile names the checks of the move.** The report gives a
  `note` line for each check. One names the required variables with no default value that side B
  adds. Another names a move of Kubernetes that skips a minor version. Before, only
  `compare --validate` gave them, in the report and in `updateChecks` of the JSON. A script
  that reads the `note` lines must read the new lines. See
  [The checks of a move](../commands/compare/versions.md#the-checks-of-a-move).
- **The card "Move to" of a profile shows the checks of the move.**
  `newerVersion.move` of `/v1/profiles` can hold the new field `updateChecks`. The card names each
  check in an amber note. A check that reads the words of the page must read the new lines. See
  [The move to a newer profile version](../automation/observer.md#the-move-to-a-newer-profile-version).
- **A text of Palette on the terminal escapes each control character.** Such a text is a name
  or the message of an error, for example. The report, the notes, the warnings, and the line
  `strata: error:` show an ESC as `\u{1b}`, and a line break as `\n`. Before, strata wrote each
  control character as it was, so a text could change the color of the terminal. `--json` and
  the records keep each text as Palette gave it. A script that reads the text of the terminal
  must read the escapes. See
  [A control character of a text of Palette](./formats.md#a-control-character-of-a-text-of-palette).
- **Some descriptions of the schemas have shorter sentences.** `strata schema behind`, `diff`,
  and `verify-summary` give new words for `none` of `ImpactLevel` and for
  `UpdateChecks`. `behind` also gives new words for `owner` in `PinnedBy`, and `diff` and
  `verify-summary` for `mintedUidOnly`. `strata schema consumers` gives new words for `unread` in
  `ProjectsRead`. The fields and their meaning stay the same. A script that matches the whole
  text of a description must match the new text.

### For a user of the library of strata

- `ops::compare` of two versions of one profile gives the checks of the move in
  `diff::Diff::update_checks`. Before, the field stayed empty, and only `ops::update_checks` gave
  the checks. Two versions of one profile have one name and two versions, and each side names its
  uid. A program that compares a `Diff` must read the field. `ops::Bump::of_profile` copies the
  checks of its `Diff`, so the bump of a profile version of `behind` keeps the same checks.
- The new `text::terminal_text` gives a text with each control character as a visible escape.
  `term::progress::error_line`, `Progress::note`, `Progress::warn`, `render::palette_line`, and
  the terminal renderer send each text of Palette to it. A program that compares their
  text must compare the escapes. The new `Progress::painted_note` writes a note that has colors
  of its own, and it keeps each control character of the note.

## Release 0.34.0: changes that need action

Release 0.34.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### First: a record can hold the console address of a pack of virtual machines in clear

- **Record each such profile, draft, cluster, and candidate again.** The packs
  `virtual-machine-orchestrator`, `spectro-vm-dashboard`, and
  `vm-migration-assistant` hold the address of their console in
  `charts.<pack>.appConfig.clusterInfo.consoleBaseAddress`. Palette serves it in
  clear. Strata writes `********` over it now. See
  [The console address of a pack of virtual machines](../internals/palette/profiles.md#the-console-address-of-a-pack-of-virtual-machines).
  - The root of a record moves when the record has such a pack, and the console
    address of the pack holds a value. This is so for a record of a profile, of
    a draft, of a cluster, and of a candidate. An empty value and a value that holds a variable get no mask,
    so their roots stay.
  - `verify` of an older such record reports `DRIFT` on the values of the pack.
    Record it again. The observer reports the same drift until its records are
    new.
  - A directory that `--raw-dir` saves holds the mask too. An older directory
    holds the address in clear.
- **Search each repository for an older record.** This command finds the
  files:
  `git grep -l consoleBaseAddress $(git rev-list --all) -- '*.json'`. Read the
  value in each file. A record in Git keeps the address in its history.

### For a user of the command line or of a document

- **An error starts with `strata: error:`.** The line of an error on standard error reads
  `strata: error: <message>`. Before, it read `strata: <message>`. A script that matches the
  line, or cuts `strata: ` from it, must match the new prefix. `strata-preflight` writes
  `strata-preflight: error: <message>`. With `--json`, the error is the same JSON object. See
  [The look of each line](./formats.md#the-look-of-each-line).
- **The answer of a check is the last line.** See
  [The look of each line](./formats.md#the-look-of-each-line).
  - `verify` prints the lines `who:` and `INVALID:` before the verdict. Before, they came
    after it. A script that reads the verdict as the first line after the report must read
    the last line.
  - `compare --repave` and `compare --validate` print the `palette` lines at the end of the
    report, after an empty line and after the diffs of `--full`. Before, they came after the
    line `root`.
  - `behind` prints the `palette` lines of a pin after its lines `pinned by`. Before, they came
    after the line `bump to`. The line of an update check, such as a move that skips a minor
    version, stays after the line `bump to`.
  - `snapshot --validate` ends with the line `palette    accepts ...`, in the form of the line
    `palette    refuses:`. Before, it ended with the note `strata: Palette accepts ...`.
- **Each row names its thing by its ref.** A ref goes in single quotes when a shell reads a
  character of it. So a copy pastes back into a shell. A script that reads the columns of a
  row must read the new form, or read `--json`. See
  [The kind of each thing](./formats.md#the-kind-of-each-thing).
  - `packs` heads each registry with `registry <registry>, pack <name>: <count>`. Before, the
    heading was `<name> in <registry> (<count>)`. A cut list and the notes of the registry
    follow the count, such as `1 of 36 versions, deprecated`. The markdown heading changes in
    the same way. The line of no version reads `no version of pack <name> supports <cloud>`,
    or `Palette serves no version of pack <name>`.
  - `behind` gives each pin as `[<layer>] <pack ref>  <status>`, and each profile version as
    `[profile] <name>@<version>  <scope>  <status>`. Before, the name, the version, and the
    registry or the scope were columns of their own. A carrier line reads
    `<profile>@<version> carries pack:<name>@<version>`, with no registry. The line with no
    carrier ends with `carries a newer version of the pack <name>`. The markdown cell of the
    carriers changes in the same way.
  - `consumers` starts each row with the ref of the consumer, `cluster:<uid>` or
    `edgehost:<uid>`, and then its name. A cluster template and an app deployment have no
    ref, so their row starts with the uid. Before, a row started with the name and then the
    uid, and the row of an edge host ended with `edge host`.
  - `compare` and `verify` give the line `<n> packs: <counts>` above the rows of the packs. A
    pack side of the heading is its ref. Before, it read `pack <name>@<version>`. The line
    `consumers` names a cluster as `cluster <name>`, also in the markdown.
  - `snapshot` of a set prints `wrote <file>  cluster:<uid>  <name>  root <root>`, and
    `could not record cluster:<uid> (<name>): <message>`. Before, it named
    `cluster <name> (uid <uid>)`.
  - A refusal of Palette reads `<code> on cluster <cluster>`, or
    `<code> on clusters <a> and <b>`. A refusal of one pack reads
    `<code> for pack <pack>: <message>`. Before, the clusters and the pack had no word of
    their kind. This is so in `behind`, `compare --validate`, `snapshot --validate`, and the
    markdown.
- **Each class of line has a color on a terminal.** A note is dim, a warning is yellow, and
  an error is red. The answer of a check is bold. A pack ref is cyan, the ref of a cluster or
  an edge host is blue, and the name of a registry is magenta. A pipe, `NO_COLOR`,
  and `--no-color` remove the color, and the text does not change. `CLICOLOR_FORCE` now colors
  standard error too.
- **The line `masked:` of `compare` and `verify` changes.**
  It reads `masked: <path>: the record holds ******** in place of the secret`. Before, it
  said `Palette serves ********`. Strata writes the mask over the console address of a pack
  of virtual machines, and Palette does not. A script that matches the line must match the
  new text.
- **An exec check masks a failed read before the cut.** Each value of a variable gets its
  mark, as in a check of Palette. Before, the cut came first, and a part of a value could stay in the message.
  See [The values in a message](../commands/preflight/report.md#the-values-in-a-message).

- **A pack row of `list --detail` and `list --pack` gives the ref of the pack.** It follows
  the layer. A tag that the profile pins follows the ref as `(tag <tag>)`. Before,
  the row gave the name and the version in columns, and no registry. A script that reads the
  text of a row must read the new form, or read `--json`. See
  [The registry of each pack](./cases/list.md#the-registry-of-each-pack).
  - When the key cannot see the registry, or when its name holds a `/`, the ref gives its uid.
    A pack with no registry reads `pack <name> <version> (no registry)`.
  - With `--format markdown`, the pack ends with `in` and the registry.
- **A record, `compare`, `same-release`, and `list --detail` read the registry listing.** This
  is one more request, `GET /v1/registries/metadata`, when a pack names a registry. `compare`
  and `same-release` send it for each side that Palette answers, and `snapshot` of a set for
  each project of the set. A key needs the permission
  `packRegistry.list` for it, which each built-in role with `clusterProfile.get` holds. A key
  without it gets HTTP 403, and the command exits `2` with the error `api`. Before, these
  commands did not read the listing. See
  [The role that a key needs](../internals/palette/clusters.md#the-role-that-a-key-needs).
- **The message of `pack-in-several-registries` names `strata list --pack <name>`.** It ends
  with one more sentence. The kind and the fields stay. A script that matches the whole message
  must match the new text.
- **`pack-in-several-registries` names a registry with a `/` by its uid.** Before, it gave
  the name, and a ref with that name named another registry. A script that looks for such a
  name in `registries` must look for the uid. See [Refs](refs.md#rules).
- **A record of a version that the cluster does not run is `not-on-this-cluster`.** Before,
  it had a status such as `ok` or `newer`. A finding still wins, and the record then stays a
  `drift`. In each case, the record and its packs have no newer version. No row of `/v1/newer`,
  and no event or alert of a newer version, names the record. `counts.profiles` of `/v1/cluster`
  does not count a record with the new status. See
  [A version that the cluster no longer runs](../development/observer.md#a-version-that-the-cluster-no-longer-runs).
  - A program that reads `status` of `/v1/profiles` must know the new value.
  - A program that counts the profiles of `/v1/profiles` must skip the new value, or read
    `counts.profiles`.
- **The click "Ask Palette" of the observer shows the checks of strata.** An answer can hold
  the new field `updateChecks`, the `bump.updateChecks` of `behind`. The reply of the click and
  `/v1/asks` give it. The column "Palette" and the card "Move to" show each check beside the
  answer of Palette. Before, the card said only that Palette gave no error, also for a move of
  Kubernetes that skips a minor version. A check that reads the words of the page must read the
  new lines. See
  [Ask Palette about a move](../automation/observer.md#ask-palette-about-a-move).
- **The rows of the observer name the registry of the record.** Before, `registry` held the
  name in a pin of `behind`, or the uid. This holds for a pack of `/v1/profiles` and a row of
  `/v1/newer`. A record of strata 0.33.0 and before names no registry, so its rows keep the
  earlier value. A program that reads the uid there must read `registryUid` of the row of
  `/v1/newer`, or `packs[].registryUid` of the record. See
  [The summary](../development/observer.md#the-summary).
- **The markdown form writes each `&`, `<`, and `>` of a text as an entity.** It writes
  `&amp;`, `&lt;`, and `&gt;`, and GitHub shows the same characters. So a job summary or a pull
  request comment shows a tag in a message of Palette as text. The reason of
  `archivesNotReadable` also shows the answer of the host of a chart as text. Before, GitHub read
  such a tag as HTML, and kept a link in it.
  - A script that reads the markdown as text reads `-&gt;` in place of `->`.
  - A value in a code span, such as a pack name or a uid, shows as before. A backtick in such a
    value does not end the span now.
  - A fenced block, such as a diff of `--full`, has a fence longer than each run of three
    or more backticks in its text. So a line of three backticks in the values of a pack does not
    end the block.
  - `strata-preflight` writes its markdown in the same way. Its terminal form, its HTML form,
    and the JSON documents of both tools do not change.
- **The markdown form writes a `\` before each mark of markdown in a text.** The marks are `*`,
  `_`, `[`, `]`, `~`, a backtick, and a `\`. GitHub shows the same characters. So a link, an
  emphasis, or a code span in a message of Palette shows as text. Before, GitHub read them as
  markdown. Two backticks opened a code span, and the span showed an entity such as `&lt;`.
  See [The markdown comment](./formats.md#the-markdown-comment).
  - A script that reads the markdown as text reads `\*` in place of `*`. A run of `_` with a
    letter or a digit on each side does not change, as in `aws_stack`.
  - The verdict of a gone record writes the uid as plain text, as the terminal does. The rows
    of `searched:` of `consumers` write `--list-only` as plain text. The markdown escapes each
    of these lines as one text.
  - `strata-preflight` writes its markdown in the same way. A message of a rule shows its
    backticks as text, as the terminal form does.
- **The markdown form writes a zero width space after each `@` of a mention in a text.** It
  writes the entity `&#8203;`, so `@name` reads `@&#8203;name`. GitHub shows the same text, and
  the mention notifies nobody. Before, a `@name` in a message of Palette notified the person or
  the team in an issue or a pull request comment. See
  [The markdown comment](./formats.md#the-markdown-comment).
  - A script that reads the markdown as text reads `@&#8203;name` in place of `@name`. A `@`
    after a letter or a digit of ASCII does not change, as in `kubernetes@1.30.1` or an address
    of mail.
  - `strata-preflight` writes its markdown in the same way.
- **A bare address that GitHub surely links keeps its form.** It gets no entity, no `\`, and no
  zero width space, as in 0.33.0. So the link that GitHub makes of it goes to the target of the
  text. A `*` or a `_` that GitHub cuts from the end of the link reads `&ast;` or `&lowbar;`.
  [The markdown comment](./formats.md#the-markdown-comment) gives the forms of such an address.
  - `strata-preflight` writes its markdown in the same way.
- **A pack whose only difference is a pack uid that Palette mints has no impact.**
  `packs[].mintedUidOnly` of `strata-diff/1` is `true` for such a pack. Its
  `impact` is `none` with no text, and `compare` prints no `impact:` line under
  it. Before, it had the level of its layer, such as `in-place addon upgrade` on
  the add-on layer. So `summary.maxImpact` of two copies of one profile with a
  manifest pack is `none`. The exit code stays `1`. See
  [One manifest in two profiles](../use-cases/manifest-pack.md).
- **A report names a record of two or more profiles by their count.** The heading
  of `compare` reads `4 profiles on cluster payments`. Before, it joined the
  names and the versions, such as
  `aws-stack+observability@1.1.0+1.0.0 on cluster payments`. The markdown
  heading, the verdict of `verify`, and the progress notes use the same words.
  So does `pinnedBy[].subject` of `strata-behind/1`. The record keeps the joined
  `source.name` and `source.version`. See
  [A side with many profiles](../commands/compare/clusters.md#a-side-with-many-profiles).
- **A row of `verify --summary` names the record as the heading of `compare`
  does.** Before, it gave `name@version` alone. A record of a cluster now reads
  `aws-stack@1.1.1 on cluster payments`, and a record of an edge host names the
  host. A record of two or more profiles reads `4 profiles on cluster payments`,
  where the row joined the names and the versions. The markdown table gives the
  same words. A script that reads the text of a row must match the new words, or
  read `subject` of `--json`. See
  [Check many records](../commands/verify.md#check-many-records).
- **`compare --help` gives the exit codes, and what does not change them.** The
  codes stay the same. See [What to expect](../commands/compare.md#what-to-expect).
- **`list` keeps each kind that it read.** When strata cannot read one kind, such
  as the clusters, `list` prints the other kinds. The line
  `<kind>: not read (<error>)` follows them, and the exit is `2`. `--json` gives
  the error of the kind under `errors` of `strata-list/1`. Before, `list` printed
  nothing and gave the error alone. When strata reads no kind, the command fails
  with the error of the first kind, as before. See
  [A kind that the key cannot read](../commands/list.md#a-kind-that-the-key-cannot-read).
- **The message of `api` names what Palette denied.** A denial, such as
  `AccessDenied`, adds the permission or the project to the end of the message. A
  `403` that is a denial names the key only when no earlier answer to the same
  key proved the key. The message has no blank between the body and its end, and the
  kind and the fields stay. A script that matches the whole message must match
  the new text. See
  [Refusals that strata does not send again](./errors.md#refusals-that-strata-does-not-send-again).
- **Strata sends no 5xx with `ResourceAccessDenied` or `NoRolesAssociated`
  again.** Before, it sent the request again up to `STRATA_RETRIES` times, and
  waited between the requests. Each request got the same denial.
- **The error of an answer holds no copy of the API key.** Strata masks each
  copy of the key in the body with `********`. It also masks a copy that a
  letter or a digit touches. For a key of fewer than 16 characters, it masks each whole copy
  only. It does so before it prints or keeps the error. See
  [The role that a key needs](../internals/palette/clusters.md#the-role-that-a-key-needs).
- **A preflight run with no counted check says `NOT COUNTED`, not `OK`.** See
  [The static tier](../commands/preflight/tiers.md#the-static-tier-no-key-no-network).
  - Only a counted check can fail a run: a preflight check of severity `fail`, or a probe with
    `--strict`.
  - For such a run, the last line was `OK: each counted check passed`. It is
    `NOT COUNTED: no check counted on aws` now.
  - A run in which no check ran gave `OK: no check ran`. It gives
    `NOT COUNTED: no check ran on aws` now.
  - A watch of a deleted cluster with no counted check gave
    `OK: the cluster is gone; no counted check failed`. It gives
    `NOT COUNTED: the cluster is gone; no check counted on aws` now.
  - The exit code does not change: it is `0`. The markdown report starts with
    `**NOT COUNTED: ...**`, and the HTML page shows the verdict in the color of a warning.
  - `legend.exit` of `strata-preflight/1` has a new text for `0`. `summary.counted` gives the
    number of counted checks that ran.
  - A script that reads a line that starts with `OK:` must also read `NOT COUNTED:`, or read
    `summary.exitCode`.
- **The scorecard counts a warning and a failed probe apart.** Before, its `fail` held each
  failure but a note, and the summary did not.
  - `sections[].failed` counts the counted failures alone, as `summary.failed` does.
    `sections[].probeFailed` and `sections[].warned` are new. A script that reads the old count
    adds the three.
  - The table of the terminal has the new columns `probe fail` and `warn`. The tables of the
    markdown and the HTML have `probes failed` and `warnings`.
  - The tile `failed` of the HTML page counted the failed probes too. It counts the counted
    failures, and the tile `probes failed` is new. The summary of the markdown names the
    warnings.
- **The readiness names the tiers that ran.** The number depends on `--tier`, so each form of the
  report writes the tiers beside it.
  - The summary line was `readiness 59%: 19 of 32 checks passed`. It is
    `readiness 59% (tiers static, palette, cloud): 19 of 32 checks passed` now.
  - The markdown was `readiness **20%** (4 of 20 checks passed).` It is
    `readiness **20%** (tiers static, offline): 4 of 20 checks passed.` now.
  - The verdict under `--ready` is `NOT READY: readiness 50% (tiers static) is under 80%`. The
    tile of the HTML page is `readiness (tiers static)`.
- **A request to Palette that failed shows once, with the checks that it stopped.** See
  [The key of the live tier](../commands/preflight/tiers.md#the-key-of-the-live-tier).
  - The row of each check that a request stopped shows
    `stopped by a request that failed: <request>`. It shows no message, no `ran:` line, and no
    reproduce line.
  - The new block `Requests that failed` shows the error, `stopped <count> checks: <ids>`, and
    the reproduce lines that the checks share. The markdown has the section
    `### Requests that failed`, and the HTML page has it before the results.
  - `checks[].messages` of the JSON keep the error of each check, and `checks[].failedRequest`
    names the request.
- **A request that Palette refused with HTTP 401 or 403 goes one time.** The next check that
  sends it gets the same error. Before, each check asked again.
- **`position-zero` says when each effect applies, and what a person can do.** It gives up to six
  messages. They name the fault, each effect, and the way forward. Before, it gave one message.
  The message of the way forward also says that a new version of the infrastructure profile goes
  to the end of the stored order.
- **The first line of `behind` counts each pin one time.** The counts after the colon add up to
  the pins. They are `behind`, `current`, and `not checked`, and a count in parentheses gives the
  pins with a floating tag. An example is
  `4 pins (1 with a floating tag) from 1 record: 3 behind, 1 current`. Before, the line was
  `4 pins from 1 record: 3 behind, 1 floating`. The floating pin was one of the 3, and the line
  did not count the current pin: see
  [The pins that are behind](../commands/behind.md#the-pins-that-are-behind).
  - A pin whose comparison failed counts as `not checked` alone. Before, the line also counted it
    as behind.
  - The profile versions count `current` and `gone` too, as in
    `2 profile versions: 1 behind, 1 current`.
  - The heading of the markdown changes in the same way. A script that reads the line must read
    the new form. `summary` of the JSON does not change.
- **The line `pinned by` of a cluster with many profiles names the profile of the pack.** An
  example is `aws-stack@1.0.0 on cluster payments`. Before, the line gave the title of the record,
  with each profile. The line of a profile version names that version. The cell of the markdown
  changes in the same way. `subject` of the JSON keeps the title of the record, and `owner` is
  new. See [A cluster with many profiles](../commands/behind.md#a-cluster-with-many-profiles).
- **A pin that is behind a newer minor version can have the line `next patch`.** It names the
  newest patch of its minor version. It also gives the command `strata compare` of the two pack
  versions. The markdown adds the line to the cell of the status. A script that reads the lines
  under a pin must skip it. The JSON gives the patch in the new field `nextPatch`: see
  [The documents](#the-documents).
- **`<name>@latest` and `appprofile:<name>@latest` write the version that they take.** Five
  commands write a note on standard error, such as `strata: @latest is barney@1.0.0`. They are
  `snapshot`, `compare`, `same-release`, `candidate`, and `consumers`, also with
  `@latest@draft`. An app profile gets its ref, such as `@latest is appprofile:shop@1.0.0`. When
  `@latest` skips a pre-release above that version, the note names the highest one:
  `; it skips 1.0.1-mr2.770685, a pre-release by SemVer`. A script that reads the whole
  standard error must accept the note, or pass `-q`. See
  [A pre-release above the newest version](./cases/snapshot.md#a-pre-release-above-the-newest-version).
- **The note of `pack:<name>@latest` names the skipped pre-release.** Its note
  `recording pack` ends with `; it skips 1.22.0-rc.1, a pre-release by SemVer`. A script that
  matches the whole note must match the new text. Standard output and the exit code of both
  changes stay. See [A pre-release that Palette marks](./cases/packs.md#a-pre-release-that-palette-marks).
- **`behind` and `compare --validate` name two rules of a move that no validate route
  checks.** A line can come before the answer of Palette. A script that reads these lines must skip
  it, or read `updateChecks` of the JSON. The exit does not change. See
  [The checks of an update](../internals/palette/profiles.md#the-checks-of-an-update).
  - A pin of the `k8s` layer can have a line under its bump, such as
    `kubernetes 1.34.9 -> 1.36.2 skips a minor version`. The line names the rule of
    Kubernetes and the next step: `Kubernetes moves one minor version at each upgrade; move to
    1.35.6 first`. It names no code of Palette, because a live run shows that Palette takes
    such an update. `skippedMinor` of the JSON has no `code`.
  - A profile version can have that line under its bump. It can also have a line that
    starts with `the move adds the required variable`. That line names `InvalidVariable`.
  - `compare --validate` prints each line as a `note` line of the head. The `palette` lines
    come last. The markdown gives each one as a `**Note:**`.
  - The markdown of `behind` adds each line to the cell of the bump.
- **`snapshot --validate` gives the answer of Palette last, in a sentence.** Before, an accept
  was the line `palette    accepts`, before the record. On a terminal, the record on standard
  output hid it. Now the last line comes after the record, such as
  `palette    accepts the packs of 'aws-stack@1.1.1' as an update of itself`. The error of a
  refusal starts with `strata: error:`, as each error does. A script that reads
  `palette    accepts` alone must read the new line, or
  `source.paletteValidation.accepts` of the record. See
  [Ask Palette before you publish](../commands/candidate.md#ask-palette-before-you-publish).
- **`compare --help` says that the two sides can be of different kinds.** The help of `<B>`
  said "in the same forms as the first". The refs and the exit codes stay the same.
- **The help of two options and three descriptions of the schemas have shorter sentences.** Each
  sentence has 25 words or fewer. The options are `--repave` of `compare` and `--no-impact` of
  `behind`. `strata schema behind` gives new words for `carriers` and the definition `Bump`.
  `strata schema diff` and `strata schema verify-summary` give new words for `renumbered`. The
  options, the fields, and their meaning stay the same. A script that matches the whole text of a
  help or of a description must match the new text.
- **`palette-validate` reads each refusal of the body of the cluster validate route as
  `FAILED`.** It reads more codes, such as `ControlPlanePoolRequired`. Before, the rule was
  `ERROR` for such a refusal with HTTP 500 or 403, with exit `2`. Now it is `FAILED` with the
  message of Palette, with exit `1`. Strata does not send such a 500 again, on any route. A
  script that reads `ERROR` for these faults must read `FAILED`. See
  [Refusals that strata does not send again](./errors.md#refusals-that-strata-does-not-send-again).
- **`behind` and `compare --validate` name a required dropdown variable with no default
  option.** Before, strata named no required variable that has options. Now it names a
  required dropdown variable with no option with the mark `default`, when its default value is
  not the label of an option. It also names a required variable of another input type with a
  default option and no default value. Palette refuses each one. The line and
  `requiredVariables` keep their form. See
  [What the route does not check](../commands/compare/validate.md#what-the-route-does-not-check).
- **A record keeps the `default` mark of an option of a variable.** The default option has
  `variables[].options[].default: true`, and another option has no field. The root does not
  cover the mark, so each root and each `variablesHash` stay. A record of strata 0.33 and before
  holds no mark. With such a record on the profile side, `compare --validate` names each
  required dropdown variable with no default value. Record the version again to read its marks.
- **`snapshot --from-candidate --validate` sends the mark `default` of each option to
  Palette.** Before, it dropped the mark from the body. See [The documents](./documents.md).
- **The error of `compare --repave` and `--validate` for two records names the commands to use.**
  It says that both sides are records. It names `strata compare cluster:<name> <record> --repave`,
  or the same with `--validate`, and says that plain `compare` prints the impact. Two records of
  clusters keep the error of before. The kind stays `usage`, and a script that matches the whole
  message must match the new text. See [Two records with no cluster](./cases/compare.md#two-records-with-no-cluster).
- **The message of the error `api` gives the code and the message of Palette.** It read the
  JSON of the body. Now it reads `failed with HTTP 404: ResourceNotFound: <message>`, and a
  body with no code keeps its text. A script that matches the JSON in the message must read the
  new key `body` of the error document. It holds the body as Palette sent it. A line `not read`
  of `list` gives the same words. See [Errors](./errors.md).
- **A text of a read that failed gives the words of Palette.** It reads
  `HTTP 403: AccessDenied: <message>`, as the error `api` does. Before, it gave the JSON of the
  body. A script that reads the text must read the new words, or read `--json`. See
  [When strata cannot read the log](./cases/verify.md#when-strata-cannot-read-the-log).
  - The line `who: not read` of `verify --who`, and the note `the audit log is unavailable`.
  - The note `the sync status of registry <uid> is unavailable` of `verify` and `behind`.
  - The notes of `compare` and `verify` for a part of a cluster or the reasons of a repave that
    strata could not read.
  - The documents do not change. `verify.whoError`, `errors` of a cluster record and of its
    tiers, and `registrySyncError` keep `HTTP <status>: <body>`, with the body as Palette sent it.
- **A ref with no version that names a profile gives the error `usage`.** Before, it was `api`.
  Strata reads such a ref as a uid, Palette answers HTTP 404, and strata then reads the listing
  of the scope. The message lists each version of the name and names `<name>@latest`. A name
  that no profile has keeps the error `api`. `snapshot`, `compare`, `same-release`, `candidate`,
  and `consumers` give it. See [A name with no version](./refs.md#a-name-with-no-version).
- **A role binding of the system leaves the hash of the policy tier.** Its subjects depend on the
  user of the key. So before, the keys of two users gave two hashes of the tier for one cluster. Now `rbacs` of `fields` does not
  hold the binding, and the new field `systemRbacs` of the tier names it. `compare` and `verify`
  do not compare it. See
  [A role binding of the system](./cases/snapshot.md#a-role-binding-of-the-system).
  - For a cluster with such a binding, `verify` of a record of 0.33.0 and before reports the
    policy tier at the binding. The exit does not change. Record the cluster again.
  - A script that reads the bindings of the system from `rbacs` must read `systemRbacs`.
- **`compare` and `verify` print each note one time.** Before, two records of one cluster gave
  some notes two times, one for each side. These notes are `cluster <c> runs <pack> <version>,
  and its profile declares <version>` and `cluster <c> is behind`. A script that counts the
  `note` lines of the text reads one line for each such note now. The JSON does not change:
  `runningBehind` keeps one row for each side. See [Notes in the report](./cases/compare.md#notes-in-the-report).
- **`consumers` says what it searched, and where its answer stops.** See
  [What strata searched](./cases/consumers.md#what-strata-searched).
  - The lines `second reading: ...` and `edge hosts: ... read` are gone. The
    block `searched:` gives one row for each reading: `consumer list`,
    `cluster search` or `cluster listing`, `cluster groups`, and `edge hosts`.
    An app profile has the rows `consumer list`, `app deployments`, and
    `edge hosts`. Each row gives counts and no name of a cluster. A search that
    names other clusters says how many run this version and how many run other
    versions.
  - The row of the edge hosts reads `none found` in place of
    `edge hosts: 0 read`. It reads `1 of 3 bound to the version` in place of
    `edge hosts: 3 read`.
  - The line `scope:` follows the block, for a cluster profile whose document
    gives the scope. Then the line `NOT CHECKED:` names each project that strata
    could not search.
  - A consumer row names its project by its name alone, such as `project dev`.
    Before, it gave `project dev (uid ...)`. The row gives the uid when strata
    cannot read the project listing. The markdown cell changes in the same way.
    Strata reads the project listing of the tenant first, so a consumer in
    another project has its name too. `projectUid` of the JSON stays.
  - For a profile of the tenant or of the system, strata also searches each
    project of the tenant listing. That is one more request for the project
    listing, and two or three for each project. See
    [A profile of the tenant](../commands/consumers.md#a-profile-of-the-tenant).
  - The exit is `2` when strata finds no consumer and could not search a project
    that can use the version. Before, such a run exited `0`. A gate before a
    delete then does not run the delete. Give the gate a key that reads each
    project of the tenant.
  - The markdown has a table of the rows in place of the two sentences, a
    sentence for the scope, and `NOT CHECKED` in bold. A script that reads the
    text must read the new rows, or read `--json`.
- **`consumers` of an app profile gives its scope, and lists the app deployments of
  each project that can use the version.** See [App profiles](../commands/consumers.md#app-profiles).
  - The line `scope:` and `profile.scope` are there for an app profile too, with
    `profile.projectUid` and `profile.projectName` for an app profile of a project.
  - Strata lists the app deployments of the project of an app profile of a
    project. For an app profile of the tenant or of the system, it lists them in
    each project of the tenant listing. That is one more request for each 50 app
    deployments of a project, one for the project listing, and one for the
    cluster search.
  - An app deployment that runs the version and that the consumer list does not
    name joins the answer with `unlisted`, and the exit is `1`. The row
    `app deployments` counts them. Before, it said `not searched (an app profile:
    the app deployment listing filters no profile)`.
  - When Palette refuses a listing, the line `NOT CHECKED` names the project,
    and `projectsRead` names it. With no consumer, the exit is `2`. Before,
    such a run exited `0`.
  - For an app profile of the tenant or of the system, strata also sends one
    page of the cluster search at tenant scope. When Palette refuses it, the
    line `NOT CHECKED` gives `each project that this key cannot list`, and
    `projectsRead.tenantError` gives the refusal. When the search fails in
    another way, strata lists no project, and `clustersRead.error` gives the
    error. With no consumer, the exit is `2` in both cases. Before, such a run
    exited `0`.
- **`consumers` of a profile of a project also searches the edge hosts of its
  project.** That is one more request for each 50 edge hosts. When that search
  fails, the row `edge hosts` says `not read`, and with no consumer the exit is
  `2`. Before, such a run exited `0`.
- **`consumers` of a profile of a project stops when its project denies the
  search.** Before, it sent the search in the scope of the key. That search
  omits the project. The row `cluster search` now says `not done`, and with no
  consumer the exit is `2`. Before, such a run exited `0`.
- **A failed search at tenant scope names each project.** This is for a profile
  of the tenant, and an error that is not a denial. The line ends with
  `(the cluster search failed)`, and `projectsRead.unread` names each project.
  The line `scope:` gives `0 of 3 projects searched`, where it gave
  `0 of 0 projects searched`. The exit stays `2`.
- **The line `scope:` gives no count of the projects when strata could not read
  the project listing.** Before, it gave `0 of 0 projects searched`.
- **`same-release --allow renumber` gives a reason for a missing pack file.**
  Before, strata refused the download with the error `not-archive`, and the command exited `2`.
  Now strata reads the other packs of the download. A renumber of the pack of that file gets
  the fact `archive: not readable`, with the reason `the download does not hold <path>` in
  `archivesNotReadable`. Its pair fails, and the command exits `1`. See
  [A download that holds no archive](./cases/same-release.md#a-download-that-holds-no-archive).
- **The root of two kinds of record moves.** The variables hash reads `********` as an empty
  default value now. This is for a sensitive variable that is not a dropdown. So
  `variablesHash`, `root`, and `contentDigest` move for the records below. Each other record
  keeps its root. See [Cluster copies](../internals/palette/clusters.md#cluster-copies).
  - A record of a cluster, of a profile on a cluster, or of `@pending`, when a profile of the
    cluster has such a variable. Palette gives `********` as its default value on a cluster,
    also when the profile has none. The new root is the root of the record of the profile.
    Before, `compare` of the two showed a change of the variables, and `same-release` failed.
  - A record of a profile, an edge host, a cluster group, or a candidate, when such a variable
    has the default value `********`. Palette gives the mask for a default value that is not
    empty.
  - `verify` of an older record of each kind reports `DRIFT`: the variables changed, and no
    field of a variable changed. Take the record again with 0.34.0.
- **`list --detail` replaces `--packs` and `--applied`.** `--detail` reads each profile
  version for its packs and each cluster for the profiles that it applies. `--packs` still
  reads the versions alone, and `--applied` the clusters alone. Each one also writes a note on
  standard error that names `--detail`, and the help no longer shows them.
  [Release 0.35.0](#release-0350-changes-that-need-action) removes them. Name a kind with
  `--detail` to read that kind alone, such as `strata list profiles --detail`. See
  [Read each row deeper](../commands/list.md#read-each-row-deeper).
- **`strata list packs` gives the error `usage` with a message of its own.** Before, the
  command line refused the value with `invalid value 'packs'`. The exit code stays `2`, and
  strata still sends no request. The message names `strata list --detail` and
  `strata packs <name>`, and `--json` writes the error document. A script that matches the old
  text must match the new one. See [The packs of a registry](./cases/list.md#the-packs-of-a-registry).

### For a user of the CI drop-ins

- **A note of `--dry-run` of `verify-report.sh` and `upstream-report.sh` has new words.** It
  says what a run with no `--dry-run` does. A note said "would close the open issue", and now
  says "a run with no --dry-run closes the open issue". Its "if any" is now "if one is open".
  "would open or update" is now "a run with no --dry-run opens or updates". A script that reads
  the notes on standard error must read the new words.
- **A note of `--dry-run` of `pr-comment.sh` has new words.** It says what a run with no
  `--dry-run` does. "would add label" is now "a run with no --dry-run adds label". "would remove
  label ... if present" is now "a run with no --dry-run removes label ..., if the pull request has
  it". "would post the preflight comment, or update" is now "a run with no --dry-run posts the
  preflight comment, or updates". A script that reads the notes on standard error must read the
  new words.
- **`verify-report.sh` and `upstream-report.sh` quote the new message of the error `api`.** It
  names the code and the message of Palette. Before, it quoted the JSON of the body.
- **The line `who: not read` in an issue of `verify-report.sh --who` gives the words of
  Palette.** It names the status, the code, and the message. Before, it quoted the JSON of the
  body.
- **The issue of `upstream-report.sh` names a move of Kubernetes that skips a minor
  version.** The bump column gives this line of `behind`. A script that reads the cell must
  read the new line.
- **The issue of `upstream-report.sh` names the next patch of a pin.** The newer column ends
  with `; next patch <version>`. Only a pin that is behind a newer minor version has it. The
  version comes from `nextPatch` of `strata behind`. A script that reads the cell must read the
  new text. See [Upstream issues](../automation/upstream-issues.md).
- **`verify-report.sh` and `upstream-report.sh` write a quoted text as the markdown form does.**
  An issue shows a tag of HTML in it as text.
  - The state line of an issue of `upstream-report.sh` writes each `<`, `>`, and `&` of its
    JSON as an escape of JSON, such as `\u003c`. So a `-->` in a message cannot end the comment.
    A reader of JSON reads the same pins, and the next run reads the state line of an older
    issue too.
  - The output of strata in an issue of `verify-report.sh` has a fence that no line of the output
    ends.
  - Each code span of a name, a version, a tag, or a path has a fence longer than each run of
    backticks in it.
  - The marker on the first line of an issue writes each `&`, `<`, and `>` of the path or of the
    pack name as an entity. A marker with none of these characters does not change, so the next
    run finds an older issue.
- **`verify-report.sh` and `upstream-report.sh` write a `\` before each mark of markdown in a
  quoted text.** They do it as the markdown form does. So an issue shows a link, an emphasis, or
  a code span in a message of Palette as text.
- **`verify-report.sh` and `upstream-report.sh` write a zero width space after each `@` of a
  mention in a quoted text.** They do it as the markdown form does. So a `@name` in a message of
  Palette notifies nobody.
- **`verify-report.sh` and `upstream-report.sh` keep a bare address that GitHub surely links as it
  is.** They do it as the markdown form does. So the link of the address in an issue goes to its
  target.
- **`observer-propose.sh` counts the backticks in each code span of its body.** Each span has a
  fence longer than each run of backticks in its value. The body names the cluster and the path
  of each record in such a span. A name and a path with no backtick do not change.
- **`pr-comment.sh` adds no label of an impact for a pack uid that Palette
  mints.** The script reads `summary.maxImpact` of `compare`. Two copies of one
  profile with a manifest pack have the maximum impact `none`. So a threshold of
  `in-place` adds no label for such a pair.
- **`verify-report.sh` names a record as the heading of `compare` does.** It
  reads `subject`. The title of the issue of a drift reads
  `strata verify: 4 profiles on cluster payments drifted`. The comment of its
  close uses the same words. Before, they gave `name@version`, and joined the
  names and the versions of many profiles. The next run gives the new title to
  the open issue of a record that still drifts. See
  [Drift issues](../automation/drift-issues.md).
- **The issue of `upstream-report.sh` names the kind of each name of a refusal.** It writes the
  line as `behind` does. A refusal in the bump cell reads `on cluster <cluster>`, or
  `for pack <pack>:`. A script that reads the cell must read the new words.
- **`pr-comment.sh --repave` passes on the error of strata as strata writes it.** The line on
  standard error starts with `strata: error:`. The table still decides the label.
- **`pr-comment.sh --repave` prints the new error of strata for two records.** It records each
  ref that is not a file. So for two profile versions, the line of strata on standard error says
  that both sides are records, and names the commands to use. The table still decides the
  label. See [Ask Palette if the change repaves](../automation/pr-comments.md#ask-palette-if-the-change-repaves).

### For a user of the library of strata

- `term::color::Paint::c`, and each color method of `Paint`, keep the color of the text around
  a part that has a color of its own. Before, the color stopped after that part. A program that
  compares the codes of a colored text must compare the new codes.
- The terminal renderer gives the new text of each command: see
  [For a user of the command line or of a document](#for-a-user-of-the-command-line-or-of-a-document).
  `render::Renderer::verdict` of the terminal gives the lines `who:` and `INVALID:` first, and
  the verdict last. `model::validation::PaletteRefusal::line` names the kind of each name:
  `<code> on cluster <cluster>`, or `<code> for pack <pack>: <message>`.
- `term::progress::Progress::new` gives notes with no color, as before. Give the notes a color
  with `Progress::painted`.
- `snapshot::Pack` has the new field `registry_name`. `ops::ListedPack` has the new fields
  `registry_uid` and `registry`. A struct literal must set them, and a pattern with no `..`
  must name them.
- `ops::snapshot_for`, `ops::snapshot_from_candidate`, and each other function that reads a
  record from Palette read the registry listing, as the command line does. Their errors include
  the error of that request. `ops::list` reads it with `packs` or `pack`.
- `ops::snapshot_from_dir` reads `registries.json` when the directory has it. `--raw-dir`
  writes that file.
- `ops::Listing` has the new field `errors`. A struct literal must set it, and a
  pattern with no `..` must name it. `ops::list` gives a listing with the error
  of a kind that it could not read, in place of the error, when it read another
  kind. `ops::ListKind` is a closed set of `closed_set::ClosedSet` with serde,
  and `Listing::exit_code` is new.
- `api::codes::Denial` and `Error::denial` are new. `api::codes::is_refusal_code`
  accepts each code of a denial, so `Error::class` gives `Terminal` to a 5xx with
  one of them.
- `text::html_text` is new. It writes each `&`, `<`, and `>` of a text as an entity.
- `text::code_block` is new. It writes a fenced code block with a fence that no line of the text
  ends.
- `text::markdown_cell` also writes each `&`, `<`, and `>` as an entity. A caller that puts the
  cell in a code span calls `text::code_cell` in its place, because a code span shows an entity as
  it is.
- `text::code_cell` writes no entity. It escapes a `|` and a line break, as before.
- `text::markdown_cell` also writes a `\` before each mark of markdown, such as a backtick. A
  caller that puts a code span of its own in the text must write the span outside the cell. The
  cell shows the backticks of the span as text.
- `text::markdown_cell` also writes the entity `&#8203;` after each `@` that can start a mention
  of GitHub. A caller that compares the cell with a text must read `@&#8203;name` in place of
  `@name`.
- `text::markdown_cell` keeps a bare address that GitHub surely links as it is, with no entity,
  no `\`, and no zero width space in it.
- `ops::VerifiedRecord` has the new field `subject`. A struct literal must set it, and a
  pattern with no `..` must name it.
- `render::Renderer::render_behind` takes a second argument, `behind_only`. Give `false` to get
  the report of 0.33.0. The JSON renderer does not read it.
- `ops::PinnedBy` has the new field `owner: Option<String>`. A struct literal must set it.
- `ops::Pin` has the new field `next_patch: Option<String>`, the patch of `nextPatch`. A struct
  literal must set it, and a pattern with no `..` must name it.
- `ops::SetRecord` has the new field `secret_like_variables`. A struct literal must set it, and
  a pattern with no `..` must name it.
- `ops::Bump` and `diff::Diff` have the new field `update_checks: model::update::UpdateChecks`. A
  struct literal must set it. `ops::update_checks` is new: the checks of `compare --validate`.
  The module `model::update` is new, with `UpdateChecks`, `RequiredVariables`, and
  `MinorSkip`, which holds no code of Palette. Its public functions are
  `UpdateChecks::is_empty`, `MinorSkip::of`, and `MinorSkip::line`. `api::codes` has the new
  consts `K8S_UPGRADE_NOT_SUPPORTED_CODE` and `INVALID_VARIABLE_CODE`.
- `error::Error::Api` has the new field `key_proved: bool`. A struct literal must set it, and a
  pattern with no `..` must name it. The message reads it: a `403` that is a denial names the
  key only when it is false. Before, the message read a flag of the thread. So a client with a
  second key on the same thread got no hint about that key. `api::HttpApi` sets it for each
  key and address of Palette in the process, and `api::MemoryApi` for each client.
- `api::project_uid_named` keeps the uid that it finds with the name, the address, and the key
  of the `Config`. Before, it kept the uid with the name alone. So a program with two tenants or
  two keys, and one project name, got the uid of the first tenant.
- `snapshot::Snapshot::from_raw`, `Snapshot::from_raw_draft`, and `Snapshot::from_cluster` write
  `********` over the console address of a pack of virtual machines. They give
  `Error::Serialize` when strata cannot write the masked values. `api::RawProfile::save_dir`
  and `api::RawCluster::save_dir` write the same mask.
- `api::codes::ValidateRoute::ClusterCreate.refusal_codes()` gives 29 more codes, and
  `is_refusal_code` is true for each of them. `Error::class` gives `Terminal` to a 5xx with one of
  them, from each route. `ValidateRoute::refuses_answer` and `ValidateRoute::refuses_request` are
  true for the cluster validate route with HTTP 403 and a code of the new consts
  `api::codes::CLUSTER_CREATE_FORBIDDEN_CODES` and `api::codes::CLUSTER_CREATE_LIMIT_CODES`, or
  `PACK_FORBIDDEN_CODE`.
- `snapshot::VariableOption` has the new field `default: bool`. A struct literal must set it, and
  a pattern with no `..` must name it. `RequiredVariables` of `UpdateChecks` counts a required
  dropdown variable with no default option, when its default value is not the label of an
  option.
- The `Display` of `Error::Api` gives the code and the message of the body, and not its JSON.
  `Error::to_json` writes the body as `body`. The field `body` of the variant stays the whole
  body.
- `ops::snapshot_for`, `ops::snapshot_object`, `ops::snapshot_for_candidate`, and
  `ops::consumers_with` give `Error::Usage` for a profile name in a ref with no version. Such a
  ref is `Ref::Uid`, or `Ref::Draft` with no version. Before, they gave the `Error::Api` of the
  404.
- `snapshot::ClusterTier` has the new field `system_rbacs`, the role bindings of the system of
  the policy tier. A struct literal must set it, and a pattern with no `..` must name it.
  `snapshot::cluster_tiers` keeps these bindings out of `fields` and out of `hash`.
- `ops::ConsumedProfile` has the new fields `scope`, `project_uid`, and `project_name`.
  `ops::ConsumersReport` has the new field `projects_read`, and `ops::ClustersRead` has the new
  field `members_found`. A struct literal must set them, and a pattern with no `..` must name
  them. `ConsumersReport::incomplete` is also `true` when `projects_read` names a project that
  strata could not search, so `ConsumersReport::exit_code` gives `2` for it.
- `ops::consumers` and `ops::consumers_with` search each project of the tenant listing for a
  profile of the tenant or of the system. They call `connect` with the uid of each project.
- `connect` can give no client of the tenant. Then for a profile of the tenant or of the system,
  `ops::consumers_with` puts the error of `connect` in `ProjectsRead::error`. So
  `ConsumersReport::exit_code` gives `2` with no consumer. Before, the project listing of the
  scope of the profile read as the listing of the tenant.
- `ops::consumers_with` reads the scope of an app profile into `ConsumedProfile::scope`,
  `project_uid`, and `project_name`. It lists the app deployments of each project that can use
  the version, and `ConsumersReport::projects_read` names the projects. `ConsumersOptions::list_only`
  stops the listing.
- `ops::APP_NO_SECOND_READING` has a new text: it is the reason for an app profile whose document
  names no scope.
- `api::Palette::app_deployments` is new: the app deployment listing of the scope.
- `api::Palette::profile_download` gives a download, and no `Error::NotArchive`, when the list
  of the download names a file that the download does not hold. The pack of that file has
  `api::PackFile::NotReadable`, with the reason `the download does not hold <path>`.
- `ops::ListKind` has the new variants `Registries` and `Packs`. A `match` with no wildcard arm
  must name them. `ops::list` refuses `Packs` with `Error::Usage`, before it connects.
- `ops::Listing` has the new field `registries`, of the new type `ops::ListedRegistry`. A
  struct literal must set it, and a pattern with no `..` must name it. The kind of a registry is
  the new closed set `model::registry_kind::RegistryKind`.

### For a user of the library of strata-preflight

- `report::CheckResult` has the new field `failed_request: Option<probe::Call>`. A literal must
  set it. `report::assemble` sets it from `probe::Ran::failed_request`.
- `report::SectionScore` has the new fields `probe_failed: u32` and `warned: u32`. A literal must
  set them. `failed` counts the counted failures alone.
- `report::Summary` has the new field `counted: u32`. A literal must set it.
  `Summary::not_counted` is true when the verdict is `NOT COUNTED`.
- `probe::LiveBackend` keeps a 401 and a 403 for the run, and gives the same error to each check
  that sends the request.
- `probe::run_check` writes the marks into the body of a failed read of an exec check before the
  cut. It does the same for a check of Palette.

## Release 0.33.0: changes that need action

Release 0.33.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **A version that does not parse reads as its first three numbers.** Palette reads it so too.
  Before, strata put such a version above each version that parses. See
  [The order of versions](../internals/palette/profiles.md#the-order-of-versions).
  - A tail of text right after the numbers puts the version below each pre-release of its
    numbers, and makes it a pre-release. `1.1.8.develop` is below `1.1.8-alpha` and `1.1.8`. So
    `<name>@latest` gives `1.1.10` over `1.1.8.develop`.
    Before, it recorded the develop build. `pack:<name>@latest` skips such a version too.
  - Text right after the third number is below a tail after a dot, as the crate `versions`
    orders it. So `1.2.3rc1b` is below `1.2.3.develop`. The crate reads `1.2.0rc1b` as the two
    numbers `1.2` and the tail `0rc1b`. So `1.2.0rc1b` is above `1.2rc1` and below `1.2.develop`.
  - A tail of numbers puts the version above its numbers. `10.4.0.1` is above `10.4.0` and
    below `10.5.0`. So `@latest` gives `10.5.0`. Before, it kept `10.4.0.1`.
  - A tail after `-` or a dot after a fourth number puts the version above its four numbers, as
    the crate `versions` orders it. `1.2.3.4` is below `1.2.3.4-rc1`, and `1.2.3.4-rc1` is below
    `1.2.4`. Text right after the fourth number puts the version below its four numbers and above
    its three: `1.2.3.4rc1` is above `1.2.3` and below `1.2.3.4`. Text after the fourth number
    still makes a pre-release.
  - Text before the numbers reads as the numbers too, as Palette reads it. `chart-1.2.3` is
    above `1.2.2` and below `1.2.3-alpha`, and it is a pre-release. Of two versions with the
    same text before the numbers, the rest decides: `chart-1.2.3.develop` is below
    `chart-1.2.3-alpha`, and `chart-1.2.3+5` equals `chart-1.2.3`.
  - `strata list` and `strata packs` list such a version in the new order. `latest` of
    `strata packs` marks the version that `@latest` records.
  - `behind` names `10.5.0` as newer than the pin `10.4.0.1`. Before, it named nothing. It
    names a develop build as newer only with `--pre-release`, or for a pin that is a
    pre-release.
  - `versionMove` of `strata-diff/1` follows the new order. A move from `1.2.3.4` to `1.3.0` is
    `forward` now.
  - A record that `@latest` wrote before can name a develop build. Take the record again to
    pin the version that `@latest` gives now.
- **One or two numbers and a tail of text make a pre-release of the version of the numbers.** An
  example is `1.2.develop`. A missing number is `0`, so it is above `1.1.10` and below
  `1.2.0-0`. Palette reads no version in such a text, and strata follows the order of the crate
  `versions`. Before, strata put it above each version. See
  [the rule of `@latest`](./refs.md#rules).
  - Text right after the last number is below a tail after a dot, as the crate orders it. So
    `1.2rc1` is below `1.2.develop`, and `1rc1` is below `1.develop`. The crate reads such a
    number only in the last part. So `1.2a1b` holds one number and the tail `2a1b`, and `1a1b`
    holds no version.
  - `<name>@latest` on `1.2.develop`, `1.10.0`, and `1.9.0` gives `1.10.0`. Before, it recorded
    `1.2.develop`. `@latest` skips such a text while the name has a version that is no
    pre-release. This holds for `pack:<name>@latest` too.
  - `strata list` and `strata packs` list such a text by its numbers. `latest` of
    `strata packs` marks the version that `@latest` records.
  - `behind` names such a text as newer only with `--pre-release`, or for a pin that is a
    pre-release. So `behind --pre-release` names `1.2.develop` as newer than `1.1.10`.
  - `versionMove` of `strata-diff/1` follows the new order. A move from `1.2.develop` to
    `1.10.0` is `forward` now, and a move from `1.2.0-rc.1` to `1.2.develop` is `back`.
  - A record that `@latest` wrote before can name such a text. Take the record again.
- **A text with no number at its start and no three numbers is below each version.** Examples
  are `develop` and `LTS__24.x`. Before, strata put it above each version. Two such texts keep
  the natural order: `LTS__24.x` is above `LTS__22.04`.
- **A `v` in front of the three numbers does not count in a tie.** Palette reads `v1.1.8.1`,
  `1.1.8.1`, `v1.1.8`, and `1.1.8` as `1.1.8`. Now `v1.1.8.1` equals `1.1.8.1`, as `v1.1.8`
  equals `1.1.8`. Before, `v1.1.8.1` was above `1.1.8.1`.
  - When both are the highest versions of a name, `<name>@latest` gives
    `profile-name-ambiguous`. Before, it recorded `v1.1.8.1`.
  - `versionMove` is absent for such a pair.
- **`strata preflight`: no `reproduce` line deletes or changes anything, and none
  names `examples/live`.** Each line reads. See
  [The reproduce lines](./preflight-rules.md#the-reproduce-lines).
  - Six lines that changed something are gone. Three are the `api.sh delete-named`
    of `versions-outside-state`, the `--delete` of `eks-delete-waits`, and the
    `unlock` of `pause-agent-upgrades`. Two are the `gcloud services enable` of
    `gke-api-off` and the `az provider register` of `azure-resource-providers`.
    The last is the `crane auth login` of `ecr-token`, which wrote the
    configuration file of Docker. Its `crane digest` line stays.
  - The lines that ran a script of the live example read the cloud with `aws`,
    `gcloud`, or `curl` now. `inventory-managed` says in words that only the lab
    can reproduce it.
  - The `evidence[]` of a rule names no path of the live example. A `ref` names
    the page of the live example, or it is empty and the note names the script.
  - A script that reads a line of `reproduce[]` by its position must read the new
    lines.
- **`strata preflight`: a `reproduce` line sends the key of Palette in a config
  of `curl`.** No argument holds the key. See
  [The reproduce lines](./preflight-rules.md#the-reproduce-lines).
  - The line holds `--config <(printf ...)` in place of the header `ApiKey` after `-H`.
    Run it in a shell with `<( )`, such as bash or zsh. A POSIX `sh`, such as `dash`,
    cannot run it.
  - In a line that the report adds, the options of `curl`, such as `-o body.json`,
    follow the header `ProjectUid` now.
  - `rules[].reproduce` of `--rules --json` holds the template `{{ palette_curl }}`
    in place of the headers. The report fills it.
  - A script that reads the headers of a `curl` line must read the new form.
  - The line checks the key first, with `[[ ]]`. A key with a line break stops the line before
    `curl`, with `the key of Palette holds a line break`, and the line exits `1`. In the config,
    the line puts a `\` before each `\` and each `"` of the key.
- **`strata preflight`: a line that sends `validate/repave` says what Palette saves.** Palette can
  save the address of a console there. See
  [What the route saves](../internals/palette/validate-routes.md#what-the-route-saves).
  - The lines of `engine-repave-rules`, `eks-repave-answers`, and `gke-repave-answers` end
    with a comment that says it. So does the line that the report adds for the check of each.
  - `rules[].reproduce` of `--rules --json` holds the template
    `{{ saves_comment("console-address") }}` in place of the comment. The report fills it.
  - The check of each of the three rules has `saves: console-address` in `--rules --json`.
- **`strata --help` and `strata-preflight --help` name the book at its public
  address.** It is `https://como-technologies.github.io/strata/`, and it opens with
  no login. A script that reads the last line of the help reads the new address.
- **The report of an offline run says `offline` after the tiers.** The first line
  of the terminal report reads `tiers static, offline`. The markdown and the HTML
  reports use the same words. A script that reads that line gets a new word.
  `strata-preflight/1` has the new field `options.offline`. Read the field: the
  text forms can change in any release.
- **`strata preflight --out` writes no `world.json` and no `entity.json`.** The
  two files hold the values of the variables. Give `--world` beside `--out` to
  write them. See [The report on disk](../commands/preflight/report.md#the-report-on-disk).
  - `--out` writes `report.md`, `report.json`, and `report.html` alone. A script
    that reads one of the two files after `--out` must give `--world`.
  - `--world` without `--out` is a usage error with exit `2`.
  - When the run writes no world, the reproduce lines name `$OUT` in place of the
    directory of `--out`. The last line of each form of the report says how to
    write the two files.
  - A line that the report adds writes `request.json` and `body.json` into the
    folder of `world.json`, not into the current directory. So it holds
    `> $OUT/request.json`, `--data @$OUT/request.json`, `-o $OUT/body.json`, and
    `--slurpfile body $OUT/body.json`.
  - `strata-preflight/1` has the new field `options.outWorld`: `true` when
    `--world` wrote the two files into `outDir`.
- **A preflight report holds a mark in place of each value of a variable.**
  Palette can quote such a value in a refusal. The mark names the variable,
  such as `[value of pod_cidr]`. See
  [The values in a message](../commands/preflight/report.md#the-values-in-a-message).
  - Each form of the report has the mark: the terminal, the markdown, the JSON,
    and the HTML. So does `messages[]` of `strata-preflight/1`. A script that
    reads a value of a variable from a message must read `entity.json` of
    `--world`.
  - The message of an error holds the marks in the start of the body of the
    answer.
- **`compare` of a profile version with `cluster:<cluster>` answers for that profile.** The
  cluster side holds only the profile that the version replaces, as
  `cluster:<cluster>/<profile>` does. Before, it held each profile of the cluster. See
  [Compare a profile version with a cluster](../commands/compare/clusters.md#compare-a-profile-version-with-a-cluster).
  - On a cluster that runs the version and other profiles, `compare` exits `0` now. Before, it
    exited `1`, with a line `ADDED` or `REMOVED` for each pack of the other profiles.
  - With `--repave` and `--validate`, the report has no line for a profile that the move does
    not change. The question to Palette is the same.
  - In `--json`, `ref` of the cluster side names the profile, such as
    `cluster:payments/aws-stack`, and `cluster.profiles` holds that one profile.
  - A version of an add-on that the cluster does not run, two clusters, and a
    `cluster:<cluster>/<profile>` ref give what they gave before.
  - To compare each profile of a cluster with a release, compare a record of the cluster.
- **`behind` names the newer published versions of each profile version that a record
  holds.** See [Newer versions of a profile](../commands/behind.md#newer-versions-of-a-profile).
  - A record of a profile version, or of a cluster that runs it, exits `1` when Palette holds
    a newer version of the profile. Before, `behind` read the pins alone, so such a record
    could exit `0`.
  - A profile version that strata cannot read makes the exit `2`. A version that Palette no
    longer holds is `gone`, and the exit does not change.
  - The terminal report ends with one `[profile]` line for each profile version. Its first
    line ends with `; <n> profile versions: <m> behind`, and `, <k> not checked` after a failed
    read. The markdown report has a second table. A script that reads the text must read the
    new lines, or read `--json`.
  - `behind` sends one more request for each profile version, and one for the newest version
    of each profile version that is behind. With `--pin`, it sends none of them.
- **The observer gives the status `newer` to a profile with a newer version.** Before, such
  a profile was `ok`. Only a pack with a newer version gave the status. Its row holds the new
  field `newerVersion`, and `counts` of `/v1/cluster` holds `newerProfileVersions`. See
  [The newer versions of a profile](../development/observer.md#the-newer-versions-of-a-profile).
- **`behind` names the move to the newest profile version.** A new line
  `bump to <version>: <level> <flags>` follows the time of the create. It comes under the line
  `[profile]` of a version that is behind. `profiles[].bump` of `--json` holds the same, with
  `packs[]`. The markdown table of the profiles has the new column `bump`. See
  [The move to the newest profile version](../commands/behind.md#the-move-to-the-newest-profile-version).
  - A script that reads the text must skip the new line, or read `--json`. A script that reads
    the cells of the markdown table must read the new column.
  - Without `--no-impact`, `behind` reads the pack manifests and the variables of the two
    versions of each move. A comparison that fails makes the version `not checked`, and the
    exit `2`.
- **The observer shows the move to the newest version of a profile.** `newerVersion` holds the
  new field `move`, or `unread` when the compare failed. The detail route takes the side
  `newest`. The versions cycle runs one more `compare` for each profile version that is behind.
  See [The move to the newest version of a profile](../development/observer.md#the-move-to-the-newest-version-of-a-profile).
- **`behind` names the newer profile version that carries a newer pack.** A new line under each
  pin that is behind names it. The line is `<name>@<version> carries <pack>@<version>`, or it says
  that no newer version of the profile carries one. `pins[].carriers[]` of `--json` holds the
  same. The markdown cell of the status of the pin ends with the same words. See
  [The newer profile version that carries a newer pack](../commands/behind.md#the-newer-profile-version-that-carries-a-newer-pack).
  - A script that reads the text must skip the new line, or read `--json`.
  - For each profile version that holds a pin that is behind, `behind` reads the document of each
    newer version. It sends one request for each, also with `--no-impact`. With `--pin`, it reads
    none.
  - The state line of an issue of `upstream-report.sh` holds `carriers` too.
- **The observer shows the carrier of a pack that is behind.** A pack row of `/v1/profiles` holds
  the new field `carried`. A row of `/v1/newer` holds the new field `carriers`. The Compare badge
  of the sides `newer` and `newest` of a pack page is the neutral badge "Newer", and not the red
  badge "Changed". See [The newer versions of a profile](../development/observer.md#the-newer-versions-of-a-profile).
- **The tiles of the page of the newer versions say "newer", and not "behind".** The tile
  "Packs behind" is now "Packs with a newer version". The tile "Versions behind" is now
  "Versions newer than the pins". The numbers and the lines under them stay the same. A check
  that reads the words of the page must read the new labels.
- **Strata reads `~/.palette.env` only from an absolute `HOME`.** Before, an empty
  `HOME` read the file of the working folder. A relative `HOME`, such as `../home`,
  read the file of a folder from the working folder. So a file of a checkout could
  give the address that got the key.
  Now strata reads no file then, and the environment gives each setting. A job with
  a relative `HOME` must set an absolute path, or give the settings in the
  environment. See [Settings](./settings.md).
- **`compare` and `same-release` name the project of each side in two projects.** The terminal
  report of `compare` has the line `project <a> -> <b>` after `root`. The markdown table has the
  row `project`. Under a pair of `same-release`, the line `project <a> -> <b>` comes first. Each
  project is a uid, or `tenant scope`. See
  [Two sides in two projects](./cases/compare.md#two-sides-in-two-projects).
  - A script that reads the line after `root`, or the line after a pair, must skip the new
    line. Read `a.projectUid`, `b.projectUid`, and `records[].projectUid` of the JSON in its
    place: the JSON does not change.
- **`compare` gives a renumber the impact `none`.** A renumber keeps the values, the
  manifests, the params, and the images of a pack. Its version keeps its numbers, such as
  `1.66.0-g4f1c2a9b7d30` to `1.66.0`. The impact is `none (renumber only)` on each layer, and
  `packs[].renumbered` is `true`. See [A renumber](./impact.md#a-renumber).
  - Before, such a pack had the level of a new pack version. That is `repave` on the OS or the
    Kubernetes layer, and `cluster-wide` on the CNI or the CSI layer. Another layer had
    `in-place`. `summary.maxImpact` follows the new level.
  - `behind` gives the same level to a bump from a pin to such a version, in the line
    `bump to <version>: <level>`. The observer shows it in `newer[].impact`.
  - A move to other numbers keeps its level, also with the same values. `ubuntu-aws` `20.04` to
    `24.04` stays `repave`.

- **`same-release --allow renumber` compares the archives of the packs.** It reads them from
  Palette for each renumber whose digest changed. See
  [The archives of the two builds](../commands/same-release.md#the-archives-of-the-two-builds).
  - A renumber whose two archives differ in more than the version of the pack fails. The pair is
    `different`, and a reason names the file. Before, the pair passed, and the line said
    `archive: not compared`.
  - Strata does not compare `version` in `pack.json`. A chart of a Helm registry has no
    `pack.json`, so strata does not compare the line `version` of its `Chart.yaml`. Each other
    line of the file counts, also `appVersion`. A renumber of a chart whose `appVersion` changes
    fails with `Chart.yaml differs`.
  - The line of a renumber says `archive: same files` when the two archives agree, and
    `pairs[].archivesCompared` names the pack.
  - A renumber whose file in the download of a side is no archive fails. Palette can put an
    error answer of the host of a Helm chart there. The line says `archive: not readable`, a
    reason names the version and what the file holds, and `pairs[].archivesNotReadable` names the
    pack. Strata reads the other packs of the download. Such a file does not give the error
    `not-archive`.
  - The command connects to Palette, also for two record files. Without a key, it stops with
    `missing-credential` and exit `2` when a renumber has a new digest. Give the key to the job.
  - Palette takes one download of a version in 10 seconds, and refuses the next with HTTP 429
    and the code `TooManyRequests`. Strata then waits 10 seconds before the next download, for
    each retry of `STRATA_RETRIES`. After the last retry, it stops with the error `api`.
- **`compare` gives the impact `none` to `1.2-rc.1` to `1.2.0`.** A number that a version omits
  is `0`, as Palette reads it. So such a renumber keeps its numbers, and the impact is
  `none (renumber only)`. Before, the move had the level of its layer.
- **`palette-validate`, for a variable or a CIDR that Palette refuses.** The route refuses such a
  body with HTTP `500` and `InvalidDropDownVariable`, `InvalidVariable`, `K8SCidrOverlap`, or
  `CidrParseError`. The code of Palette shows it; no live run shows it yet. Strata now reads such
  a refusal as the answer of the route, and does not send the request again. The verdict is
  `failed`, with the message of Palette, and the exit code is `0`, or `1` with `--strict`.
  Before, the verdict was `error`, and the exit code was `2`. See
  [The validate routes](../internals/palette/validate-routes.md#post-v1spectroclusterscloudtypevalidate).
- **`palette-validate`, for a pool with no subnet.** For AWS with a `vpcId`, the route refuses
  such a pool with HTTP `500` and `RequiredParam`. A live run shows it. Strata
  now reads such a refusal as the answer of the route, and does not send the request again. The
  verdict is `failed`, with the message of Palette, and the exit code is `0`, or `1` with
  `--strict`. Before, the verdict was `error`, and the exit code was `2`. On each other route,
  strata also does not send a request again after HTTP `5xx` with `RequiredParam`.

### For a user of the CI drop-ins

- **`pr-comment.sh` adds no label of an impact for a renumber.** The script reads
  `summary.maxImpact` of `compare`. A change whose packs only move from a pre-release to its
  final version has the maximum impact `none`, so the job adds no label `repave`. The report of
  `upstream-report.sh` gives such a bump the level `none` too.
- **The promotion gate needs the key of Palette when `allow` holds `renumber`.** Strata reads the
  archives of the renumbered packs from Palette. Give the secret `palette-api-key` to
  `promote-gate.yml`, or `PALETTE_API_KEY` to the GitLab job.
- **The reusable workflows read this repository with the token of the caller.** The
  repository is public, so the secret `strata-token` is optional. A call that gives
  it still works. A caller can remove it, and the secret `STRATA_READ_TOKEN` of its
  repository.
- **The GitLab drop-in downloads `install-strata.sh` from the page of the release.**
  The variable `STRATA_TOKEN` is optional: the installer sends it to the API of GitHub.
- **The steps of the observer make no pull Secret.** The image and the chart are
  public. An install that has the Secret `ghcr-pull` still works. Delete the Secret
  to remove the token from the cluster.
- **`just observer-up` makes no pull Secret, and reads no token file.** The variable
  `GHCR_PULL_TOKEN_FILE` has no effect now. A Secret `ghcr-pull` from an earlier run
  stays in the cluster. Delete it, or run `just observer-down`, to remove the token.
- **`pr-comment.sh cluster:<cluster> <version>` comments on one profile of the cluster.** The
  script runs `compare`. So the comment names only the packs of the profile that the version
  replaces. The maximum impact and the label come from those packs.
- **`merge-gate.sh` reads a version that does not parse by its first three numbers.** The
  script reads `versionMove`, so it follows the new order.
  - A move from `1.2.3.4` to `1.3.0` passes the gate now. Before, it failed with `BEHIND`.
  - A move from `1.3.0` to `1.2.3.4`, or from `1.1.10` to `1.1.8.develop`, fails the gate
    with `BEHIND` now. Add the line `Rollback: <record> to <name>@<version>` to a commit, or pin
    a final version.
  - A move from `1.2.develop` to `1.10.0` passes the gate now. A move from `1.10.0` or from
    `1.2.0-rc.1` to `1.2.develop` fails with `BEHIND` now. Before, these verdicts were the other
    way.
- **`preflight.sh` finds the key in the places where strata looks for it.** Before,
  it read `PALETTE_API_KEY` alone. Without that variable, the job ran offline and
  said nothing.
  - Now a key in `SPECTROCLOUD_APIKEY` or in `~/.palette.env` makes the job read
    Palette. When the job sets no tier, it also runs the palette tier and the
    cloud tier. So it can fail on a check that did not run before.
  - To keep the static tier alone, give `--offline` to the script. The GitLab job
    gives it when `STRATA_PREFLIGHT_TIER` is `static`.
  - A job with no key says in its log that the run is offline, and why. See
    [The key of the job](../automation/preflight.md#the-key-of-the-job).
- **`merge-gate.sh` reads `~/.palette.env` as strata does.** A line such as
  `PALETTE_API_KEY=""` is no key now, so the gate omits the verify and says so. A
  line such as `PALETTE_API_KEY = k` is a key now, so the gate verifies.
- **`merge-gate.sh` and `preflight.sh` need `palette-key.sh` beside them.** The
  installer puts it there. The reusable workflows run the scripts from the
  checkout of the tag, which holds it. A pipeline that copies one script by hand
  must copy `palette-key.sh` too. Without it, a script that looks for the key
  stops with exit `2`.
- **The artifact of the preflight job holds no `world.json` and no
  `entity.json`.** This holds for `preflight.yml`, for the GitLab job
  `strata-preflight`, and for `preflight.sh`. The two files hold the values of
  the variables, and each reader of a run can download the artifact.
  - To keep them, give the input `world: true` to `preflight.yml`, or set
    `STRATA_PREFLIGHT_WORLD` to `true`. See
    [The files of the job](../automation/preflight.md#the-files-of-the-job).
  - A later step that reads `world.json` or `entity.json` from the directory of
    the job must set that input.
  - A message of the three reports, of the summary, and of the comment has a
    mark in place of each value of a variable.
- **`palette-key.sh` reads `~/.palette.env` only from an absolute `HOME`, as strata
  does.** Before, a relative `HOME` read the file of a folder from the working
  folder. Now, when no variable gives a key, `merge-gate.sh` omits the verify and
  `preflight.sh` runs offline.

### For a user of the library of strata

- **The package is `strata-palette`.** Rust code names the crate `strata`, as before. A git
  dependency on a tag adds `package = "strata-palette"`, and the package goes to crates.io under
  that name. See [Add the dependency](../automation/library.md#add-the-dependency).
- `BOOK_URL` is `https://como-technologies.github.io/strata/`, the public address of the book.
- `reference::version::compare` reads a version that does not parse by its first three numbers.
  `reference::version::pick` follows that order.
  - Where Palette gives no order or reads no version, `compare` follows the order of the crate
    `versions` 8.0.1. It puts `1.2.develop` above `1.1.10` and below `1.2.0-0`, and
    `1.1.8.develop` below `1.1.8-0`. It puts `1.2rc1` below `1.2.0rc1b`, and `1.2.0rc1b` below
    `1.2.develop`. It puts `1.2.3rc1b` below `1.2.3.develop`, and `1.2.3.4rc1` above `1.2.3` and
    below `1.2.3.4`. Before, it put each such text above each version.
  - `compare` puts a text with no number at its start and no three numbers, such as `develop`,
    below each version.
  - A `v` in front of the three numbers does not count in a tie, so `v1.1.8.1` equals `1.1.8.1`.
  - For `latest`, `pick` skips a pre-release while an item has a version that is no pre-release.
    It gives a text with no version only when no item holds a version.
- `reference::version::is_pre_release` is true for a text with a tail of text after its three
  numbers, such as `1.1.8.develop`, `1.2.3rc1`, `1.2.3.4-rc1`, and `1.2.3.4rc1`. It is also true
  for a text with other text before its three numbers, such as `chart-1.2.3`. One `v` in front
  is no such text. It is true for one or two numbers and a tail of text, such as `1.2.develop`
  and `1.2rc1`. A tail of
  numbers, as in `10.4.0.1`, makes no pre-release. It was false for each text that does not
  parse, and it stays false for a text with no version, such as `develop`.
- `ops::snapshot_pair` of one version of a cluster profile and a `Ref::Cluster` with no
  `profile` gives a cluster record of the profile that the version replaces. Its
  `source.reference` names that profile.
- `ops::snapshot_pair` gives `connect` the `diff::Side` that it reads, so that each side can
  read its own project. Its `connect` is `FnMut(Side) -> Result<Palette<A>>`, not
  `FnMut() -> Result<Palette<A>>`. Give `|_| connect()` to get the result of 0.32.2.
- `config::Config::from_env` reads no `~/.palette.env` when `HOME` is empty or relative.
  Before, it read the file of the working folder, or of a folder from the working
  folder.
- `ops::BehindReport` has the new field `profiles: Vec<ops::ProfilePin>`.
  `ops::BehindSummary` has the new fields `profiles`, `profiles_behind`, and
  `profile_errors`. A struct literal must set them, and a pattern with no `..` must name
  them. `ops::ProfilePin` and `ops::NewerProfile` are new.
- `ops::ProfilePin` has the new field `bump: Option<ops::Bump>`, and `ops::Bump` has the new
  field `packs: Vec<ops::BumpPack>`. A struct literal must set them. `ops::BumpPack` is new.
  `api::Palette::profile_raw` is new: it reads the rest of a profile version from its document.
- `ops::Pin` has the new field `carriers: Vec<ops::PinCarrier>`. A struct literal must set it.
  `ops::PinCarrier` and `ops::Carrier` are new.
- `ops::behind` reads the document of each profile version that the records hold, through
  `connect` of the project of the first record. `BehindReport::exit_code` gives `1` for a
  profile version that is behind, and `2` for one that strata could not check.
- `ops::same_release_with` takes `ops::SameReleaseOptions` in place of a `Policy` and a `bool`.
  `SameReleaseOptions { policy, allow_no_digest, ..SameReleaseOptions::default() }` gives the
  result of 0.32.2. The new field `allow_renumber` is `--allow renumber`.
- `ops::same_release_with` takes `connect` and `progress`, and returns a `Result`. `connect`
  gives the client of the project of a record, as for `ops::verify_many`. It connects only for a
  renumber whose digest changed. Without `allow_renumber`, it sends no request. `ops::same_release`
  sends none, as before.
- `ops::PairStatus` has the new value `Renumber`. A `match` with no wildcard arm must name it.
- `ops::Pair` has the new fields `renumbers`, `archives_compared`, `archives_changed`,
  `archives_not_readable`, and `archives_not_compared`. `ops::Chain` has `allow_renumber`, and
  `diff::PackDiff` has `renumbered`. A struct literal must name them. `diff::Renumber`,
  `ops::ArchiveChange`, and `ops::ArchiveNotReadable` are new.
- `api::PaletteApi` has the new method `get_file`, with a default that gives
  `Error::Transport`. A type that wraps another API must forward it, so that a download reaches
  Palette. `api::Palette::profile_download`, `api::ProfileDownload`, `api::DownloadedPack`,
  `api::PackFile`, `api::PackArchive`, and `api::MemoryApi::with_file` are new.
  `DownloadedPack::file` is the `PackFile` of a pack: `NoArchive`, `Archive`, or `NotReadable`
  with its reason. `DownloadedPack::archive` gives the archive when strata reads one.
- `Error::NotArchive` is new. A `match` with no wildcard arm must name it.
- `api::codes::ValidateRoute::ClusterCreate` refuses the whole request with HTTP `500` and
  `InvalidDropDownVariable`, `InvalidVariable`, `K8SCidrOverlap`, or `CidrParseError`.
  `refusal_codes` gives the four codes, and `refuses_answer` and `refuses_request` read them.
  `Error::class()` now gives `Terminal` for an HTTP `5xx` with one of these codes. It gave
  `Transient`.
- `api::codes::ValidateRoute::ClusterCreate` also refuses the whole request with HTTP `500` and
  `RequiredParam`, and `refusal_codes` gives it. `api::codes::is_refusal_code("RequiredParam")` is
  `true`, so `Error::class()` gives `Terminal` for an HTTP `5xx` with `RequiredParam` from each
  route. It gave `Transient`.

### For a user of the library of strata-preflight

- `rule::PaletteCheck` has the new field `saves: Option<curl::Saves>`, what Palette saves at the
  request of the check. A struct literal must set it to `None`, and a pattern with no `..` must
  name it. A rule file takes `saves: console-address` in a check of kind `palette`.
- `report::Options` has the new field `offline: bool`. A literal must set it.
  With `false`, the text forms are those of 0.32.2. `run::run` sets it to `true` when
  `Backend::has_palette` gives `false`.
- `report::Options`, `run::RunInputs`, and `run::WatchInputs` have the new field
  `out_world: bool`. A literal must set it. With `false`, the reproduce lines name
  `$OUT`, and not `out_dir`. Give `true` only when the program writes `world.json`
  and `entity.json` into `out_dir`.
- A reproduce line that the report adds writes `request.json` and `body.json` into
  the folder of `world.json`, not into the current directory.
- `report::assemble` writes a mark, such as `[value of pod_cidr]`, in place of each
  value of a variable in the `messages` of each `CheckResult`.
  `probe::run_check` writes the marks into the body of an answer that failed,
  before strata cuts the body in the message of the error.

## Release 0.28.0: changes that need action

Release 0.28.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **`strata packs`: `latest` marks the version that `<name>@latest` records.** Before,
  it marked the highest version, also when that version was a pre-release.
  - The two differ when the highest version is a pre-release and the registry has a version that
    is not a pre-release. An example is `1.31.0-rc.1` above `1.29.0`. `latest` marks `1.29.0` now.
  - `latest` marks one of the versions that the listing keeps. With `--cloud`, that is not
    always the version that the ref records, because the ref ignores `--cloud`. With `--cloud`,
    the listing keeps the versions that support that cloud. An example is `2.0.0` for `aws` and
    `1.0.0` for `gcp`. `strata packs <name> --cloud gcp` marks `1.0.0`, and
    `pack:<name>@latest` records `2.0.0`.
  - `paletteLatest` stays on the version that Palette marks. `--latest` keeps that version
    too, and the terminal output marks it `latest in Palette`.
  - A script that reads the highest version must read the first entry of `versions[]`. The
    list is in the order of Semantic Versioning, from the highest.
- **`pack:<name>@latest` picks from the versions that the registry serves.** Release 0.27.0
  picked from each version of the pack listing. `strata packs` omits a version with no tag in the
  answer of the registry, unless Spectro Cloud retired it. Palette does not serve such a version.
  Now the ref and the listing use that one list.
  - If `1.30.0` has no tag and `1.29.0` has one, the ref records `1.29.0`. Release 0.27.0
    recorded `1.30.0`. `latest` marks `1.29.0` in both releases.
  - A FIPS tenant gives no tag to a version that is not FIPS compliant.
  - An exact version, such as `pack:<name>@1.30.0`, reads the whole listing as before.
- **The message of `snapshot-schema` names the field inside the cluster of a record.** It
  named `source.cluster` for each such field. Now it names `source.cluster.profiles[0].version`,
  for example. The error document has the new key `field`, which holds the same path. A script
  that matched `source.cluster` in the text of the message must match the full path.
- **`stale-record`: `cluster` holds the uid of the cluster.** It held the name, while the
  other errors of a cluster held the uid. The new key `name` holds the name. A script that read
  the name from `error.cluster` must read `error.name`. The message stays.
- **The policy `valuesHash` of a group with a password in values of no canonical form changes.**
  - A key of such values is a map or a list. An example is a template with no quotes. See
    [Values with no canonical form](./cases/snapshot.md#values-with-no-canonical-form).
  - The hash covered the text with each password in clear. It covers the text with `********`
    now. A new password changes no hash, and the record of a saved directory has the hash of
    the record of the fetch.
  - Other values keep their hash. That includes values of no canonical form that hold no
    password. A record of 0.27.0 of a group with such values has the same `policy` tier as a
    new record.
  - A record of 0.27.0 or before of a group with a password differs in the `policy` tier from a
    new record of the same group. `compare` and `verify` show that difference. The root does not
    change. Take the record again.
  - A snapshot, `verify`, and `compare` of such a group give the error `serialize` and exit `2`
    when strata cannot mask a password in the values. A snapshot writes no record. `save_dir`
    gave that error before. In 0.27.0, `verify` and `compare` gave exit `0` for such a group.
  - Taking the record again gives the same error. Quote the template, or change the block scalar
    in the values of the group.
- **`verify-report.sh` and `upstream-report.sh` run when an open issue has no text in its
  body.** GitHub gives `null` as the body of such an issue.
  - `upstream-report.sh` stopped with a jq error on each version of jq. `verify-report.sh`
    stopped on the jq of `ubuntu-latest`.
  - Both scripts read the first line of such a body as an empty line now. They skip the issue
    and do their usual work. No script of yours needs a change.
- **`pr-comment.sh` skips a comment with no text.** The jq filter stopped with an error on a
  body that is `null`.
  - The script skips such a comment and continues. This is the rule of `verify-report.sh`. No
    script of yours needs a change.
  - The call that creates the label of the impact is quiet now, as in the report scripts. It
    prints what the host says only when the call fails.
- **`install-strata.sh` prints its notes when `STRATA_QUIET` is set.** Release 0.27.0 hid them.
  That included the note that says that the signature is not checked.
  - `STRATA_QUIET` stops the progress messages of the `strata` binary. No script in `scripts/ci/`
    reads it. See [Settings](./settings.md).
  - The notes go to standard error. The path of the binary on standard output does not change.
- **`strata-preflight`: seven rules read a version as `strata` does.** The rules are
  `capa-stack-release-behind`, `ccm-version`, `edge-agent-version`, `gke-version-not-offered`,
  `eks-version-not-offered`, `eks-addon-version`, and `maas-os-image`.
  - `capa-stack-release-behind` stopped with an error for `--release 4.11.0-rc.1`. It compares
    the numbers of the release now. A `--release` that is no version is still an error, and the
    message names it.
  - `capa-stack-release-behind` compared a tag with four numbers, such as `1.26.15.1`. It stops
    with an error now, and the message names the tag. A tag such as `1.26.x` was an error before
    too.
  - `ccm-version` and `edge-agent-version` read a `v` before a version, and build data after
    it. A version with one of them can give another result than before.
  - The last four rules cut the version of a pack at the dots. The text `v1.32.1` gave the line
    `v1.32`, and `1.32+build.5` gave `1.32+build`. No cloud offers such a line, so the rule
    failed. The four rules read the numbers now. Both texts give the line `1.32`, as `1.32.1` did.
  - `gke-version-not-offered` matches an exact version when the pack writes three numbers. It
    matches `1.34.11` now for `v1.34.11`, `1.34.11-rc.1`, and `1.34.11+build.5`. Before, it
    matched the whole text, so these texts failed.
  - `maas-os-image` reads the numbers 22 and 4 as Ubuntu 22.04, so the text `22.4` passes now.
    Before, only the text `22.04` passed. Its message names the version as the pack writes it.
    It named the first two parts of the text.
  - A text that is no version reads as it did in 0.27.0 in the five rules that cut it. Examples
    are `1.26.x` and `4.10.x`. These rules read the first two parts between the dots.
  - `maas-os-image` reads the first two parts of such a text as numbers. So `22.4.x` and
    `22.4.1.1` pass now, and they failed before.
- **`strata-unknown/1` and `strata-report/1` lose the fields `palette`, `status`, and `errorCode`.**
  No release of strata wrote them. A log or a report of a command of 0.27.0 never held them.
  - A line or an entry with one of these fields is not valid now. `strata report` stops with the
    error `log-invalid`, and the endpoint answers 422. Only a log that a person edited, or the log
    of a program that called `Watch::palette_release`, has one.
  - The table of `strata report --format markdown` has the columns `set`, `value`, `route`,
    `count`, and `strata`. It had `Palette`, `status`, and `error code` too.
  - The issue of the endpoint has no row `Releases of Palette` and no row `Refusals`.
- **A value of the log and of the report is one printable ASCII word.** Release 0.27.0 kept
  each character that is not a control character.
  - Strata writes a `?` for each space, and for each character that is not printable ASCII.
    Examples are a zero width space and a letter that is not ASCII. No value of a closed set of
    strata has a space.
  - Markdown drops one space at each end of a code span. So the values `pending` and ` pending `
    gave two issues that look equal.
  - A value of more than 64 characters ends with `...`. It ended with `…`.
  - A line of an older log with a space, or with such a character, is not valid now.
    `strata report` stops with the error `log-invalid`. Delete the line, or delete the file
    `strata-unknown.jsonl`.
  - The endpoint of 0.27.0 took a report with such a value. The endpoint of 0.28.0 answers 422 for
    the whole report. A client of 0.27.0 then marks no line, so it sends the same report at each
    run. No other value of that log reaches the endpoint.
  - After the update, the send of a run skips such a line. It sends the other lines of the log.
    The run writes a warning that gives the count of the skipped lines and the number of the
    first one. `--quiet` hides the warning, and the exit code stays `0`.
  - `strata report` still stops with the error `log-invalid` on such a line. Delete the line to
    stop the warning.
  - The mark counts each line of the log that is not blank, valid or not. This is the meaning in
    0.27.0, so a mark of 0.27.0 and a mark of this release mean the same. The update moves no mark.
  - A line that you delete before the mark moves the mark. The next line moves up under it, and the
    send skips that line. For each line that you delete before the mark, lower the number in the
    file `strata-unknown.sent` by 1.
- **`strata-preflight`: `answer` of a check with a second command has the exit code of each command.**
  Only `iam-role-policy-quota` has a second command.
  - `answer` was `exit 0`, the exit code of the first command alone. A failed read of the quota
    also showed `exit 0`. It is `exit 0; exit 254` now, in the order of `ran`.
  - A script that compares `answer` of this rule with `exit 0` must read both codes.
  - The lines of `reproduce` for `.exec` and `.also` hold the exit codes that the commands gave.
    They held `exit: 0` for both.
- **`strata-preflight`: the ledger of the binary counts the 13 clean runs of `iam-ten-policies` for `iam-role-policy-quota`.**
  - The runs named the old id, so they counted for no rule. A clean build that passes the quota of
    10 also passes the quota of 20. The confidence of the rule in the report counts them now.
    `--promotion` counts them on `aws` and on `eks`.
  - The ledger no longer holds runs of `eks-ami-type`, `profile-cloud-mismatch`, and
    `gke-pool-multiple-3`. These rules left the catalog, so the runs counted for no rule.
  - A ledger that you give with `--ledger` keeps its own ids. Rename the old ids as the
    [release 0.27.0](#release-0270-changes-that-need-action) item of the rule says.
- **The root item of release 0.26.0 names four hashes. Four more hashes change with it.**
  They are `contentDigest`, `hash.authored` and `hash.node` of a pack, and the `hash` of a
  tier. The characters are those of that item.
  - `same-release` of a record of 0.25.0 and a record of 0.26.0 or later for one raw
    directory gives `different` and exit `1`. It names the pack and says that the authored
    hash differs.
  - The action stays the same: take both records with one release. See
    [Release 0.26.0](#release-0260-changes-that-need-action).
- **`merge-gate.sh` stops with exit `2` when strata is older than the script.** The strata of
  0.25.0 writes no `versionMove`. With it, the script of 0.26.0 or later found no backward pin and
  the gate was green.
  - The script reads the schema of the comparison, `strata schema diff`, and looks for the field.
    It compares no version numbers.
  - The reusable workflows and the GitLab job install the script and the binary from one tag, so
    they do not change. A local run or a custom job must use the strata of the same release.
- **The legend text of the status `registry-move` of `same-release` changes.** `legend.status`
  says "moved to another registry" in place of "pinned to another registry". The text is for a
  reader, and no script needs a change.
- **Some descriptions in `strata schema` and in `strata-preflight --schema` have new words.** The
  doc comments of public items feed them. No key or id changes. One type changes: see the item
  for `fix.owner` below. No other change needs a change in a script.
  - `strata schema behind`: the description of `newer` in a pin.
  - `strata schema consumers`: the description of the definition `ClustersRead`.
  - `strata schema diff` and `strata schema verify-summary`: the description of `tagRenamed` in
    a pack.
  - `strata schema packs`: the descriptions of `latest` and `paletteLatest` in a pack build.
  - `strata-preflight --schema report`: the descriptions of the verdicts `not-run` and
    `skipped`, and of `answer` and `requests` in a check.
  - `strata-preflight --schema rules`: the descriptions of the checks `palette`, `exec`, and
    `watch`, and of `check` and `when` in a rule.
  - `strata-preflight --schema report` and `--schema rules`: the description of `owner` in a fix.
- **`strata-preflight`: the `owner` of a fix is one of six values.** The values are `palette`,
  `provider`, `lab`, `strata`, `operator`, and `none`. In 0.27.0 the owner was free text.
  - A rule file of `--probes` with another owner stops the run with the error `catalog` and
    exit `2`. A file with `owner: team-network` ran in 0.27.0. Use `operator`, and name the team
    in the text of the fix.
  - `fix.owner` in `strata-preflight/1` and in `strata-preflight-rules/1` is a list of six
    values in the schema, and no longer a `string`. The ids stay, because the catalog writes
    only the six values.
  - `report::Report` refuses a report of 0.27.0 with another owner. Only a custom probe writes
    such an owner. Change it in the file of the report before you read the file again.
- **`strata-preflight --watch`: a deleted cluster ends the watch.** In 0.27.0, a cluster with
  `metadata.isDeleted` and the state `Deleting` read until the limit. Then each rule that passed
  became an error, and the exit code was `2`.
  - The watch ends at the first reading now. The exit code is `0` when no counted rule failed,
    as it was for the state `Deleted`.
  - A pipeline that gated on exit `2` for such a cluster passes now.
  - The verdict of a watch that ended at a cluster that is gone says so. It was
    `OK: each counted check passed`, and it is `OK: the cluster is gone; no counted check failed`
    now. A watch with no check that ran says `OK: the cluster is gone; no check ran`.
  - The new words are in `summary.verdict` of the JSON, and in each form of the report. A script
    must read `summary.exitCode`. The exit code stays `0`.
  - A watch of a cluster that is not gone keeps its words. A failed or an error verdict keeps its
    words too, also for a cluster that is gone.
- **`strata-preflight`: the words of a count and of the messages of the rules change.** A script
  must read `summary.exitCode`, and not the text.
  - `summary.verdict`, `subject.source` of a watch, and the last line of `--promotion` agree each
    noun with its count. An example is `4 readings` in place of `4 reading(s)`.
  - The terminal form and the markdown of a report change in the same way. The summary says
    `1 rule applies` and `0 of 1 check passed`.
  - The messages of 17 rules wrote `(s)` after a noun. Each one agrees the noun with its count
    now: `1 key pair`, `2 key pairs`, or `no key pairs`. A count of zero reads `no`, as the
    summary does. A test of the catalog refuses `(s)` in a rule.
  - The rules are `aws-region-not-enabled`, `eks-fargate-private`, `dedicated-hosts`,
    `aks-system-pool`, `edge-two-node`, `edge-host-in-use`, `edge-host-resources`,
    `edge-host-duplicate`, `vsphere-instance-floor`, `ssh-key-pair`, `gke-pool-roll`,
    `macro-silent`, `eks-one-zone`, `variables-in-use`, `pvc-lb-leftover`,
    `leftovers-before-build`, and the `reproduce` line of `eks-quotas`.
  - Six messages have more than new nouns:
    - `eks-fargate-private` says `the route table of 2 subnets (a, b) sends 0.0.0.0/0 to igw-1`.
      It said `subnet(s) a, b route 0.0.0.0/0 to igw-1`.
    - `edge-host-in-use` says `part of 1 cluster (other-cluster)`, and `macro-silent` says
      `reads 1 macro (region)`. Each one puts the names in brackets after the count.
    - `edge-host-duplicate` says `is in the pools a, b`.
    - `pvc-lb-leftover` says `1 EBS volume ... is available` or `2 EBS volumes ... are available`.
      `leftovers-before-build` says `1 instance ... is still in` and `left it`, or
      `2 instances ... are still in` and `left them`.
  - The messages of `aws-quotas`, `gcp-quotas`, and `azure-vcpu-quota` have new words. A long
    sentence of each is now two short sentences or more.

### For a user of the library of strata

- `snapshot::cluster_tiers` gives a `Result`. A call must handle the error, or use `?`. It
  gives `Error::Serialize` for a cluster group whose values have a password that strata
  cannot mask. `Snapshot::from_cluster` gives the same error.
- `error::Error::StaleRecord` has the new field `name: String`. A literal must set it, and a
  pattern with no `..` must name it. The field `cluster` holds the uid.
- `ops::PackBuild::latest` is true for the version that `pack:<name>@latest` records, of the
  versions that the listing keeps. It was true for the highest version. With `--cloud`, the
  ref can record another version. See the first item of the previous list.
- `timestamp` and `render::Format::ALL` are new: see [The Rust library](#the-rust-library).
- `closed_set::unknown::log::Line` and `closed_set::unknown::report::Entry` hold one
  `closed_set::unknown::sighting::Sighting`. It has the fields `strata`, `set`, `value`, and
  `route`. The JSON stays flat. Read `line.sighting.value` where you read `line.value`.
  - The fields `palette`, `status`, and `error_code` are gone from both, and
    `Watch::palette_release` is gone. No code of strata wrote them.
  - `log::FIELDS` has five items. `Sighting::new` is not public, as `Line::new` was not.
- `closed_set::unknown::Hint`, `closed_set::unknown::Line`, and `closed_set::unknown::Report` are
  gone. Each type has one path: `closed_set::unknown::hint::Hint`,
  `closed_set::unknown::log::Line`, and `closed_set::unknown::report::Report`.
- `closed_set::unknown::send::Step` and `closed_set::unknown::send::Choice` are `#[non_exhaustive]`.
  A `match` on either needs a `_` arm.
- `config::state_dir` is not public. The functions `closed_set::unknown::log::path`,
  `closed_set::unknown::hint::path`, and `closed_set::unknown::send::answer_path` give the files.
- `text::code_span` and `text::code_cell` are new. `code_span` writes a text as a code span of
  markdown, with a fence that the text cannot end. It escapes nothing, for a title and a sentence.
  `code_cell` writes the span for a cell of a table, and it also escapes a `|` and a line break.
- `closed_set::unknown::send::post` gives `Result<Vec<usize>>`. The list holds the numbers of the
  entries, from 1, that the endpoint holds back for the hour: the list `waiting` of its answer.
  The list is empty when the endpoint took the whole report. The function gave `Result<()>`.
- `ops::send_unknown_report` gives `Result<ops::Sent>`. It gave `Result<()>`. The new type has the
  fields `marked`, `waiting`, and `skipped`.
  - A line of the log that is not valid does not stop the send now. The function skips it, and it
    never gives `Error::LogInvalid`. The field `skipped` holds the numbers of such lines.
  - The mark of the sent lines counts each line that is not blank, valid or not, as in 0.27.0.
    The send skips a line that is not valid, and the mark still counts it.
  - When the endpoint holds back some values, the function marks the lines before the first line
    of such a value, and stops. It does not mark the other lines. The field `waiting` counts the
    lines that it left.
- **A correction to the section of release 0.27.0.** The module `closed_set::unknown` is new in
  0.27.0, and so are `ops::unknown_report`, `ops::ReportOptions`, and `term::ask`. Release 0.26.0
  has none of them.
  - That section says that `Report` and `report::Entry` "now implement `Deserialize`". They are
    new, and they refuse a field that they do not list. The document `strata-report/1` is new too.
  - It says that `ops::unknown_report` "only reads" the log, that `send::post` "has the third
    argument", and that `ReportOptions` "has the field `all` alone". These words compare with a
    state inside the wave. A program that moves from 0.26.0 has no earlier form of them.

### For a user of the library of strata-preflight

- `world::Engine`, `world::ENGINES`, and `run::RULES_SCHEMA` are not public. No program of
  this repository used them. `world::clouds()` and `world::cloud_list()` give the texts of the
  engines, and the document of `preflight --rules --json` holds its schema id in `schema`.
- A program in a rule can call the new jq filter `semver_numbers`. A rule file that you give
  with `--probes` can use it. It runs in `strata-preflight` only, and not in the `jq` tool.
  - The report writes a `reproduce` line for such a program with a definition of the filter in
    front. So the line runs in the `jq` tool.
- A program in a rule can call the new jq filter `count_of` too. `2 | count_of("key pair")` gives
  `2 key pairs`, `1` gives `1 key pair`, and `0` gives `no key pairs`. It gives the words of
  `render::count_of`. The `reproduce` line of such a program holds a definition of it.
  - A number that is not a whole number of zero or more gives the number and the plural noun.
    `-1 | count_of("CPU")` gives `-1 CPUs`, and `0.5` gives `0.5 CPUs`. A value that is no number
    is an error of the program.
  - So a rule can name a count that Palette gives and that is under 0. The message of
    `vsphere-instance-floor` for `numCPUs` of `-1` is
    `pool cp-pool has -1 CPUs`. The rule gives that message, and no error.
- `report::Assembly` has the new field `cluster_gone: bool`. A literal must set it. `false` gives
  the verdicts of 0.27.0. `true` is for a watch that ended at a cluster that is gone: a verdict
  of `OK` then says so.
- `probe::is_answer` has a second argument. Change `is_answer(status)` to
  `is_answer(status, Reader::Check)`.
- `world::unreadable` is gone. Change `unreadable(status)` to `is_answer(status, Reader::World)`.
- `probe::palette_error_line` is gone. Call
  `strata::model::validation::PaletteRefusal::from_error_body` in its place.
- `catalog::LEDGER` is private. Call `catalog::builtin_ledger()`, which gives a
  `Result<confidence::Ledger>`. The library example of 0.27.0 called
  `Ledger::parse(catalog::LEDGER, ...)`, and a program that copied it must change that call.
- `rule::Fix::owner` is a `rule::Owner`, and no longer a `String`. `Owner::as_str` gives the
  text. A literal with `owner: "operator".into()` becomes `owner: Owner::Operator`. A rule file
  with another owner fails at load: see the item for `fix.owner` above.
- `probe::Ran::Exec` has the fields `first: probe::Invocation`, `also: Option<probe::Invocation>`,
  and `request: Option<probe::Call>`. It had `line`, `answer`, and `also: Option<String>`.
  - `probe::Invocation` is new. It holds the `line` of a command and its `exit: Option<i32>`.
    A literal with `line: l` and `answer: Some("exit 0".into())` becomes
    `first: Invocation::ended(l, 0)`. A literal with `answer: None` becomes
    `first: Invocation::not_run(l)`. The same two calls build the value of `also`.
  - `probe::Ran::answer` gives an `Option<String>` in place of an `Option<&str>`. For two
    commands it holds the exit code of each, such as `exit 0; exit 254`.

## Release 0.27.0: changes that need action

Release 0.27.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **`strata-preflight`: the rule `iam-ten-policies` is now `iam-role-policy-quota`.**
  The old id held a number, and AWS changed the number. The default quota of managed
  policies for a role is 20 now. It was 10.
  - The rule reads the quota of the account from Service Quotas. It fails a role that
    is over that quota. A role with 11 to 20 policies failed the old rule, and passes now.
  - When the rule cannot read the quota, it uses the default 20. The message of a failure
    says so.
  - A script that reads `iam-ten-policies` in a report must read `iam-role-policy-quota`.
    `--rule iam-ten-policies` is a `usage` error with exit `2`, because the id is not in the
    catalog.
  - The entry of the rule in `checks[]` holds both commands in `ran`, with `; ` between them.
    Before, `ran` held the command that lists the policies of the role alone. `answer` is
    still the exit code of that first command.
  - A run of your ledger that names `iam-ten-policies` counts for no rule. Rename it in `rule:`.
- **`strata-preflight`: `iaas-pod-identity` is `FAILED` for a key pair that the region does not
  hold, and for a Pod Identity account. It was `ERROR`.**
  - Palette answers HTTP 500 with the code `AwsKeyPairNotFound` for that key pair, and with the
    code `FeatureNotSupported` for a Pod Identity account. A check read each 5xx as an error. The
    rule now names both codes in the new key `refusal_codes`, so the program reads each 500 as
    the answer of the route.
  - A script that reads the verdict `error` of `iaas-pod-identity` for these faults must read
    `failed`. The rule is a probe, so a `FAILED` result changes the exit code only with
    `--strict`. The `ERROR` result gave exit `2`.
  - A rule file that you give with `--probes` takes `refusal_codes` in a check of kind
    `palette`. A 5xx with a code that the check does not name is still `ERROR`, except a refusal
    of a validate route such as `POST /v1/spectroclusters/{cloud}/validate`.
  - The loader refuses a code in `refusal_codes` that the library of strata does not list as a
    refusal at a 5xx. The library sends a request again after any other 5xx, so a check reads
    such a code only after the retries. The error is `catalog` and names the code.
- **`strata-preflight`: the rule `system-macros-hidden` has no check.**
  - A check reads a 403 of Palette as an error of the key, and never as the result of a rule.
    So the old check could not report the 403 that it named. A run gave `ERROR` and exit `2` for
    a key that cannot read the route.
  - The report shows `not-checked` for the rule now, and the `reproduce` line says what to run
    by hand. A script that reads the verdict `passed` or `error` of `system-macros-hidden` must
    read `not-checked`.
- **`strata-preflight`: the rule `eks-ami-type` is gone.** The validate route of Palette refuses an
  AMI type that EKS does not take, so the rule repeated Palette.
  - `palette-validate` reports the refusal: `UnsupportedAmiType` for `AL2_x86_64`, and
    `IsValidValue` for a type that Palette does not know. It needs the key.
  - `--rule eks-ami-type` is a `usage` error with exit `2`, because the id is not in the catalog.
  - A run with `--offline` does not find an AL2 AMI type now. With `--strict`, such a pool gave
    exit `1`, and now it gives exit `0`.
  - An EKS entity has one passed static check fewer, so its readiness falls. A `--ready` gate can
    fail where it passed.
  - A run of your ledger that names `eks-ami-type` counts for no rule.
- **`strata-preflight --promotion --release` counts only the runs of that release.** A rule with
  `level: preflight` and no run on it is `demote`. The exit code is `1`. Write `release:` in each
  run of your ledger. See [The command line](#the-command-line).
  - `gke-no-release-channel` is `demote` for each release below 4.11. For example,
    `--promotion --release 4.10` gave exit `0` in 0.26.0, and it gives exit `1` now.
  - A run with no `release:` counts for no release.
  - With no `--release`, the result is the same as in 0.26.0.
- **`strata-preflight`: the confidence of a check with `--release` counts only that release.** A
  rule with older runs alone shows `no runs, older runs <n>`. Release 0.26.0 showed the counts of
  those runs.
- **`strata-preflight`: `static-subnets` and `sg-name-collision` are in the `palette` tier.**
  `--tier cloud` does not run them. Give `--tier palette`, or no `--tier`. Both rules need the key
  and `spec.cloudAccountUid`, and no `aws` tool.
- **`strata-preflight`: `aws-quotas`, `gcp-quotas`, and `azure-vcpu-quota` need the key and
  `spec.cloudAccountUid`.** They read the vCPUs of a pool from the instance type route of Palette.
  - A run with no key shows `NOT RUN` for them, and the readiness falls. A `--ready` gate can fail
    where it passed. A run with the tool and no key checked the quota in 0.26.0.
  - A pool whose type the route does not list fails the rule. The sum of the vCPUs comes from the
    `cpu` that the route lists, so it can differ from 0.26.0.
- **`strata-preflight`: `instance-offering` sends `cpuGtEq=0&memoryGtEq=0`.** A small type, such as
  `t3.small`, no longer fails the rule.
- **`strata report` is a new command.** A file or a ref named `report` now names the command when
  it comes first. After another argument, it gives an error with exit `2`. Write
  `strata compare report <B>` for such a ref.
- **This release names the endpoint of the report, so a run in a terminal asks one question.** The
  release sends nothing by itself. You choose the send with the setting `STRATA_REPORT=1` or with a
  yes to the question. See [Send the report by itself](./report.md#send-the-report-by-itself).
  - A run of `strata` asks at its end when it wrote a line to the log. The variable `STRATA_REPORT`
    must not be set, and you must not have answered before.
  - A run asks nothing in three cases. `CI` has a value. Standard input or standard error is not a
    terminal. Or the run has `--quiet` or `STRATA_QUIET`.
  - `STRATA_REPORT=0` stops the question and the send. Strata keeps your answer in the file
    `strata-unknown.answer` of the state folder, and asks one time.
  - `STRATA_REPORT_URL` names another address than the endpoint of the maintainers.
  - A script that runs strata in a terminal must set `STRATA_REPORT=0` to avoid the question.
- **`api`: the message for a 403 with `ProjectUidIsNotEmpty` changed.** It says that the route is of
  the tenant scope. The request named a project, and the key is right. The kind `api` and exit `2`
  stay. A script that reads the text of that message must change.

### For a user of the library of strata

- `render::Renderer` has the new required method `render_report`. It renders
  the values that `strata report` shows, a `closed_set::unknown::Report`. Code
  outside the crate with an `impl Renderer` does not build until it has the
  method. Add `fn render_report(&self, r: &Report) -> Result<String>` to each
  such `impl`. To keep the output of strata, call `render_report` of
  `TerminalRenderer`, `MarkdownRenderer`, or `JsonRenderer`. A program that only
  calls a renderer does not change.
- `error::Error` has the new variant `LogInvalid`, with the fields `path`,
  `line`, and `message`. `ops::unknown_report` gives it for a line of the log of
  the unknown values that is not a line of `strata-unknown/1`. `Error` is not
  `#[non_exhaustive]`, so a `match` on `Error` with no wildcard arm does not
  build. Add a `_` arm, or name `Error::LogInvalid { .. }`. `Error::kind` gives
  `log-invalid` for it, and `Error::to_json` gives the same kind.
- `error::Error` has the new variant `ReportSend`, with the fields `endpoint` and `message`.
  `ops::send_unknown_report` gives it when the endpoint of the report did not take the report.
  The command line prints it as a warning and never as the result of a run. Add a `_` arm, or name
  `Error::ReportSend { .. }`. `Error::kind` gives `report-send` for it, and `Error::to_json` gives
  the same kind. `Error::class` gives `Unknown`.
- `closed_set::unknown::Report` and `closed_set::unknown::report::Entry` now implement
  `Deserialize`, and they refuse a field that they do not list. The JSON Schema of
  `strata-report/1` has `additionalProperties: false` for the report and for an entry. The
  document does not change. `Report::fault` is new: it checks a report that arrives from outside.
- `api::codes::is_refusal_code` is new. It says whether a code is the code of a refusal at a 5xx
  that a retry does not change. `Error::class` gives `Terminal` to a 5xx with `AwsKeyPairNotFound`
  or `FeatureNotSupported`. Release 0.26.0 gave `Transient`, so `api::Retry` sent the request
  again. It sends the request one time now.
- The new module `closed_set::unknown::send` holds the decision and the post of the send.
  `ops::send_unknown_report` posts the report of the unmarked lines, and then marks them. The new
  method `Watching::lines_written` tells how many lines a watch wrote. `term::ask::yes_or_no` asks
  a question. `text::query_value` and `BOOK_URL` are now public.
- `ops::unknown_report` only reads the log. It gives an `ops::UnsentReport`, with the `report` and
  the count `lines` of the lines that it read. `ops::mark_reported` marks those lines as sent, and
  the caller runs it after the report went out. `ops::ReportOptions` has the field `all` alone.
- `closed_set::unknown::send::post` has the third argument `position`: the number of lines of the
  log before the report. It puts the key of the send in the header `Idempotency-Key`, so the
  endpoint counts a second try of the same lines one time. A report holds 20 different values or
  fewer: see `closed_set::unknown::report::MOST_VALUES`. `Report::fault` refuses a count above
  `MOST_COUNT`.
- The old paths of the types of Palette are gone. `strata::cloud` and the nine other modules at
  the root, and `strata::content::layer`, do not build. The compiler gives `E0432` or `E0433` for
  such a path. Use `strata::model::<module>`: see [The Rust library](#the-rust-library) for the
  list. Release 0.26.0 gave no warning for an old module path.
- `ops::RUNNING_STATE`, `ops::ERROR_STATE`, and `ops::DELETED_STATE` are gone, and so are the
  same constants in `model::cluster_state`. The compiler gives `E0425` for them. Use
  `ClusterState::Running.is(text)`, and `ClosedSet::as_str` for the text of a state.
- The `Display` of `Error::Api` for a 403 with the code `ProjectUidIsNotEmpty` changed. It says
  that the route is of the tenant scope and that the request named a project. A program that reads
  the text must change. `Error::kind` and the exit code stay.
- `model::validation::PaletteRefusal::from_error_body` is new in the public API. It was private to
  the crate. It reads the `code` and the `message` of the body of a Palette error. It gives `None`
  when the body is not JSON with a `code` of text or of a number. No existing call changes.

### For a user of the library of strata-preflight

The list [After 0.26.0](#the-rust-library) gives the details.

- `confidence::promotion` has a third argument, `release: Option<&str>`. A call with two
  arguments does not build. Give `None` for the result of 0.26.0.
- `confidence::Ledger::counts_for` counts a run with no release for no release. Release 0.26.0
  counted such a run for each release. The build does not show this change.
- `confidence::Counts` has the new field `older: Vec<String>`, and `confidence::Confidence` has the
  new field `older_runs: u32`. `confidence::PromotionReport` has the new field
  `release: Option<String>`. A struct literal must set each field.
- `confidence::Confidence::text` gives `no runs` for no run. It ends with `older runs <n>` when
  `older_runs` is not `0`. A `report::CheckResult` has a `confidence` for a rule with older runs only.
- `rule::Check::Exec` holds a `rule::ExecCheck`. `Check::Exec { argv, needs, timeout, expr }`
  becomes `Check::Exec(ExecCheck { argv, needs, timeout, palette: None, also: Vec::new(), expr })`
  in a literal and in a pattern. `rule::PaletteRead` is new.
- `probe::Ran::Exec` has the new fields `also: Option<String>` and `request: Option<probe::Call>`.
  A literal must set them, and a pattern with no `..` must name them. `Ran::text` joins the two
  commands with `; `.
- `rule::PaletteCheck` has the new field `refusal_codes: Vec<String>`. A struct literal must set
  it to `Vec::new()`, and a pattern with no `..` must name it.
- `probe::Backend::palette` has a fourth argument, `refusal_codes: &[String]`. An `impl Backend`
  must take it, and a call must give it. A 5xx whose `code` is in the list is a `Response` with
  `ok: false`. So is a refusal of a validate route, such as `POST /v1/spectroclusters/{cloud}/validate`,
  as in 0.26.0. Each other 5xx is an error. For `LiveBackend`, `&[]` gives the result of 0.26.0.
- `FixtureBackend` follows the same rule for an entry of `_responses` with a status that is not
  2xx. An entry with a 401, a 403, or a 429 is an error, as on a live run. An entry with a 5xx
  status is a `Response` only for a check that names its code, or for a refusal of a validate
  route. Release 0.26.0 gave each such entry as a `Response`. A fixture of a custom rule can need
  `refusal_codes` in its check now.
- `catalog::with_probes` and `rule::Catalog::parse_section` give `Error::Catalog` for a
  `refusal_codes` entry that `api::codes::is_refusal_code` does not accept.
- The catalog has no `eks-ami-type`, and `iam-ten-policies` is `iam-role-policy-quota`.
  `Catalog::rule("iam-ten-policies")` gives `None`.

## Release 0.26.0: changes that need action

Release 0.26.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### First: a saved directory of a cluster group can hold a password in clear

- **Save each directory of a cluster group again, and search each repository
  that holds one.** Palette gives the group values with no mask.
  `RawCluster::save_dir` writes `********` over each password in them. The
  values are in `spec.clustersConfig.values` of `cluster.json`.
  - Releases 0.20.0 to 0.25.0 did not mask a password in values with no
    canonical form. An example is a template with no quotes,
    `host: {{ .spectro.var.host }}`. A key that is a list is another example.
  - Releases 0.11.0 to 0.19.x masked no password of the group values.
  - Only a program that calls the library saves such a directory.
    `strata snapshot --raw-dir` refuses a cluster group in each release.
- **Do these steps for each such directory:**
  1. Save the directory again with 0.26.0, or delete it.
  2. If the directory left the host, change each password that it held.
  3. If a repository holds the directory, search its history. This command
     lists each commit and file that holds the document of a cluster group:
     `git grep -c clustersConfig $(git rev-list --all -- '*cluster.json') -- '*cluster.json'`.
  4. Read the values of each file that the command lists. Change each password
     that they hold in clear.
- **`save_dir` can give `serialize` now.** Strata cannot mask some values, for
  example a password in a block scalar beside a key that is a map. Then
  `save_dir` writes no file. Release 0.25.0 saved such values with the password
  in clear. To save such values, put quotes around the template in the values
  of the group.

### For a user of the command line or of a document

- **Strata orders versions as Palette does.** It uses Semantic Versioning 2.0.0
  for two versions that parse. A pre-release is below its version, so
  `1.0.1-rc.1` is below `1.0.1`. Release 0.25.0 put it above. See
  [The order of versions](#the-order-of-versions).
  - `behind` names no pre-release as a newer version of a pin that is not a
    pre-release. So a run that gave exit `1` for such a version alone now gives
    `0`. Add `--pre-release` to name them.
  - `<name>@latest` is the highest version that is not a pre-release.
  - `strata packs` and `strata list` put a pre-release below its version.
  - Two versions are equal when they differ only by a `v`, by a missing `.0`,
    or by build data after `+`. So `1.2` equals `1.2.0`. If a profile has both
    versions, `@latest` gives `profile-name-ambiguous` and exit `2`. Give the
    uid.
  - A version that does not parse is above each version that parses. Examples
    are `1.2.3.4` and `LTS__24.x`. So `@latest` can give `1.2.3.4` in place of
    `2.0.0`, and `behind` does not name `2.0.0` as newer than the pin `1.2.3.4`.
  - A script that sorts versions as text must read `versionMove` of
    `compare --format json`. It is `forward` or `back`, in the document and in
    each entry of `packs[]`.
- **The root of a record changes when its values hold some characters.** The
  canonical text writes `\uXXXX` for each of them. So each hash that covers such
  a character changes: `valuesHash`, `contentHash`, `variablesHash`, and the
  `root`. NUL, a tab, and each other character keep their hashes.
  - The characters are DEL, U+0080 to U+009F, U+2028, U+2029, U+FFFE, and
    U+FFFF.
  - `verify` of an older record that holds such a character shows a change.
  - `compare` of an older record and a new record of one release shows
    `AUTHORED` and "the version was edited in place". It exits `1`.
  - `same-release` of the two gives `NOT THE SAME RELEASE` and exit `1`.
  - Take each such record again with 0.26.0. Take the two records of a pair
    with one release.
  - To find such a record, run this with GNU `grep` in a UTF-8 locale:
    `jq -r '.. | strings' RECORD | grep -c -P '[\x{7f}-\x{9f}\x{2028}\x{2029}\x{fffe}\x{ffff}]'`.
    A number above `0` shows such a character. A record holds no manifest
    text, so also check each manifest where you keep it.
- **A record holds no `packs[].masked`.** Release 0.25.0 and before wrote it
  for a pack whose values hold a mask. `compare`, `verify`, and `same-release`
  give the same paths as before, and no root changes. A script that reads
  `packs[].masked` of a record must read `valuesCanon`: each value that is the
  text `********`. `strata schema snapshot` no longer lists `masked`. A record
  of 0.25.0 still validates. `packs[].masked` of `strata-diff/1` stays.
- **Three refusals have a kind of their own.** Each gave `usage` before:
  - `stale-record`: `compare --repave` of a record `cluster:<c>@pending` that
    holds a profile that the cluster does not run now.
  - `cluster-template-governs`: `compare --repave` of a cluster in a cluster
    template, when the change gives pack values to a profile that the cluster
    runs.
  - `no-cloud-config`: `snapshot --shape` of a cluster whose document names no
    cloud config.

  The exit code `2` and the message stay. A script that reads `error.kind` must
  read the new kinds.
- **Some refusals come before any request.** `compare --repave` and
  `compare --validate` refuse a pair that the refs show to be wrong. `verify`
  gives `usage` or `no-uid` for a record that it cannot check. Before, a run
  with no key gave `missing-credential` for these cases. Now it gives `usage` or
  `no-uid`, with exit `2`.
- **The message of `snapshot-schema` changes.** It names the field that does
  not match, such as `variables[0].name`. It ends with "Take the record again."
  A script that compares the whole message must change.
- **`strata-preflight` decides the color as `strata` does.** An empty
  `NO_COLOR` no longer removes the color. Give `NO_COLOR` a value, such as
  `NO_COLOR=1`, or give `--no-color`.
- **`strata-preflight --probes` checks each program of the file at load.** A
  program that cannot run now gives the kind `catalog` and exit `2`. An example is an `expr` that reads `$item`: it runs over the responses,
  with no item. Another example is a program that nests more than 64 levels.
  - Release 0.25.0 ran a rule that reads `$item` where the check has no item.
    The rule gave `ERROR` or `SKIP`.
  - A POST with `each` and no `body` fails in the same way.
  - `evidence[].kind` must be `run`, `source`, `doc`, or `report`.
- **A `releases` bound must start with a number that parses.** A rule with `>=4.x` now applies to each release, also to `3.9`. A
  release with three numbers follows Semantic Versioning: `1.0.1-g0123456789ab`
  is below `1.0.1`, so it is not in `>=1.0.1`.
- **`strata-preflight --release` refuses a text that is not a version.** An
  example is `4.11.x`. The error kind is `usage`, the exit code is `2`, and the
  command sends no request. Release 0.25.0 read the numbers at the start of the
  text, so `4.11.x` was `4.11`. Give `4.11`.
- **`strata-preflight --records` gives the kind `pattern` for a pattern that
  matches no file or is not valid.** It gave `usage`. The exit code `2` stays.
  The error has the field `pattern`. A script that reads `error.kind` must read
  the new kind.
- **Two rules of `strata-preflight` can find a fault where they found none.**
  `pack-dependency` and `ecr-oci-images` send the body of `palette-validate`.
  The name has the suffix `-preflight`. For `cluster:UID`, the route refused the
  name of the cluster before, and the rules read that as no fault. So
  `--strict` can give exit `1` where it gave `0`.
- **The world of `strata-preflight` holds no `packs[].masked`.** A custom probe that reads `.profiles[].packs[].masked`, and
  a reader of `world.json` of `--out`, must read `valuesCanon`.
- **`strata-preflight cluster:<c>@pending/` gives `usage`.** Strata reads the
  ref as `cluster:<c>@pending`, as `strata` does now. Release 0.25.0 read the
  uid `<c>@pending`.

### For a user of the CI drop-ins

- **`merge-gate.sh` orders the versions as Palette does.** It reads
  `versionMove` of the comparison, and it needs no `sort -V` now.
  - A merge request that moves a pin to a pre-release of the same version, such
    as `1.21.1` to `1.21.1-rc.1`, now fails the gate with `BEHIND`. Add the
    line `Rollback: <record> to <name>@<version>` to a commit, or pin the final
    version.
  - A move from a pre-release to its final version, such as `1.21.1-rc.1` to
    `1.21.1`, passes now. Before, it needed a rollback line.
  - A move from a version that does not parse to one that parses, such as
    `1.2.3.4` to `1.3.0`, fails the gate now.
- **Run `merge-gate.sh` with the strata of the same release.** Strata 0.25.0
  writes no `versionMove`, so the script of 0.26.0 finds no backward pin with
  it. The reusable workflow and the GitLab job install both from one tag.
- **A gate can fail for records of two releases.** The gates are `comment.yml`,
  `merge-gate.yml`, and `promote-gate.yml`. Two records of one release have two
  roots when their values hold a character of the new canonical text, and two
  releases took them. See the change of the root above. Take both records with
  one release.
- **The GitLab job `strata-upstream-save` keeps the report as an artifact.** It
  runs in place of `strata-upstream` when `STRATA_SAVE` names a file. Release
  0.25.0 kept the artifact in `strata-upstream`. A `needs:` entry or a download
  that names the job for the artifact must name `strata-upstream-save`.
- **`install-strata.sh` needs cosign 3 or later to check the signature.** With
  an older cosign on the `PATH`, the installer skips the check. It says so. With `--require-signature`, it stops with exit `2` before any
  download. Install cosign 3 to keep the check. The reusable workflows install
  cosign 3, so they do not change.

### For a user of the library of strata

- `RawCluster::save_dir` writes `********` over each password of the values of
  a cluster group, also in values with no canonical form. It can give
  `Error::Serialize` and write no file. See the first part of this section.
- The types of Palette are in the module `model`. Each old path stays as a
  `pub use` until release 0.27.0. The compiler gives no warning for an old
  path, so change each path now. See [The Rust library](#the-rust-library) for
  the list, such as `strata::cloud` to `strata::model::cloud` and
  `strata::content::layer` to `strata::model::layer`.
- Seven items are no longer public. Use the public function that reaches each
  one:
  - `candidate::pack_snapshot`: `ops::snapshot_for` reads a `pack:` ref.
  - `candidate::warn_preset_options`: `ops::snapshot_from_candidate` and
    `ops::snapshot_from_loaded` give the warning.
  - `ops::app_consumers`: `ops::consumers_with` reads an app profile.
  - `api::codes::REFUSAL_CODES`: `Error::class` applies the codes.
  - `api::Palette::virtual_clusters`, `api::Palette::cluster_search_with_virtual`,
    and `api::SearchedClusters`: `api::Palette::virtual_cluster_search` reads
    the virtual clusters.
- `error::Error` has the variants `StaleRecord`, `ClusterTemplateGoverns`, and
  `NoCloudConfig`. A `match` with no wildcard arm must name them.
  `ops::palette_repave` and `api::Palette::cloud_config` gave `Error::Usage` for
  these cases. A caller that matched `Usage` must match the new variants.
- `Error::SnapshotSchema` has the field `field: String`. It is empty when the
  whole document does not match. A pattern with no `..` must name it.
- The field `state` of `Error::PackUnavailable` is a
  `model::pack_state::PackState`, in place of `String`. `ClosedSet::as_str`
  gives the text. The message and the JSON stay.
- `snapshot::Pack` has no field `masked`. The method `masked_paths()` gives the
  same list.
- `reference::version::compare` follows Semantic Versioning 2.0.0 for two
  versions that parse, as the command line does above. Code that sorts with it
  gets the new order.
- `ops::BehindOptions` has the field `pre_release`. `diff::Diff` and
  `diff::PackDiff` have the field `version_move: Option<diff::VersionMove>`. A
  struct literal must set each new field, or use `..Default::default()`. A
  pattern with no `..` must name it.
- `api::codes::ValidateRoute::refuses_answer` takes the body of the error as
  `&serde_json::Value`, in place of text. Parse the text one time, and give the
  value.
- `ops::ListedProfile::profile_type` is an `Option<Open<ProfileType>>`, in
  place of `Option<String>`. `Open::as_str` gives the text.
- `term::color::Paint::resolve` has a second argument, `term::color::Stream`.
  Give `Stream::Stdout` to get the behavior of 0.25.0.
- `ops::RUNNING_STATE`, `ops::ERROR_STATE`, and `ops::DELETED_STATE` are
  deprecated. They stay until release 0.27.0.
  `ClusterState::Running.is(text)` replaces `text == RUNNING_STATE`.
- `Ref::parse` reads `cluster:<uid>@pending/` as `cluster:<uid>@pending`. It
  reads `tag:+`, and each tag text with no label, as a uid.
- `content::canonical_json` is public. Its text can change in a release, as it
  does in this one. Do not compare it between releases. Compare the hashes of a
  record.
- A serde read of a `Snapshot` moves the error fields of a record of 0.24.0
  into `errors`, as `Snapshot::load` does. Code that moved them itself can
  stop.

### For a user of the library of strata-preflight

- `world::World::to_value` gives a `Result<Value>`, in place of a `Value`. It
  gives `Error::Input` for a world with a `clusterUid` whose `entity`, or whose
  `metadata` of the `entity`, is neither an object nor `null`. Release 0.25.0
  gave the value. `run::run` and `run::watch` give the same error. Release
  0.25.0 ran the checks.
- `fixture::load` gives `Error::Input` for a fixture, a base, or a `_patch` that
  is not a JSON object. It also gives it for the world above. Release 0.25.0
  gave a value in these cases. One case panicked: a base or a `_patch` that is
  not an object, in a file with a key such as `_note`.
- `run::RunInputs` and `run::WatchInputs` have the field `paint: Paint`, in
  place of `color: bool`. `Paint::off()` replaces `false`. `report::render` and
  `report::terminal` take `&Paint`, in place of `bool`.
- `probe::LiveBackend` has private fields. `LiveBackend::new(palette, no_exec)`
  makes it.
- `report::label_for` is gone. `CheckResult::label` gives the word.
- `rule::Tier::name`, `Level::name`, `Severity::name`, and `Status::name` are
  gone. `ClosedSet::as_str` gives the same text. `Tier::ALL` is now the constant
  of the trait. Both need `use strata::closed_set::ClosedSet`. `Tier::parse` is
  `Tier::from_input`.
- `rule::Check::kind` gives a `rule::CheckKind`, in place of text.
  `rule::Evidence::kind` is a `rule::EvidenceKind`, in place of `String`.
- `rule::Check::Palette` holds a `rule::PaletteCheck`. `Check::Palette { .. }`
  becomes `Check::Palette(PaletteCheck { .. })` in a literal and in a pattern.
- `world::CLOUDS` is gone. `world::clouds()` gives the same texts in the same
  order.
- `rule::Catalog::parse_section` compiles each program, and gives `Err` for a
  program that cannot run.
- `rule::release_in_range` orders a release with three numbers by
  `reference::version::compare`. So `1.0.1-g0123456789ab` is not in `>=1.0.1`.
  A bound that does not parse, such as `>=4.x`, is no bound: each release is in
  it. A release that does not parse, such as `4.11.x`, is in each range. Call
  `rule::require_release` first.
- `world::World::with_records` gives each record with no `packs[].masked`. A
  custom rule that reads it must read `valuesCanon`.

## Release 0.25.0: changes that need action

Release 0.25.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, a CI pipeline, or code that uses a library. A change that only adds a
field, a value, an input, or an option is in the sections above.

### For a user of the command line or of a document

- **A cluster record holds its read errors in `source.cluster.errors`.** The
  keys are `updatesPending` and `pendingRepave`, and each value is the HTTP
  error of Palette. The record is `strata-snapshot/1`, and its id stays.
  Releases 0.8.0 to 0.24.0 wrote `updatesPendingError`, and releases 0.19.0 to
  0.24.0 wrote `pendingRepaveError`. Strata reads an older record into `errors`,
  so `compare`, `verify`, and the notes give the same answer. No root changes.
  A script that reads `updatesPendingError` or `pendingRepaveError` must read
  `errors.updatesPending` and `errors.pendingRepave`.
- **`strata-diff/1` and `strata-verify-summary/1` carry the same rename, and
  their ids stay.** `compare --format json` has the errors in `a.cluster.errors`
  and `b.cluster.errors`. `verify --summary --format json` has them in
  `diff.a.cluster.errors` and `diff.b.cluster.errors` of a row of `records[]`.
  Strata only writes these two documents. A script that reads an older field
  there gets no value and no error.
- **Strata does not read a record with a variable that has `name: null`.**
  Palette requires a name. So only a raw directory or a profile export that a
  person made gives such a variable. Strata now gives that variable an empty
  `name`, so its record has another `variablesHash`, `root`, and
  `contentDigest`. `compare`, `verify`, `behind`, `same-release`, and the gates
  stop on an older record with `snapshot-schema` and exit `2`.
  - Take the record again.
  - Do not change `null` to `""` in the file. Its `variablesHash` and `root`
    stay as they are, so they no longer match the variables.
- **A variable of a candidate file needs a `name`, and each field needs its
  type.** `required`, `hidden`, `immutable`, and `isSensitive` are `true` or
  `false`. `options[]` is a list. A field of text is text, a number, or a flag,
  but not a list or a map.
  - Before, strata read a field of another type as its default. Now the file
    gives `candidate-invalid` and exit `2`.
  - The message names the field, such as
    `variables[0].required: invalid type: string "true", expected a boolean`.
  - A YAML `yes` or `no` is text. Write `true` or `false`. See
    [Checks before any request](./candidate-file.md#checks-before-any-request).
- **A number or a flag with no quotes in a text field of a candidate file keeps
  its text.** `defaultValue: 8080` gives the default `8080`.
  Release 0.24.0 gave empty text, and sent no default to Palette. So the record
  of such a candidate has another `variablesHash` and root, and `--create` and
  `--validate` send the default. To get the record of 0.24.0, write
  `defaultValue: ""`. A `null`, a `~`, or no value gives the default of the
  field, as before. In `format` and `inputType`, a number or a flag gives the
  default of the field.
- **A param of a layer of a candidate file must be text.** `installOrder` is the
  one exception: it must be an integer. Another value, such as `replicas: 3`,
  gives `candidate-invalid` and exit `2`. The message names the layer and the
  param. Before, the candidate took any value. Quote the number: `replicas: "3"`.
- **The schemas give the shape of each open field.** A validator that reads
  `strata schema <kind>` now refuses these:
  - a variable with no `name`
  - an `error` with no `kind` or no `message`
  - a segment that is not a key, an index, or an object with a `name`
  - a param that is not text, but for `installOrder`, which is an integer
  - a time that is not RFC 3339, when the validator checks `format`

  One time can be empty text: `recordedAt` of a row of `verify --summary` for a
  file that strata cannot read. Each document that strata writes from Palette
  has this shape. A record of an older release validates, but for a variable
  with `name: null`.
- **`compare --validate` and `behind` ask the route of the profile version for a
  profile that the cluster runs.** The cluster route accepted each move. It
  checks no sent tag for such a profile. Release 0.24.0 sent
  `POST /v1/spectroclusters/{uid}/validate/packs` for these cases. Now strata
  sends `POST /v1/clusterprofiles/{uid}/validate/packs`.
  - `compare --validate` sends it for a profile version that the cluster runs.
  - `behind` sends it for each record of a cluster, one time for each profile
    whose template holds the pin.
  - So `paletteValidation` can hold a refusal where it held `accepts`. The
    errors cover each cluster that runs the version, and the message names them.
    The exit code does not change. See [Ask Palette if it accepts the
    packs](../commands/compare/validate.md) and
    [Palette accepts the move, or refuses it](../commands/behind.md#palette-accepts-the-move-or-refuses-it).

### For a user of the CI drop-ins

- **Each reusable workflow that installs strata checks the signature of
  `SHA256SUMS`.** These are `comment.yml`, `merge-gate.yml`, `preflight.yml`,
  `promote-gate.yml`, `retire-gate.yml`, `upstream.yml`, and `verify.yml`. Each
  one installs `cosign` with the action `sigstore/cosign-installer`. Then it runs
  the `install-strata.sh` of the tag in `strata-version`, with
  `--require-signature`. The installer runs `cosign verify-blob` with the
  identity of the release workflow at that tag. If the signature does not
  verify, the job fails and installs nothing. Release 0.24.0 checked the binary
  against `SHA256SUMS` only.
- **An organization that permits only some actions must permit
  `sigstore/cosign-installer`.** `retire-gate.yml` also runs `actions/checkout`
  now. Release 0.24.0 used no action in that workflow, so permit
  `actions/checkout` too. A self-hosted runner must reach github.com for the
  cosign release, and the trust root of Sigstore. The installer needs `curl`
  and `jq` on the runner. The permissions of the workflows do not change. See
  [The reusable workflows](../install.md#the-reusable-workflows).
- **`strata-version` must be v0.25.0 or later.** A workflow runs the installer of
  that tag with `--require-signature`. The installer of v0.24.0 and before has no
  such option, so the job stops with `unknown option`. This happens when the
  workflow comes from a newer tag or from `main`, and `strata-version` names an
  older release. Give the same tag to both.
- **`install-strata.sh` stops when `cosign` is on the `PATH` and the signature
  does not verify.** It exits `2` and installs nothing. Release 0.24.0 did not
  check the signature. Without `cosign`, the installer installs as before and
  says that it did not check the signature. `--require-signature` makes that an
  error.
- **The GitLab job `strata-preflight` runs `preflight.sh`.** The release carries
  that script from 0.25.0. Set `STRATA_VERSION` to v0.25.0 or later.

### For a user of the library of strata

- `snapshot::ClusterSource` has the field `errors:
  BTreeMap<Open<ClusterRead>, String>` in place of `updates_pending_error:
  Option<String>` and `pending_repave_error: Option<String>`. `ClusterRead` is a
  new enum with the values `UpdatesPending` and `PendingRepave`, and
  `closed_set::Open` keeps a key of a later release. The methods
  `updates_pending_error()` and `pending_repave_error()` give the same text as
  `Option<&str>`. A struct literal must set `errors`, or use
  `..Default::default()`. A pattern with no `..` must name `errors`.
- In release 0.25.0, only `Snapshot::load` moves the fields of an older record
  into `errors`. A program that reads a `Snapshot` or a `ClusterSource` with
  serde itself gets an empty `errors` for such a record. Use `Snapshot::load`.
  Later releases move them in a serde read of a `Snapshot` too.
- `snapshot::Snapshot::variables` and `candidate::Candidate::variables` are
  `Vec<snapshot::Variable>` in place of `Vec<serde_json::Value>`. A read such as
  `v["isSensitive"]` becomes `v.is_sensitive`. A JSON candidate in memory follows
  the rules of the candidate file above.
- `diff::Leaf::segments` is `Vec<diff::Segment>` in place of `Vec<Value>`.
  `Segment::Key(String)`, `Segment::Index(usize)`, and `Segment::Named { name }`
  give the same JSON as before.
- `diff::group_variables` takes `&[Variable]` in place of `&[Value]`.

### For a user of the library of strata-preflight

- The API does not change. `world::World::with_records` gives each record in the
  shape of 0.25.0, so a cluster record has `source.cluster.errors`. A custom rule
  that reads `updatesPendingError` must read `errors.updatesPending`.

## Release 0.24.0: changes that need action

Release 0.24.0 is a minor release, so it can change the API of the library. This
section lists each change that can break a script, a program that reads a
document, or code that uses a library. A change that only adds a field or a
value is in the sections above.

### For a user of the command line or of a document

- **`strata-preflight`: two rules left the catalog.** `gke-pool-multiple-3` and
  `profile-cloud-mismatch` are gone. The validate route of Palette makes these
  two checks, and the rule `palette-validate` shows its answer.
  - `palette-validate` is a probe of the `palette` tier. It needs the key, and
    it changes the exit code only with `--strict`. So a GKE pool with a size
    that is not a multiple of 3 now gives exit `0`. It gave exit `1`. With
    `--offline`, no rule checks the size of the pool.
  - To stop a build for this fault, run the `palette` tier with the key and
    `--strict`.
- **`--rule` refuses an id that is not in the catalog.** The error is `usage`,
  the exit code is `2`, and strata sends no request. The message names the id
  and tells how to list the ids: `strata-preflight --rules`. Before, such an id
  selected no rule, and the run showed `OK: no check ran` with exit `0`. So
  remove `gke-pool-multiple-3` and `profile-cloud-mismatch` from your scripts. An
  id of a rule in the catalog is not an error, also when the rule does not
  apply to the engine.
- **`palette-validate`, for a profile of another cloud type.** Palette refuses
  the body with HTTP `500` and `ClusterProfilesNotSupported`. Strata now reads
  this refusal as the answer of the route, and does not send the request again.
  The verdict is `failed`, with the message of Palette. Before, the verdict was
  `error` and the exit code was `2`. Now the exit code is `0`, or `1` with
  `--strict`.
- **`instance-offering` is in the `palette` tier.** It asks Palette with one
  request. Before, it was in the `cloud` tier and ran the tool of the cloud. A
  run with `--tier cloud` does not run it now. A run with `--no-exec` and the key
  runs it.
- **`ssh-key-pair` applies to `eks` only.** It also runs only for a cluster with
  a dynamic VPC or with no subnet id. On `aws`, the rule `iaas-pod-identity`
  sends the key pair to the property route, which refuses a key pair that the
  region lacks. A script that reads `ssh-key-pair` in the report of an `aws` run
  must read `iaas-pod-identity`.
- **Nine rules send one request for each item.** They are `template-outside`,
  `dedicated-hosts`, `vsphere-compute-resources`, `edge-host-in-use`,
  `edge-host-health`, `edge-host-arch`, `edge-host-resources`, `edge-host-nic`,
  and `edge-agent-version`. Their entries in `checks[]` have `requests[]`, and
  have no `ran` and no `answer` of their own. A program that reads `.ran` of
  these entries must read `.requests[]`. These rules now check each profile,
  pool, or host. Before, they checked the first. So `--strict` can give exit `1`
  where it gave `0`.
- **`preflight cluster:<c>` reads the variables of the cluster.** It sends one
  more request, `GET /v1/spectroclusters/{uid}/variables`.
  - Each profile of the entity has the variables of the cluster. A sensitive
    value has the mask that Palette gives. `entity.json` of `--out` has the
    variables.
  - An error of this request stops the run with exit `2`. An answer that the
    route is not there gives no variables.
  - The key must have permission to read the variables of the cluster.
- **A change file merges `variables` by name.** A variable of the file replaces
  the variable with that name. A new name adds a variable. Before, the list of
  the file replaced the list. A change file cannot remove a variable now.
- **`snapshot --from-candidate --validate`, with a disabled pack.** The import
  validate route refuses the candidate with HTTP `500` and
  `DisabledPacksForbidden`. Strata now reads this as a refusal of Palette. The
  error kind is `palette-refuses`, with the code, in place of `api`. The kind
  names stay, but this case gives another kind. The exit code stays `2`, and
  strata writes no record. A program that reads `error.kind` must read
  `palette-refuses` for this case.
- **`behind` asks Palette about each pin that is behind.** This applies to a run
  with no `--no-impact`. Strata sends one request for each record that pins the
  pack, in the project of the pin. It also reads the document of each cluster
  record.
  - So a run sends more requests and takes more time. The exit code does not
    change.
  - The key must have permission to send `POST .../validate/packs`. If it does
    not, the pin has `paletteValidationError`, and the report shows
    `palette gave no answer`.

### For a user of the library of strata

- **The five old module paths are gone.** Release 0.22 moved five modules and
  kept the old paths. Release 0.24.0 removes the old paths. Use the new path:
  - `strata::color` is now `strata::term::color`.
  - `strata::progress` is now `strata::term::progress`.
  - `strata::layer` is now `strata::content::layer`.
  - `strata::impact` is now `strata::diff::impact`.
  - `strata::version` is now `strata::reference::version`.
- `validation::PaletteRefusal` (also `diff::PaletteRefusal`) has the new field
  `clusters: Vec<String>`. A struct literal must add `clusters: Vec::new()`. A
  pattern with no `..` must add `clusters`.
- `ops::Bump` has the new fields `palette_validation:
  Option<ProfileValidation>` and `palette_validation_error: Option<String>`. A
  struct literal must add both, with `None`. Or use `Bump::of`, which sets both
  to `None`.
- `api::codes::ValidateRoute` has the new variant `ClusterCreate`. A `match`
  with no wildcard arm must add it.
- `ops::profile_validation` now gives `DisabledPacksForbidden` of the import
  validate route in the answer. It gave `Err(Error::Api)`.
- `Error::class()` now gives `Terminal` for an HTTP `5xx` with
  `ClusterProfilesNotSupported`. It gave `Transient`.

### For a user of the library of strata-preflight

- `jq::Jq::run`, `jq::Jq::first`, and `jq::Jq::render` have a fourth argument,
  `item: Option<&Value>`. It is the value of `$item`, for a check with `each`.
  Give `None` to get the behavior of 0.23.0. With `None`, a program that reads
  `$item` does not compile.
- `rule::Check::Palette` has the new field `each: Option<String>`. A struct
  literal must add `each: None`. A pattern with no `..` must add `each`.
- `probe::Outcome` has the field `ran: probe::Ran`, in place of `ran:
  Option<String>` and `answer: Option<String>`. `Ran::Nothing` is a check that
  ran no call. `Ran::Exec` has the command and its answer. `Ran::Request` has
  one `probe::Call`, and `Ran::Requests` has one for each item of `each`. A
  struct literal and each read of `ran` or `answer` must change.
- `report::CheckResult` has the new field `requests: Vec<Call>`. A struct
  literal must add `requests: vec![]`. A pattern with no `..` must add the
  field.
- `world::World::from_cluster` sends one more request, for the variables of the
  cluster. A `PaletteApi` of a test that counts the requests sees it.
