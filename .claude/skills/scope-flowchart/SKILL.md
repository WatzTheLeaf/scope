---
name: scope-flowchart
description: Generate a flowchart of existing code (a function, a command, an entry point) as a JSON file for the Scope viewer. Use when asked to draw, diagram or flowchart how some code executes in the Scope format.
---

# Scope flowchart format

Scope renders a flowchart from a single JSON file. Read only the code you are
asked to diagram, write one JSON file, then validate it.

## Workflow

1. Read the target functions and only the code needed to understand its control flow.
2. Write the flowchart as `flowchart_<entry point>.json` (one file per entry point).
3. Validate: `scope --check <file>`. Exit code 0 means valid; otherwise stderr
   explains the error. Fix and re-run until it passes.
   - On Windows the release build is a GUI app: run it from Bash. PowerShell does
     not wait for GUI apps, so the exit code is lost there (the error text still shows).

## Schema

The parser is strict: unknown fields, duplicate ids and unknown ids are errors.
Plain JSON only: no comments, no trailing commas. UTF-8.

| Object  | Field     | Required | Value                                         |
|---------|-----------|----------|-----------------------------------------------|
| root    | `blocks`  | yes      | array of blocks                               |
| root    | `arrows`  | no       | array of arrows (default `[]`)                |
| block   | `id`      | yes      | unique string, snake_case                     |
| block   | `type`    | yes      | `"rect"`, `"ellipse"` or `"diamond"`          |
| block   | `content` | yes      | string; `\n` forces a line break              |
| block   | `title`   | no       | short string shown above the content          |
| arrow   | `from`    | yes      | id of the source block                        |
| arrow   | `to`      | yes      | id of the target block                        |
| arrow   | `label`   | no       | short string shown at the arrow's start       |

Layout is automatic: there are no coordinates, sizes or colors.

## Meaning of shapes

- `ellipse`: start or end (`Start`, `End`, `Return result`).
- `rect`: an action or a group of sequential statements.
- `diamond`: a decision. Every outgoing arrow has a `label` (`yes`/`no`,
  or the matched value of a `match`/`switch`).
- `title`: optional category of a rect, e.g. `Input`, `Output`, `Error`, `Call`.

## Mapping code to blocks

- Sequential statements without branching: merge into one `rect` (2–4 lines).
- `if`/`else`, `match`, `switch`: one `diamond` per decision.
- Loops: a `diamond` for the loop condition; the body ends with an arrow back
  to it. `for x in items` becomes `x ← next item` + `more items?`.
- Early exits (`return`, `?`, `throw`, `break`): an arrow to an end `ellipse`
  or to a rect titled `Error`.
- Calls to project functions: one `rect` titled `Call` naming the function.
  Do not expand callees; they get their own file if needed.
- Ignore logging, metrics and other noise that does not change control flow.

## Readability

- Text wraps at about 30 characters per line in a rect, 24 in an ellipse and
  20 in a diamond. Keep diamonds to one short question.
- Write pseudocode, not source code: `total ← total + x`, `items empty?`.
- Keep a diagram under about 30 blocks; split larger functions by sub-step.
- Ids are shown when hovering a block: make them descriptive
  (`check_auth`, `retry_loop`), optionally with the source line (`parse_l42`).

## Ordering

The layout follows the order of the file:

- List blocks in execution order, the entry block first.
- No arrow may point to the entry block.
- List arrows in execution order; for a decision, list the main branch first
  (e.g. `yes` before `no`).

## Example

```json
{
  "blocks": [
    { "id": "start", "type": "ellipse", "content": "Start" },
    { "id": "args",  "type": "rect",    "content": "Read arguments a and b", "title": "Input" },
    { "id": "valid", "type": "diamond", "content": "Both are integers?" },
    { "id": "sum",   "type": "rect",    "content": "sum ← a + b" },
    { "id": "print", "type": "rect",    "content": "Print sum", "title": "Output" },
    { "id": "usage", "type": "rect",    "content": "Print usage\nExit with code 1", "title": "Error" },
    { "id": "end",   "type": "ellipse", "content": "End" }
  ],
  "arrows": [
    { "from": "start", "to": "args" },
    { "from": "args",  "to": "valid" },
    { "from": "valid", "to": "sum",   "label": "yes" },
    { "from": "valid", "to": "usage", "label": "no" },
    { "from": "sum",   "to": "print" },
    { "from": "print", "to": "end" },
    { "from": "usage", "to": "end" }
  ]
}
```
