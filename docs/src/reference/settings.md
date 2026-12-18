# Settings

Strata reads each variable from the environment. The key, the address, the
project, `STRATA_RETRIES`, `STRATA_MAX_RETRY_AFTER`, `STRATA_REPORT`, and
`STRATA_REPORT_URL` also come from `~/.palette.env`, when the environment does not
set them. A line of that file is `KEY=VALUE`. Strata accepts `export ` before the key, and quotes around the
value. A line that starts with `#` is a comment. An empty value counts as no
line.

Strata reads `~/.palette.env` only when `HOME` is an absolute path. An empty
`HOME` names the working folder. A relative `HOME`, such as `home` or `../home`,
names a folder from the working folder. So the folder depends on the working
folder, not on the user, and it can be in the checkout of a job. A file there can
come from the repository, so strata reads no file, and the environment gives each
setting. The state folder follows the same rule: with no absolute `HOME` and no
`XDG_STATE_HOME`, strata keeps no state.

| Variable | Default | Function |
| --- | --- | --- |
| `PALETTE_API_KEY` | none, required | The API key. |
| `SPECTROCLOUD_APIKEY` | | The API key, when `PALETTE_API_KEY` is not set. |
| `PALETTE_API` | `https://api.spectrocloud.com` | The Palette address. |
| `SPECTROCLOUD_HOST` | | The Palette address, when `PALETTE_API` is not set. An address with no scheme gets `https://`, in either variable. |
| `PALETTE_PROJECT_UID` | tenant scope | The project, by uid. An empty value is no uid, also when `~/.palette.env` sets one. `PALETTE_PROJECT` then decides. |
| `PALETTE_PROJECT` | tenant scope | The project, by name, when `PALETTE_PROJECT_UID` is not set. An empty value is tenant scope, also when `~/.palette.env` sets a name. An unknown name is the error `project-not-found`, which lists the projects that the key can see. |
| `STRATA_RETRIES` | `3` | The number of retries after HTTP 5xx, HTTP 429, or a transport error. Strata sends no other request again, and no 5xx that is a [refusal of Palette](./errors.md#refusals-that-strata-does-not-send-again). |
| `STRATA_MAX_RETRY_AFTER` | `300` | The longest `Retry-After` wait, in seconds. A longer one is the error `retry-after-too-long`, while a retry remains. On the last attempt, the error is `api`. A longer wait stops the command at once, so a scheduled job stops early, and can run again at a later time. |
| `STRATA_QUIET` | not set | Any value stops the progress messages of strata, as `--quiet` does. The scripts in `scripts/ci/` ignore it: the notes of a script state its result. Environment only. |
| `STRATA_REPORT` | not set | `1` sends the [report of the unknown values](./report.md#send-the-report-by-itself) at the end of a run that wrote a line to the log. `0` sends nothing and asks nothing. Any other value sends nothing, and strata prints a warning. With no value, a run in a terminal asks one time. |
| `STRATA_REPORT_URL` | the endpoint of the maintainers, which the release names | The address that receives the report. Set it to send to another endpoint. |
| `CI` | not set | A value stops the question of the send. Pipelines set this variable. |
| `XDG_STATE_HOME` | `~/.local/state` | The base of the state folder. Strata keeps its files in the folder `strata/` under it: the log of the unknown values and three small files. A path that is not absolute counts as not set. Environment only. See [The files](./report.md#the-files). |
| `NO_COLOR` | not set | A value removes the color of the terminal report under `--color auto`, the default. `strata-preflight` reads it too. Environment only. |
| `CLICOLOR_FORCE` | not set | A value forces the color under `--color auto`, the default, also for a pipe. `NO_COLOR` has priority. Environment only. See [Report formats](./formats.md#colors). |
| `STRATA_BIN` | `strata` on `PATH` | The binary that the scripts in `scripts/ci/` run. The live example and `examples/fetch-examples.sh` read it too. Their default is the build under `target/`. |

A value that strata cannot read, such as `STRATA_RETRIES=lots`, is the error
`invalid-setting`. `STRATA_REPORT` is the one exception: a value other than `1` and `0`
sends nothing, and strata prints a warning. A run that has read its result must not fail for
a setting of the send.

The wait before a retry starts at one second, doubles, and stops at 30 seconds.
Strata obeys a `Retry-After` in seconds, and ignores one that gives a date.
After a 429 of the download of a profile version with no `Retry-After`, the
wait is 10 seconds: see
[The download of a version](../internals/palette/profiles.md#the-download-of-a-version).

Each request times out after two minutes. No variable changes that time. A
request that times out is the error `transport`.

## Command options

`--project <uid>` and `--project-name <name>` replace the configured project for
one command. `--project ''` is tenant scope. Each command that reads Palette
takes these options. `strata preflight` does not: it runs `strata-preflight`,
which takes no project flag. `strata-preflight` reads the project from
`PALETTE_PROJECT_UID` and `PALETTE_PROJECT`.

`compare` and `same-release` also take a project for each side:
`--project-a <uid>` or `--project-name-a <name>` for the first ref, and
`--project-b <uid>` or `--project-name-b <name>` for the second. See
[Environments in the projects of one tenant](../use-cases/projects.md).

A ref can name its own project, `project:<project>/<ref>`, with the uid or the
name of the project. It has priority over each option. See [Refs](./refs.md).

## A uid and a name

Set a uid and a name together and the uid decides, so the name changes nothing.
When the two name two projects, strata answers for the uid and writes a warning
to standard error first:

```text
{{#include ../output/configure-two-projects.txt}}
```

The warning costs one project listing, and only when both are set. It says
nothing when the two agree, which is the common setting: the playground prints
both lines. A name that no project matches is a warning too, and not an error,
because a stale variable that decides nothing must not fail a command.

`-q` and `STRATA_QUIET` hide the warning, and skip the listing that finds it.
The warning is for the person at the terminal. With `--json` strata writes the
error as one JSON object on standard error. A caller that reads that stream
passes `-q` to keep it clean. A warning there breaks the caller.

A name in `~/.palette.env` under a uid in the environment is the fallback at
work, so that pair is silent. The pair that gets the warning is the other way
round: a name you type for one command, under a uid that file has held for
months.

## The project of a record

A snapshot file records the project uid. `strata verify` checks each record in
its own project, so one scheduled job checks the records of all projects. A
record from tenant scope has no project uid, so `verify` checks it in the
configured project. `behind` and `consumers` read a record in its project in
the same way. `verify --project` is the one exception: it checks each record in
the project of the flag.

## The address in a pipeline

Strata reads the address from `PALETTE_API`, then from `SPECTROCLOUD_HOST`.
Strata reads no other variable for the address. The tools around strata can use
a different name. A job that sets only that name gives strata no address, and
strata sends its requests to `https://api.spectrocloud.com`. It gives no
warning. Export `SPECTROCLOUD_HOST` also. The Spectro Cloud provider reads that
variable, so one value gives strata and Terraform the same Palette. Strata reads
the key in the same way, from `PALETTE_API_KEY`, then `SPECTROCLOUD_APIKEY`.

## The live example

The scripts in `examples/live/` read the same key and address. They pass the
address to OpenTofu as `SPECTROCLOUD_HOST`, so strata and OpenTofu use the same
Palette. `TOFU_VERSION` sets the version that `just tofu-install` installs. See
[The live example](../development/live-example.md).
