# Write the code

These rules apply to each change to the Rust code. A reviewer refuses a change
that breaks one. [Build and test](./build-test.md#where-the-code-goes) tells
where each module goes. The Go code of the observer follows
[its own rules](#the-go-of-the-observer).

## The layers

- `main.rs` and `cli/` parse the arguments, print, and give the exit code. They
  hold no rule and build no error kind for a decision of a command. Put that
  decision in `ops/`.
- `ops/` holds the work of each command. It is generic over `A: PaletteApi`,
  and it takes the connection as `connect: impl FnOnce() -> Result<Palette<A>>`,
  so that a ref to a file never connects.
- `api/` is the only code that talks to Palette. A new request is a method of
  `Palette<A>` in `api/palette/`. Escape each path segment with
  `query_value`. A pure change of a document, such as a mask, goes in its own
  module of `api/` and has unit tests. The methods of `Palette` fetch, and do
  not rewrite.
- `render/` prints through the `Renderer` trait. A line that two renderers show
  is one function in a shared module of `render/`: the module of its command,
  such as `render/verify.rs`, or `render/mod.rs`. Do not write that line again in
  `cli/`.
- A type that two modules share goes in a module of its own. It does not go in
  the module of one of its users. Re-export it where the public path must not
  change.
- The kind of the shared module says where it goes. A type of Palette goes in
  `model/`. A read of Palette goes in `api/`. A helper of the whole crate, such
  as `json` or `text`, stays at the crate root. `tests/crate_root.rs` lists the
  modules of the root. A new module of the root needs a line there, with its kind.

## The size of a module

- A module does one thing. When a module file has more than about 800 lines,
  divide it: `mod.rs` and one file for each part. A file that
  holds only tests can be longer.
- Move a file with `git mv`, so that `git log --follow` keeps its history. Move
  the file whole in one pull request, and divide it in the next. The squash of
  one pull request that does both loses the history.
- To divide a file in the same pull request, leave it as `name.rs` and put the
  new files in `name/`, such as `packs.rs` and `packs/tests.rs`. The file keeps its
  path and its history. A later pull request can move it to `name/mod.rs` whole.
- Put the unit tests of a module in `tests.rs` in its directory when they make the
  module file too long.
- When a public module moves under a new parent, keep a `pub use` at the old
  path for one minor release.
- `cargo test -p xtask` checks the limit of 800 lines for each module file of
  `src/`, `xtask/src/`, `crates/strata-preflight/src/`, `crates/strata-tui/src/`, `fuzz/src/`,
  `crates/strata-report-endpoint/src/`, and
  `benches/src/`. It checks the limit of 80 lines for each function of the seven. It also
  checks the limit of 800 lines for each file of Go and of JavaScript of `observer/`: see
  [The Go of the observer](#the-go-of-the-observer).
- The check parses each file, so it counts a function with any head, such as `async fn`.
  Code under `#[cfg(test)]` is out of the count, and the code after it is in. A file named
  `tests.rs` holds only tests, so it has no limit.

## Visibility

- `pub` is the library API. Give it only to what `examples/library`,
  `examples/library-preflight`, the tests, or another crate use.
- Use `pub(crate)` or `pub(super)` for each other item. Do not re-export a
  helper from `mod.rs` to make a call shorter.
- One entry point for one operation. A flag is an argument or a field of an
  options struct, not a second public function.

## Types and data

- Make a value that can be wrong impossible to write. Use an enum for a closed
  set of values, not a `String` or a `&'static str`. Use a struct with named
  fields, not a tuple of four values.
- Give each closed set its `ALL` and its `as_str` with `impl_closed_set!`, from one table.
  Do not write a list of the values or a `match` of their texts by hand. The test
  `tests/closed_set.rs` makes sure that each text is the one that serde writes.
  `crates/strata-preflight/` uses the same macro, `strata::impl_closed_set`.
  `crates/strata-preflight/tests/closed_set.rs` makes the same check there, with the same checks from
  `tests/common/closed_set.rs`.
- An enum that no document holds, such as a segment of a route or a layer, has no serde. Give
  it `ALL`, `as_str`, and `from_text` with `impl_texts!`, from one table. Do not write a
  `match` of its texts by hand, once to read them and once to write them.
  `crates/strata-tui/` uses the same macro, `strata::impl_texts`.
- Do not store a field that comes from another field. Calculate it with a
  method.
- Palette documents stay `serde_json::Value`. Read them with the helpers of
  `src/json.rs`. They are `text`, `str_at`, `text_or`, `opt_text`, `opt_str`,
  `arr`, `strings`, `text_map`, `items`, `take_items`, `take_array`,
  `first_nonempty`, `flag`, `opt_flag`, `opt_set`, `object_at`, `value_at`,
  `value_or_null`, and `value_or_empty_object`. The file also has `set_at`, for
  a write, and `is_zero`, for `skip_serializing_if` on a count. A test makes
  sure that this rule names each function of the file. It reads each head,
  such as `pub(super) fn` or `const fn`, and fails on a line with `fn` that it
  cannot read.
- Do not write a pointer read of text, of an array, of an object, of a flag, or
  of a value in a module. The rule holds for `crates/strata-preflight/` and `crates/strata-knurl/` too.
  `text`, `str_at`, `text_or`, `opt_text`, `opt_str`, `arr`, `strings`,
  `text_map`, `flag`, `opt_flag`, `value_at`, `value_or_null`, and
  `value_or_empty_object` are public for them. `set_at` is public too, for the
  write below. Make another helper public when a package outside this crate
  needs it, not before.
- Write a field with `set_at`. The index of `serde_json` panics for a value that
  is not an object. `set_at` makes an object of that value. When the value must
  stay, check it first. An entity whose `metadata` is a number is an error, and
  the name must not replace it. A `json!` object that the function builds itself
  is an object, so it can take the index.
- The records of strata are typed structs. Give each one
  `#[serde(rename_all = "camelCase")]`, `skip_serializing_if` for an empty
  field, `#[serde(default)]` for a field that an older record does not have,
  and `JsonSchema`.
- Do not put a field of strata into a document of Palette to carry it to
  another function. Return a struct that holds both.
- A version order follows Semantic Versioning 2.0.0 where the version parses, as
  Palette orders versions. `src/reference/version.rs` is the one module that
  parses a version and orders versions. Use `version::compare`, `version::pick`,
  `version::numbers`, and `version::is_pre_release`. `xtask/` and
  `strata-preflight` use them too. Do not write a second parse.
- A string that does not parse reads as its first three numbers, as Palette
  reads it. `version::has_three_numbers` finds them. Where Palette gives no
  order or reads no version, `version::compare` follows the order of the crate
  `versions` 8.0.1. A string with no number at its start and no three numbers,
  such as `LTS__24.x`, is below each version. The natural order of the text
  orders such strings.
- `tests/version_order.rs` compares the order with the crate, row by row. A row
  where strata keeps a rule of Palette names the rule. Add a row for each new
  form. The crate is a dev-dependency only, and its version is pinned.
- The same file also makes a probe of strings with each form, and compares the
  two orders on each pair. Each difference needs a rule that names it, and the
  test holds the count of differences for each rule. Add each new form to the
  probe.
- No script uses `sort -V` for a version. A script reads the direction of a
  move from strata, such as `versionMove` in `strata-diff/1`.
- Two orders of a version live outside strata, and each has a test against
  `version::compare`. Add no other exception.
  - `oldest_first` in `examples/fetch-examples.sh`. The script runs offline, so it
    cannot ask strata. It keeps only a version of plain numbers and orders it by
    the numbers. The test `the_examples_fetch_orders_plain_versions_as_strata_does`
    fails when this order differs from `version::compare`.
  - `versionCmp` in `observer/internal/web/assets/sort.js`, the sort of a column of
    versions on the page of the observer. A column holds the versions of many
    packs, and no answer of strata orders them. The file
    `observer/internal/web/testdata/versions.json` holds a case for each form.
    `the_cases_of_the_version_sort_of_the_observer_page_are_in_the_order_of_strata`
    sorts them with `version::compare`, and
    `TestTheVersionSortOfThePageGivesTheOrderOfStrata` with `versionCmp`. The test
    of the page also compares each pair of cases. Add a case for each new form.
- Give each limit, code, and fixed text of Palette a named `const`, in one
  place. Its comment says what Palette does. It does not cite the code of
  Palette: see [rule 7](./documentation.md#rules).

## Errors

- Use one error type, `crate::error::Error`, with `Result<T>`. A new variant
  has a `kind()`, a `to_json()`, a `class()`, and a sample in the tests of
  `error/`. The build of the tests fails until the list of samples holds one of
  the new variant. A test fails until its kind is a row of the table in
  `errors.md`.
- Do not use `unwrap` or `expect`. The lints `clippy::unwrap_used` and
  `clippy::expect_used` refuse them in strata, strata-preflight, strata-tui, and
  strata-report-endpoint, so `just lint` fails. When a call cannot fail, put
  `#[expect(clippy::expect_used, reason = "...")]` on the function and give the
  reason.
- A test can use `unwrap` and `expect`, because a panic fails the test.
  `clippy.toml` lets each test function use them. The root of each test crate
  lets its helpers use them. The tools of the development (xtask, fuzz, and
  benches) do not refuse them: a panic stops the tool and shows its message.
- Do not use a slice index that can panic on input from a user or from Palette.
  Slice text at a `char` boundary only.
- Do not discard an error. `unwrap_or_default()`, `.ok()`, and `let _ =` are
  correct only when the empty value is the correct answer. A comment says why.
  An error must never become an empty value that strata records or hashes.
- A wrong use of the flags or the refs is `Error::Usage`. When the refs and the
  flags show it, `ops/` refuses it before the first request. Strata reads
  a record file first, because a read of a file is no request.
- A fault that only an answer shows is `Usage` too, when the person must change
  the command. Two refs that name two clusters are such a fault.
- A refusal that a record or an answer of Palette causes, and not the command,
  has an error kind of its own, such as `StaleRecord`. Do not give it `Usage`.
  Add the kind to `errors.md` and to `compatibility.md`.
- Check what a ref or a record shows before `connect`. A record that strata
  cannot use then gives its own error, and not `missing-credential`.

## Ownership

- Borrow. Take `&str`, `&[T]`, and `&Value`, not `String`, `Vec<T>`, or
  `&&Value`. Do not clone a document to read it.
- Use the `entry` API, not `contains_key` and then `insert`.
- Use a `BTreeSet` or a `BTreeMap` for a test of membership in a loop. The
  `BTree` types keep the output order stable.
- strata runs on one thread. Do not add a thread, a lock, or `async` without a
  measured need. strata-tui runs the reads of Palette on one thread of its own. So the UI
  draws and reads the keys while a read waits for the network.
- A user of the library can share a value between threads. So a cache in a
  public type that is `Sync` goes behind a `Mutex`, not a `RefCell`. An example
  is the cache of the schemas of the packs in `Palette`. Its `entry` holds the
  lock during the read of a schema. That read does not use the cache, so the
  lock cannot deadlock, and two threads read a schema one time.

## Functions and repetition

- A function does one thing. Divide a function that has more than about 80
  lines, or has branches that build the same document. Write one function for
  each branch and one function for the shared part.
- Write a rule once. When two commands parse the same answer, or two functions
  sort and filter the same list, make one function and call it from both.
- Do not write a closure twice in one function under one name.

### The check of the copies

`just copies` lists each copy that the lines of a change add. The fix session
and the verify of a pull request run the same command, so they find the same
copies.

```bash
just copies              # the lines of origin/main...HEAD
just copies BASE HEAD    # the lines of BASE...HEAD, in the tree of HEAD
```

The command reads the tree of `HEAD` and the lines that `git diff BASE...HEAD`
adds to the Rust files and the Go files. A package tree is the directory of a
`Cargo.toml` or of a `go.mod`. In each tree, the command reads these values:

- The serde name of each variant of a Rust enum.
- The texts of the table of `impl_closed_set!` and of `impl_texts!`.
- The texts of a `match` that gives a text for each variant, such as `Error::kind`
  or the `fmt` of a `Display`.
- The strings of a `const` array, also in a table of tuples.
- Each Go const of a named string type, and the texts of the rows of a Go map
  table, such as `eventKinds`.
- Each string const of Rust and of Go.
- Each route: a text that starts with `ROUTE_PREFIX` of `strata::api`, `/v1/`.
  A method and a space can come before it, as in `DELETE /v1/...`.
- Each `char` const and each const array of `char` of Rust: a set of characters,
  such as the line breaks of a parser.

The check reads a word of capital letters as the method of a route, so it keeps
no list of the methods. `strata::api::Method` holds only the methods that strata
sends. The live scripts also send `PUT`, `PATCH`, and `DELETE`, and their tests
name these requests.

A finding is one of these:

1. A string literal on an added line holds a value that its file can name. A
   value with a mark, a capital letter, or a digit, such as `read-error`, counts
   at each place of the literal. A value of plain words, such as `drift` or
   `no answer`, counts only when it is the whole literal. A plain word also
   counts beside one more value that is no plain word, as in
   `"drift DriftFound "`.
2. A route on an added line is also on another line of its tree. A route of a
   test is a copy only of a route of the code, or of a helper that the tests
   share.
3. A const that the change adds has the value of another declaration or of a
   literal of its tree. Each string of a `const` array is such a const.
4. A function that the change adds has the same body as another function of its
   tree, apart from the names of its arguments. A method of Go, a function of a
   trait impl, and a body of fewer than 6 tokens are out. An interface or a
   trait asks for such a function in each type, and a short body, such as
   `{ self.0 }`, is in too many functions. The body
   `format!("{PROJECT_PREFIX}{project}/{reference}")` of `reference::in_project`
   is out too: it has 3 tokens. The check reads the text of a format as one token,
   so a body with the same text in another form is no copy. The tests cannot
   name that `pub(crate)` function, so they call `in_project` of
   `tests/common/mod.rs`, their one copy.
5. A set of characters that the change adds is a copy of another set of its tree.
   The two sets hold the same characters, or they both hold a character that is
   not ASCII, such as the byte order mark. A character literal that is not ASCII
   on an added line is a copy of each set that holds it. An ASCII character, such
   as `:`, is in the sets of many rules, so it alone makes no copy.

A finding of the kinds 3, 4, and 5 is a copy also when neither of the two can
name the other. Two private items of two modules are such a copy. Move the
value, the body, or the set to one place that both can name.

The route helpers of the tests, `tests/common/palette.rs`, name each route of
Palette again on purpose. A test reads no route from the code under test, so
that it sees a change of the route. So a const of a route in that file is no
copy of a const of the code that the tests cannot name. An example is a private
const of `src/api/`. A const of that file that holds no route stays a copy. So does a
const of a route that the tests can name, and a const of another file of the
tests.

A route is a copy only of the same route, in each kind. So `/v1/packs/{uid}` is
no copy of `/v1/packs`, and a route of the observer is no copy of a route of
Palette with the same start.

A literal of the kind 1 is a copy only of a value that its file can name:

- A private Rust item reaches its module and the children of its module. A
  `pub(crate)` item reaches its crate, and a `pub` item reaches its package.
- The integration tests in `tests/`, the examples in `examples/`, and the
  benchmarks in `benches/` are crates of their own. So is a binary:
  `src/main.rs` and the modules that it declares, such as `src/cli/`, or a file
  of `src/bin/`. Such a crate reaches only a `pub` item of the library, and its
  own item reaches only its crate.
- The table of `impl_closed_set!` and the texts of a function of a trait impl,
  such as `fmt` of `Display`, reach where their type reaches. A file that names
  the type can call the trait. When the file does not declare the type, they
  reach the package.
- A Go name with a small letter reaches its package. A Go name with a capital
  letter reaches each package of its module that its own package does not
  import.
- A Go test file reaches the tests of its package, and a value of test code
  reaches only test code.

A value that strata defines has one owner. A value of the world outside strata
is no copy, also when a value of strata has the same text. Such a value is a
part of a URL or of a host name, or the name of a program, such as `bash`. It
can also be a word of a sentence, or a key of a document of Palette. The check
knows five kinds of them, and they are no findings:

- A dot between two characters of a word is a part of the word, as in a host
  name or a file name. So `k8s` is no value of `registry.k8s.io`. A dot at an
  end of a value is a part of the value, and it joins no word. So `.json` is a
  value of `record-0.json`, and `.spectro.macro.` of `{{.spectro.macro.region}}`.
- A scheme of a URL, such as `https://`, counts only as the whole literal.
- The program that a call starts is in a place of the class `program`. So `bash`
  of `Command::new("bash")` is no copy of `Implementation::Bash`.
- The language of a fenced block is in a place of the class `language`. So
  `bash` of `code_blocks(text, "bash")` is no copy of `Implementation::Bash`.
- A string of a `const` array that names a file or a folder of the repository
  owns no value. The path is from the root of the repository. The repository
  owns the path, and the list only names it. So the folder `src` of a scan of
  the tracked files is no copy of `LEAVE_OUT_SCAN`. The file
  `xtask/facts/limits.yaml` of `repo_yaml` is no copy of `SWEPT_DIRECTORIES`.

A string const of a path owns the path, as `BOOK_FOLDER` owns `docs/src`. So a
literal of that path is a copy of the const. A list names such a path with the
const, as `LEAVE_OUT_SCAN` names `BOOK_FOLDER`. When the change adds a path to a
list, the check compares the path only with such a const.

A list of the words of a sentence, such as the words that a page must not use,
holds no value of strata. The check cannot tell such a word from a value. So it
lists a literal with the same text in the reach of the list, such as a command in
a match arm. When the change adds the list, it lists each such literal of the
tree. Name each such finding as a word of a sentence in the body of the pull
request. A list that is private to a module of its own reaches no literal of
another module.

The check cannot find the other values of the world outside strata, so it lists
them. An example is the name of a program that a test gives to a helper, such
as `command` of the stage of `tests/live_scripts.rs`. Name each one with its
reason in the body of the pull request. The verify and the lead accept such a
finding by this rule.

A `const` array that lists keys of a document of Palette holds such values, such
as `cloud` of `K8S_REPAVE_KEYS` of the stand-in. Each string of the array is a
const. So the check lists such a key when a value of strata has
its text, such as `Kind::Cloud`.

The class of a place tells what the literal does there, such as `compare`,
`call:HoldsAll`, or `row:want`. The command lists the places of these classes
apart, and they are no findings:

- `json`: a JSON or a JS input of a test, or a key of a map literal of a test.
  The index of a value in a test is a key too, such as `"profiles"` of
  `manifests["profiles"]`, because it reads a key of a document. A key of an
  object of a `json!` call is a key of a document in each code, also in code
  that is no test. An example is the key `message` of a reason that the
  stand-in writes in its answer to `validate/repave`. The call can be an
  argument, such as `&json!(...)`, or the last expression of a function, and
  it can span lines. Each object in the call has such keys, also an object in
  an array, and each value keeps the class of its place.
- `rules`: a YAML file of rules of a test.
- `script`: a shell script of a test, such as a stand-in for a command.
- `case`: the name of a case, an argument of `t.Run`, or a field `name` of a
  row.
- `label`: the label of a failure: an argument of `t.Errorf` or of `panic!`, the
  message of `assert!`, or the argument `where` of a check.
- `tag`: the tag of a field of a Go struct.
- `word`: a word of a sentence, such as an argument for a parameter `noun` or
  `nouns` of `count_of`. A field or an element of a row named `phrase` is one
  too.
- `program`: the program that a call starts. It is the first argument of
  `Command::new` of Rust, and of `exec.Command` or `exec.LookPath` of Go. It is
  the second argument of `exec.CommandContext`, after the context.
- `language`: the language of a fenced code block. It is the argument for a
  parameter `lang`, as of `code_blocks` and `block_with` of the tests.
- `release`: a text of a closed set that a release wrote, in the list of a
  test of the closed sets. It is an argument for a parameter `released`, such
  as `forward` of `set::<VersionMove>(&["forward", "back"])` of
  `tests/closed_set.rs`. The list is a copy of each text on purpose: the test
  fails when a release renames or removes a value. The same text in another
  row is a copy.

The class of an argument for a parameter, such as `where`, `noun`, `lang`, or
`released`, comes from the functions of its package tree. A file that includes
a file of another tree with `#[path]` calls the functions of that file too. So
the texts of the calls of `set` of `tests/common/closed_set.rs` in the tests of
`strata-preflight` have the class `release`. The generic arguments of a call,
such as `::<VersionMove>`, do not change the name of the call.

Each line of a finding names the file, the line, the class, the literal, and
each declaration that holds the value. Replace the copy with that declaration.
The command exits 1 when it lists a finding, and 0 when it lists none.

A file that the command reads and whose name is not UTF-8 stops it with exit 2,
as it stops `just comment-words`. The message names the file, and the command
skips another such name. A table whose
visibility does not parse, such as `impl_texts!(pub(in 3) ...)`, also stops it
with exit 2, because the compiler refuses such a table.

## Comments

The comments follow the conventions of the Rust standard library, in
ASD-STE100.

- The first paragraph of a doc comment says what the item does. Its first
  sentence is the summary. Rustdoc shows the paragraph in the index of the
  module, so it has 200 characters or fewer: `too_long_first_doc_paragraph`
  fails on a longer one. Put the details in the next paragraph.
- Name each argument whose role its name and type do not show. Write it in the
  prose and in backticks: "`fetched_at` is the time that the record states, in
  RFC 3339". Do not write a list of each argument.
- A public function that returns `Result` has a `# Errors` section: the error
  kinds that it gives, and when.
- A function that can panic has a `# Panics` section. A panic on input from a
  user or from Palette is a bug: see [Errors](#errors).
- A main entry point of the library has an `# Examples` section. The example
  runs as a test. `ops::snapshot_for`, `ops::compare`, `ops::verify`,
  `ops::snapshot_from_candidate`, and `candidate::resolve` have one.
- `Cargo.toml` of `strata`, of `strata-preflight`, and of `strata-tui` turns on four lints of
  clippy: `missing_errors_doc`, `missing_panics_doc`,
  `too_long_first_doc_paragraph`, and `doc_markdown`. They enforce the four
  rules above, so `just lint` fails on a comment that breaks one. Do not add an
  `allow` for them. Put a code item in backticks. Put a name that is no code
  item, such as `OpenTofu`, in `doc-valid-idents` of `clippy.toml`.
- Link each type, function, and module that a comment names, as
  `` [`Snapshot`] ``. `just lint` refuses a broken link, also in the comment of
  a private item.
- Write a code span on one line. Rustdoc reads a code span that breaks over a
  line as two halves. Then a placeholder such as `<status>` is an HTML tag, and
  `just lint` fails.
- An inline comment says why, not what. Write one above an algorithm, with its
  steps or the rule that it keeps. Write one at a constant, a fact of Palette,
  or a workaround. Do not write a comment that says again what the code says.
- Do not keep code in a comment. Git keeps the history.

## Tests

- Each bug fix has a test that fails without the fix.
- Each panic that input can cause has a case in `tests/fuzz.rs` or a unit test.
  A panic that a fuzz target finds also keeps its input in the `crashes`
  directory of that target: see [The fuzzing](./build-test.md#the-fuzzing).
- Each parser of text from a user or from Palette has a fuzz target in `fuzz/`.
- A target of `fuzz/` keeps its own statement of each rule that it checks, on purpose. It calls
  only the public API, and it checks each answer against a second statement of the rule. A
  fault of the rule then cannot hide in the check too. So `no_tag` of `fuzz/src/mask.rs` states
  `untagged` of `src/api/mask.rs` again, and `mask_by_key` states `mask_password_keys`
  again. A read that two checks of one target share is one helper of the target, such as
  `tagged_documents` of `fuzz/src/mask.rs`.
- The message of an assert in a test of a mask names the sample and the key, and not the masked
  text. The message of an assert that checks another text for a secret names the field or the
  sample, and not the text: see [CodeQL](./build-test.md#codeql).
- Put a helper that two test files use in `tests/common/mod.rs`. Compare
  against the `const` of the crate, not against a copy of its text. A test that
  pins the text of a schema id on purpose can stay, with a comment that says so.
- A const names a page of the book from `BOOK_FOLDER`, `docs/src/`, such as `CODE_PAGE`.
  A page that one test file reads has its const in that file. A page that two test files
  read has its const in `tests/common/mod.rs`, such as `INSTALL_PAGE`. A page that another
  package also reads has its const in `tests/common/pages.rs`, such as `LIVE_RUNS_PAGE`.
  Such a package is `xtask`, the unit tests of strata, `strata-fuzz`, or the tests of
  `strata-report-endpoint`. Each one includes that file, and reads no page as text.
- `each_page_of_the_book_that_a_test_names_is_a_const` of `tests/docs.rs` makes sure that each
  page that a file of `tests/` names is the text of a const.
- `book_file` of `tests/common/pages.rs` gives the path of a page from the root of the
  repository. `repo_file`, `page_section`, and a list of the files of the repository read
  that path. Do not write the page again in that form.
- `OUTPUT_FOLDER` of `tests/common/pages.rs` names the folder of the outputs of the book, from
  the root of the repository. `output_file` of the same file gives the path of one output, such
  as `docs/src/output/list.txt` for `list`. The tests, `xtask`, and `strata-fuzz` read the folder
  and each output from the two. They do not write the folder again.
- A test of another package uses a helper of `tests/common/` with `#[path]`. It does not copy the
  helper. Put such a helper in a file of its own, not in `mod.rs`, which only the root package
  uses. `answer.rs`, `answer_tags.rs`, `closed_set.rs`, `code_block.rs`, `code_name.rs`, `code_span.rs`,
  `download.rs`, `git.rs`, `pages.rs`, `palette.rs`, `process.rs`, `route.rs`, `sentences.rs`,
  `server.rs`, `table.rs`, `toml.rs`, `variants.rs`, and `walk.rs` have such users. A file that uses some of the helpers allows `dead_code` on the include.
- `name_char` of `tests/common/code_name.rs` tells a character of a name of code: a letter, a
  digit, or `_`. The tests and the check of the copies in `xtask` read a name with it, and
  `word_char` of the check adds `-`. Three rules differ on purpose. GitHub reads a mention after a
  letter or a digit of ASCII only, so `answer_tags.rs` tests ASCII. A key of a Kubernetes Secret
  can also hold `.` and `-`, so `is_secret_key` of `tests/ci_scripts.rs` keeps its own rule. Bash
  reads a letter or a digit of ASCII only in the name of a variable, so `shell_name_char` of
  `tests/ci_scripts.rs` keeps its own rule too.
- A file of `tests/common/` that `xtask` includes cannot name an item of `xtask`, because the
  tests of strata include it too. So `marks_of` of `sentences.rs` keeps its own text of the
  extensions `rs` and `go`. A test of `xtask` compares each one with `Lang`.
- A test that needs one value of each variant of an enum makes its list with `one_of_each!` of
  `tests/common/variants.rs`. Do not write the list with `vec!`. The build then fails on a new
  variant until the list holds a value of it. The tests of `error/` and of
  `xtask/src/tenant/edit.rs` use the macro. So does the test of `Check` in
  `crates/strata-preflight/tests/closed_set.rs`, which also reads a text of each check.
- A test or a check that reads a markdown table, of the book or of an output, uses
  `tests/common/table.rs`. `table_rows` gives the rows of a table, and `first_cells` gives its
  first column. `cells` gives the cells of one row, and keeps a `\|` in its cell. Do not split a
  row by hand.
- A test or a check that reads the code spans of a text uses `tests/common/code_span.rs`.
  `code_spans` gives the text of each code span, and `without_code` gives the text outside them.
  Do not split a text at its backticks by hand.
- A test that reads the fenced code blocks of a text uses `tests/common/code_block.rs`.
  `code_blocks` gives the blocks of one language, and `outside_code_blocks` gives the lines
  outside each block. Both files read the markdown as GitHub reads it. So a test reads each
  fence that `text::code_span` and `text::code_block` write.
- A test that reads a section of a page uses `page_section` of `tests/common/mod.rs`. For a
  text, it uses `section` of `tests/common/code_block.rs`, or `heading_section` when the text can
  have no such section. A section ends at the next heading of its level or of a higher level,
  outside a code block. `headings` of the same file gives the headings of one level, outside a
  code block. The tests of `strata-report-endpoint` and the checks of `xtask` include the file
  with `#[path]`. Do not cut a section or read a heading by hand.
- A test that reads a part with no heading does not cut the text by hand.
  `blocks_of` of `tests/docs.rs` gives each paragraph and each list item of a page, and
  `code_blocks` gives a fenced block. A test parses a YAML file of the repository with `repo_yaml`
  of `tests/common/mod.rs`, and another YAML text with `serde_yaml`.
- `item_with_id` finds the item of a list by its `id`. `tests/docs.rs` has one for a YAML
  document of the repository. `crates/strata-preflight/tests/cli.rs` has one for a JSON output of
  the binary. The two read two types of value in two packages, so each package keeps its own.
- A test serves the route that Palette serves, from a helper of `tests/common/palette.rs`. It
  does not build the route with a function of `strata::api`. `tests/routes.rs` makes sure that
  the two give the same route.
- A route helper of `tests/common/palette.rs` for a part of an object builds on the route of the
  object, as `variables_route` builds on `profile_route`. One function writes each end that two
  objects share, as `resolved_values_of` writes `packs/resolvedValues`. `audits_route` writes the
  query of the audit log, with the time as an option.
- A test of a live script names the file of a route with `Stage::route_key` of the helper of the
  route. `Stage::sent_key` names the file of a request that the script sent. A stand-in script of
  such a test gets the key or the route from the helper too. A test writes a route or a key as
  text only when no helper gives it.
- A route of Palette that only a live script sends has its owner in `tests/common/palette.rs` too.
  Examples are `PROFILES`, the create of a profile, and `registry_route`. The script is the code
  under test, as `src/api/` is for strata. So `registry_base` of `palette-curl.sh` writes the route
  of a registry for the scripts, and `registry_route` writes it again for the tests, on purpose.
  The test of `api.sh registry-path` holds the two equal, and a test of a script sees a change of a
  route. A route of the observer, and a route that a test makes up, such as `/v1/x/found`, stay text.
- The stand-in of `xtask/` takes each route that a helper of `tests/common/palette.rs` gives from
  that helper. `file_name` of `xtask/src/palette.rs` changes a route into the name of its file. The
  server reads the file of a request with it, and the tenant writes the file of a route with it,
  through `file_route` of `xtask/src/tenant/routes.rs`. So a route with an escape or a time has one
  file. `route_path` gives the path of a route with no query, for the server and for a const of the
  stand-in. The stand-in writes a route as text only when no helper gives it, such as
  `v1/spectroclusters`, the path of each cluster.
- A list of documents of the tests of the contract holds the route of each document, from its
  helper when one gives it. The tenant writes the file of the route with `file_route`, and the
  memory client serves the route. No test changes a file back into a route.
- A test that serves HTTP on this machine uses `serve` or `serve_each` of `tests/common/server.rs`.
  `serve_each` gives a list of answers, one for each request in turn. The stand-in of `xtask/`
  reads each request with `read_request` and writes each answer with `write_answer` of the same
  file. Do not write a server, a read of the head of a request, or the form of an answer again.
  The tests of `strata-report-endpoint` serve with `tiny_http`, the server of the service itself.
- A test that runs a script in a tree of its own copies the script with
  `copy_scripts`. It copies each file that the script sources too, such as
  `examples/live/common.sh`.
- The name of a test is a full sentence that states the behavior.
- Start the binary of strata with `strata_command`, and give it to a script with `give_strata`.
  Both stop the send of the report: see
  [The tests send no report](./build-test.md#the-tests-send-no-report).
- Start git with `git` or `isolate_git`, which give git its settings: see
  [The tests get no git setting of the machine](./build-test.md#the-tests-get-no-git-setting-of-the-machine).
  A test makes a git repository with `init_repo` of `tests/common/git.rs`, and
  commits each file with `commit_all`. A test of `xtask` makes a git repository
  with `Repo` of `xtask/src/test_repo.rs`. `Repo` does each git step of a change
  with the same helpers.
- Start a process with `output_locked` or `spawn_locked` of `CommandExt`, never
  with `output`, `spawn`, or `status` of `Command`. To wait for the end of a
  process, call `wait` on the result of `spawn_locked`. Write a script that a test
  runs with `executable`, and copy a program that a test runs with
  `copy_executable`. The tests run on many threads, and these functions share a
  lock. Without it, a process can start during the write and keep the script
  open. The run of the script then fails with "Text file busy".
- `CommandExt`, `executable`, and `copy_executable` are in `tests/common/process.rs`. The tests of
  `strata-preflight`, of `strata-tui`, and of `xtask` include that file with `#[path]`, so one
  lock covers the processes of the four packages. The runner of the book in `xtask`
  takes the same lock. `tests/spawn.rs` scans `tests/`, `crates/strata-preflight/tests/`,
  `crates/strata-tui/tests/`, and `xtask/src/`, and makes sure of the rule. The other
  packages start no process, so they need no lock.
- Make a temporary directory with `tempfile::tempdir()`, never by hand from
  `std::env::temp_dir()`. The directory goes when the test ends, also when the
  test fails.

## The Go of the observer

The observer is the Go program in `observer/`. It runs the `strata` binary and
shows the answers, and it holds no rule of strata. With `--read-pods`, it also lists
the pods of its cluster. With `--alerts`, it sends a message to a webhook. On a
click, it asks Palette about one move, through `strata`. The rules above are for
the Rust code, and these rules are for the Go code.

- The observer uses the standard library only. `go.mod` has no `require` line,
  and `just lint` fails when it has one.
- The rules of [The size of a module](#the-size-of-a-module) also hold for the Go and
  the JavaScript of the observer. A file has 800 lines or fewer. A file whose name ends
  in `_test.go`, and a file under `testdata/`, hold only tests, so they can be longer.
  `cargo test -p xtask` checks the limit.
- The code has no cgo, no `unsafe`, no `init` function, and no `panic`. A
  function that fails returns an `error`. The tests keep the rule: a fake
  returns an `error`, and a test calls `t.Fatal`.
- `internal/runner` is the one place that starts a process. It refuses a
  command or a flag that is not in its lists. A process gets `STRATA_REPORT=0`,
  which stops the send of the report, and each variable of its list that the
  observer has. The list is `PALETTE_API`, `PALETTE_API_KEY`,
  `PALETTE_PROJECT_UID`, `PALETTE_PROJECT`, `HOME`, `TMPDIR`, `XDG_STATE_HOME`,
  and `PATH`. A process gets no other variable, and a test holds the list.
  `STRATA_QUIET` and `NO_COLOR` are not in the list, because each call has `-q`
  and no call writes a terminal report.
- Some flags have a command of their own in `internal/runner`. `--full` is for
  `compare` and `verify`, and `--pin` is for `behind`. `--tag`, `--filter`, and
  `--project` are for `list`, the search of a set of clusters. The runner refuses a
  `behind` run that has neither `--no-impact` nor `--pin`. It refuses `--validate`
  and `--repave` of `compare`. So the one `POST` of a cycle is the search of a set,
  which reads.
- An error of a run holds a kind and a status. It never holds a message,
  because the message of the kind `api` can hold the body of an answer from
  Palette.
- `internal/docs` is the allow-list of the fields that the observer reads. A
  document never decodes into a map, and no code forwards a document. A test
  makes sure that code reads each field. The detail tier sends a few fields as
  they are, such as `Leaf.Old` and the fields of `Refusal`. The list `forwarded`
  of that test names them.
- `internal/check` reads a document of strata only with the schema id that
  `internal/docs` names for its command. Another id, or none, is a failed read
  of the kind `schema`, and it makes no finding. A test makes sure of it for
  `verify`, `compare`, `behind`, and the snapshot of the cluster.
- A test of `internal/docs` writes a marker at the path of a field that is not
  in the list. It fails when the marker is in the output.
  `just observer-contract` fails when a field of the list is not in the schema
  of the binary.
- A log line holds a verdict, an exit code, a duration, an error kind, and a
  status. One more line names a profile and the status of its `verify.whoError`:
  `HTTP <status>`, or `no answer`. The line for a click holds a verdict and a
  status, and it names no profile and no pack. The line for an alert holds the name
  of the channel, a verdict, an error kind, and a status, and no address and no
  text. A log line holds no output of a process. The rule has no exception.
- In a set of clusters, a log line of a cluster also names the uid of the cluster. A
  cluster that leaves the set gives one line with its uid. A run of a set gets the key of
  its project in `PALETTE_API_KEY` and `PALETTE_PROJECT_UID`. It gets no variable of the
  key of the observer.
- `internal/baseline` reads the records, and decodes each one only into
  `docs.Record`. `internal/model` holds the summary and the rules that build it.
  `internal/check` runs the cycles through its `Strata` interface, so a test
  gives it a fake that returns files from `testdata/`. See
  [The checks of the observer](./observer.md).
- The summary and the state hold no old value, no new value, and no changed path.
  They hold no value of a variable, no text of a diff, and no answer of Palette. A
  path can hold the name of a list item, and that name is a value of the cluster. A test
  plants a marker in a changed value, in a changed path, and in a variable. It
  fails when the marker is in the summary, the state, or the log. Other tests plant
  a marker in the text of a diff and in a refusal of Palette, and look in the same
  places.
- The state of the alerts holds the open subjects and the messages that did not go.
  They hold names, times, and fixed words only.
- A cycle makes its directory under `--work` and removes it at the end, also
  after an error. A test makes sure that `--work` is empty after a good cycle
  and after a failed cycle.
- The one compare of versions in the Go code is the major and minor number of
  `tool.version`, in `model.ReBaselineNeeded`. The observer does not order pack
  versions or profile versions: `behind` gives the order in `newer[0]`. The sort of
  a column of the page is the one order in the scripts: see [Types and
  data](#types-and-data).
- `internal/api` serves the summary and the detail tiers: see
  [The server of the observer](./observer-api.md). The summary tier uses types of
  its own, and none has a field of type `docs.Leaf`. Only `PackDiff` of the
  detail tier has one. A test walks the types. The detail tier also carries the
  text of a diff in `PackDiff`, and the answers of Palette in `AsksView`.
- `internal/api`, `internal/kube`, and `internal/alert` can import `net` and
  `net/http`. `internal/api/health.go`, `internal/kube/kube.go`, and
  `internal/alert/send.go` can hold the client and the request. The code of the
  observer sends no HTTP `POST` to Palette. The server takes one `POST`, the click
  "Ask Palette", and only `internal/api/api.go` names the method. The one other
  `POST` is the message to a webhook of your team, and only `internal/alert/send.go`
  names the method for it. A test makes sure of each rule.
- `internal/media` holds `media.JSONType`, the media type of a body of JSON. The
  answers of the server, the requests of `internal/kube`, and the messages of
  `internal/alert` use it, and so do the tests. It is a package of its own, because
  `internal/kube` cannot import `internal/model`, and `internal/alert` imports no
  package that holds a value. The package imports nothing and declares consts only.
  A test of `internal/alert` makes sure of it.
- `internal/alert` sends a message when a finding opens and when it clears. It
  reads the summary tier only: `subject.go` is the one file that reads the types of
  `internal/model`, from `alert.SubjectsOf`. The other files name `internal/model`
  only for the kind of a finding and for `ShortDuration`. The package imports no
  other package of the observer, apart from `internal/media`, which holds no value.
  So a message holds a profile, its packs, a fixed sentence, and a time, and no
  value. A test makes sure of the imports.
- A test plants a marker in a changed value, in a changed path, in a variable, and
  in the audit log. It fails when the marker is in a message, the state, the log,
  or a route.
- The rules of the alerts are a file, and no route of the observer writes it. A
  file that does not parse stops the start, with its line. A mute needs an end
  date. The rule `newer` with `send: now` is refused, because a newer version never
  pages a person. A lower level overrides a higher one. In one level, a live mute
  wins over a rule that sends, and a mute can stand beside it.
- The address of a webhook is in a file that the observer reads again at each
  send. It must use `https`, and the observer follows no redirect. The flag
  `--alerts-allow-http` is for the tests only. A failed send keeps the message in
  the state, and the next content cycle sends it again. A cycle that failed or
  could not read a part clears no alert. A record file that cannot be read counts as
  a part that was not read.
- The click is the one question that the observer asks Palette. `internal/check`
  runs `behind` with `--pin` for one pack, and only when `internal/api` calls it for a
  click. Nothing calls it on a timer. The answer stays in memory. A request that
  failed is the verdict `no-answer`, and the next click asks again.
- A pack keeps 256 KiB of text at most for each side of a diff. `maxText` in
  `internal/check` holds the limit, and `Diff.CapText` drops all the text of a pack
  above it. The pod has a memory limit, and the cap keeps the text inside it. A test
  makes sure that a pack at the limit keeps its text.
- `internal/kube` is the one place that calls the Kubernetes API. It sends one `GET`
  on the list of pods, with paging, and no other request. It decodes no `env`. It reads
  the token and the CA again at each call, because the kubelet rotates the token. Its
  error holds a kind and a status, and never a message.
- The observer makes no Kubernetes call without `--read-pods`. The state keeps the
  first digest of an image under an id, and never the reference, a pod name, or a
  namespace. A test plants a marker in the `env` of a pod. It fails when the marker
  is in an answer, the state, or the log.
- `internal/web` carries the files of the page with `embed`, and `internal/api`
  serves them. A test fails when a file of `assets/` has an external
  address, an inline style, an inline script, or a second write of markup. It also
  fails on a `max-width` on `.page`. Other tests of the package fail on a copy of the
  logo that differs from `assets/logo/`. They also fail on a `prefers-color-scheme`
  rule in `app.css`, and on a drift that is not white on `#c9252f`. See [The page](./observer-api.md#the-page).
- The page has ten scripts. Each one is a classic script, with no module and no build
  step. `theme.js` loads in the head, and it sets the theme before the first paint: see
  [The colors and the theme](./observer-api.md#the-colors-and-the-theme). All of its code
  is in one function, so it gives no name to the other scripts.
- The other nine are the scripts of the screens: `app.js`, `sort.js`, `splash.js`,
  `ask.js`, `frame.js`, `screens.js`, `pack.js`, `clusters.js`, and `routes.js`.
  `index.html` loads them in this order at the end of its body, and they share one scope.
  `app.js` holds the template, so it loads first. `routes.js` starts the page, so it loads
  last. A test of `internal/web` fails on a script of `assets/` that `index.html` does not
  load, and on another first or last script. Another test fails when this count or the
  count in the head of `app.js` is not the count of the scripts of `index.html`.
- `app.js` keeps its path and the largest part of the old script, so `git log --follow`
  keeps its history. The other parts are new files beside it.
- A test that reads the scripts as text reads each one, in the order of `index.html`. So
  a count over the page, such as the one write of markup, stays a count over the page.
- A value from the data reaches a copied command only through `shq()` in `app.js`.
  A test of `internal/web` gives the page names that a shell reads as code. It runs
  each command with `bash` and a stand-in for `strata`. It fails when a name splits
  or writes a file. Another test fails when a builder of a command has no `shq()`.
- `internal/web/devdata` and `internal/web/devserver` serve test data for the page,
  with no `strata` binary. A test decodes each file of each set into the type of
  its route, so the data cannot drift from the API.
- A server answers on a loopback address only. It sets the four headers on each
  answer, it refuses a `Host` that is not loopback, and it logs no request. It
  refuses a `POST` that has no header `Sec-Fetch-Site: same-origin`.
- A pool of 4 tokens bounds the `strata` processes that run at one time, to keep the
  memory of the pod in its limit. The content cycle, the versions cycle, and the detail
  tier each have a slot of their own. So the two cycles run at the same time. A click
  holds the slot of the versions, so no versions cycle moves the pin while Palette
  answers. A test makes sure that no more processes run at one time than the pool has.
- The clusters of a set share the pool and the slot of the versions. The versions cycle
  of a set takes that slot for one project at a time.
- A test of a route has a line in the table of the sentinel test. The test fails
  when a route has none.
- A test uses a table when it has more than two cases. A test that needs the
  binary skips when `STRATA_BIN` is not set.
- The state that a wait of a test reads stays until the next step reads it. A
  count of the calls stays. The progress of a cycle stays only while the cycle
  runs, and a short cycle can end between two reads. So a test that acts while a
  cycle runs holds the cycle at a gate, such as `gatedStrata` of `internal/check`.
  A fixed sleep reads no state, so it is no wait. A test that must see two
  processes run together holds the first one with `testkit.Overlap`.
- A wait of a test that has a limit of time, also a wait on a channel, uses
  `testkit.WaitLimit`.
- A wait of a test, with `testkit.WaitFor`, reads the state that its next step
  reads. The content cycle and the versions cycle end in either order. So the end
  of one cycle does not show the end of the other. The state of the page reads the
  content cycle only.
- A test starts a server on `testkit.PortZero`, so the kernel gives it a free port.
  `testkit.StartServer` reads that port from the line `listening` of the log. A test
  never gives a server a port that it closed, and never asks a server that it
  closed. Another process can bind that port first, and answer in place of the
  server. A test of "no server" asks `testkit.PortZero`, because no server can
  listen on port 0. A test makes sure that no test calls `net.Listen`.
- A second test makes sure that no test uses a name after a statement that calls
  `Close` on it, such as `srv.Close()`. It does not find a server that a test stops with
  a cancel of its context, such as the `stop` that `testkit.StartServer` gives. So after
  a test calls that `stop`, it asks no address of the server.
- No local name hides a package that its file imports, such as a variable `api` in
  a file that imports `internal/api`. A test makes sure of it.
- `internal/testkit` holds each helper that the tests of two packages use, such
  as the script that stands for `strata`. It also holds the profiles and the keys
  of packs, and the messages of a failure, that the tests of two packages use. Only
  test files import it. A helper or a value that one package uses stays in that
  package. The tests of `internal/docs` keep their own copy, because testkit
  imports `internal/docs`.
- A value of `internal/testkit` can hold the value of a const of another package
  only when testkit cannot read that const. That is so when the tests of that
  package import testkit, because the import is then a cycle. It is also so when
  the const has a name with a small letter. The test
  `TestEachCopyInTestkitHoldsTheValueOfItsConst` of that package compares each
  copy with its const. A test that can read the const uses it, and not the copy.
- `just copies` reads a renamed const as a new const. So when a const that testkit
  copies gets a capital letter, the check lists it as a copy of testkit. The change
  that gives it the capital letter also removes the copy, and each test reads the
  const. For this reason, `baseline.MetaFile` and `media.JSONType` have no copy in
  testkit. `patternAsks` of `internal/api` keeps its small letter, and
  `testkit.AsksRoute` stays its copy.
- A pattern of `internal/api` that the tests of another package call has a capital
  letter, such as `api.PatternCluster`. A test builds a route of the server from its
  pattern, and does not write it as text.
- The server writes the names of its headers as text, with no const. So
  `TestEachAnswerHasTheFourHeaders` finds `testkit.HeaderPolicy` and
  `testkit.HeaderNoSniff`, with their values, in each answer.
- `testkit.AskPath` and `testkit.DiffPath` build the routes of a pack. A test
  does not build them by hand. A test that finds the diffs in a list of requests
  reads `testkit.DiffSide`, the end of the route of a diff before its side.
- `testkit.MemberPath` builds the route of one cluster of a set. A test does not
  build it by hand. `internal/testkit` cannot import `internal/api`, so a test of
  `api` holds it against the patterns of the server.
- `testkit.CyclePath` builds the route of the click "Check now" on a cycle. A
  test does not build it by hand, and a test of `api` holds it against the
  pattern of the server. `model.CycleContent` and `model.CycleVersions` name the
  two cycles.

`just lint` runs `gofmt` and `go vet` on `observer/`, and `just test` runs
`go test` there.

## Before the review

```bash
just lint && just test     # fmt, clippy -D warnings, rustdoc -D warnings of all items, gofmt and go vet of the observer, and the tests
```

Then read the diff against each section of this page, and against
[The style rules](./documentation.md#the-style-rules) for each comment and each
message.
