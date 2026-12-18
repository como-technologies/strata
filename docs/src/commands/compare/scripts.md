# A pull request comment and a script

The same comparison, for a job and for a pull request.

`summary` of the JSON document, [`strata-diff/1`](../../reference/documents.md#strata-diff1), gives the result in one object:

```text
{{#include ../../output/compare-json.txt}}
```

[`pr-comment.sh`](../../automation/pr-comments.md) posts the tables of [`--format markdown`](../../reference/formats.md#the-markdown-comment):

```text
{{#include ../../output/compare-markdown.txt:1:2}}
```

{{#include ../../output/compare-markdown.txt:3:}}
