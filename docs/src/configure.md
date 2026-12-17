# Configure

Strata needs an API key. A project sets the scope of a command, and with no
project, strata reads at tenant scope. [Settings](./reference/settings.md) gives
each variable with its default.

## The key

Export the key, and test it: `strata list projects` gives the projects that it can see.

```bash
export PALETTE_API_KEY=...        # the API key
```

```text
{{#include output/configure-projects.txt}}
```

Then export one name from that list, after the listing:

```bash
export PALETTE_PROJECT=dev
```

To keep the values out of the shell history, put them in `~/.palette.env`:

```bash
PALETTE_API_KEY=...
PALETTE_PROJECT=dev
```

## What to expect

| Case | What strata does |
| --- | --- |
| HTTP 401 or HTTP 403 | It names the key in the error. Check `PALETTE_API_KEY`, `SPECTROCLOUD_APIKEY`, and `~/.palette.env`. A 403 with the code `ProjectUidIsNotEmpty` is the exception: see [Errors](./reference/errors.md). |
| A project name that the key cannot see | Strata resolves the project name before it runs any command, so the name stops `strata list projects` too. |

## The project

A profile version and a cluster belong to a project. Strata uses the project in
this order:

1. The project of a ref `project:<project>/<ref>`: see [Refs](./reference/refs.md).
2. `--project <uid>` or `--project-name <name>`: see
   [Command options](./reference/settings.md#command-options).
3. `PALETTE_PROJECT_UID`. With a name too, the uid decides: see
   [A uid and a name](./reference/settings.md#a-uid-and-a-name).
4. `PALETTE_PROJECT`. Strata finds its uid at tenant scope, one time for each
   command.
5. No project: tenant scope.

[The project of a record](./reference/settings.md#the-project-of-a-record) gives
the project where `verify`, `behind`, and `consumers` read a record.

## A self-hosted Palette

Set `PALETTE_API` to its address, such as `https://palette.example.com`.

Next: [Quick start](./quickstart.md).
