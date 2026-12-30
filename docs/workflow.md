---
description: How work is done on renanDAW - branches, pull requests, what a pull request carries and which documents to update
read_when: opening a pull request, branch name, merging, settings help, which documents to update, generated files
type: howto
status: current
last_verified: 2026-12-25
covers:
  - .github/pull_request_template.md
  - .github/workflows/ci.yml
---

# How work is done

`main` is the only long-lived branch. A change goes on a branch of its own, in a pull request, and
is merged when `ci` is green ([releasing.md](releasing.md) says what it runs).

## Tasks

- One pull request per theme; small changes of one theme are commits in the same one.
- A branch is named after its theme in a few lowercase words (`mixer-window`).
- An agent merges only when the person asks for that merge.

## What a pull request carries

- What changed for the person using renanDAW, in plain words, and how to check it on screen.
- Tests ([AGENTS.md](../AGENTS.md) rule 7), and a picture for a change on screen.
- Settings help for a new or changed setting ([spec](spec/settings-guide-export.md)).

### Documents

`python scripts/docs.py impact` lists the documents that cover the code a branch changed; the ones
that became wrong are updated with it. `docs/INDEX.md` is rebuilt with
`python scripts/docs.py index --write`, and [`docs/commands.md`](commands.md) with the command in its
own head. A new *What works now* bullet goes in [`ROADMAP.md`](../ROADMAP.md).
