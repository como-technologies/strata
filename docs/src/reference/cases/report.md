# More cases of `strata report`

[`strata report`](../../commands/report.md) shows one example for each point. This page gives
the other cases, each with its output.

## A line of the report

A line of the report gives the set, the value, and the route that gave the value. It also gives
how many times the log holds the line, and the version of strata that read the value.

## A line that is not valid

A log that you edited can hold a line that strata did not write. These faults make a line not
valid:

- A field outside the list of [`strata-unknown/1`](../documents.md#strata-unknown1).
- A field that is missing, or that has the wrong type.
- A `schema` that is not `strata-unknown/1`, or a `strata` or a `set` that is not a short word.
- A route that is not a template of a route, such as the path of a real request.
- A value that is empty, that has more than 64 characters, or that has a space or a character other
  than printable ASCII.

`strata report` then stops with the error `log-invalid`, prints nothing, and marks nothing. The
message gives the number of the line. See [Errors](../errors.md). The send of a run skips such a
line: see [What a run sends](../report.md#what-a-run-sends).

Here a person changed the value `later-type` to `later type` in each line of the log:

```text
{{#include ../../output/unknown-value-report-invalid.txt}}
```
