# strata schema

Print the JSON Schema of a document or of the candidate file. Give the schema
to a script or a language model that reads the documents.
[JSON documents](../reference/documents.md#the-json-schema-of-a-document) says
what the schema states.

## The kinds

| Kind | The document |
| --- | --- |
| `snapshot` | `strata-snapshot/1`: a record from `snapshot` |
| `diff` | `strata-diff/1`: `compare --json`, and `verify --json` for one file |
| `verify-summary` | `strata-verify-summary/1`: `verify --json` for many files |
| `chain` | `strata-chain/1`: `same-release --json` |
| `consumers` | `strata-consumers/1`: `consumers --json` |
| `pack-consumers` | `strata-pack-consumers/1`: `consumers pack:NAME@VERSION --json` |
| `behind` | `strata-behind/1`: `behind --json` |
| `list` | `strata-list/1`: `list --json` |
| `packs` | `strata-packs/1`: `packs --json` |
| `set` | `strata-set/1`: `snapshot --dir --json` for a set of clusters |
| `report` | `strata-report/1`: `report --json` |
| `candidate` | the candidate file |

## Write a schema to a file

This command writes the schema of `strata-diff/1` to a file:

```bash
strata schema diff > diff.schema.json
```

The schema names the fields that each such document must hold:

```text
{{#include ../output/schema-diff.txt}}
```

## Options

The help of the command:

```text
{{#include ../output/help-schema.txt}}
```
