# 0004: Offer both parts of the full body at once

- **Date:** 2026-12-31
- **Status:** accepted
- **Discussion:** decided by the user on 2026-12-31, right after the first pull request was opened; no separate design session

## Context

[0003](0003-offer-the-full-body-upstream.md) planned to send **Show mods** only after the full body was merged.

## Decision

- **Show mods** is offered at the same time, with an issue and a pull request of its own. This replaces that point of 0003.
- Its branch, `outfit-mods`, is one commit on top of `full-body`. The pull request says that the other one has to be merged first.

## Alternatives

- **Waiting for the first merge**, as 0003 said: dropped, because the author will probably want to review both together.
- **One pull request for both:** not discussed again.

## Consequences

- Until the first pull request is merged, the second one lists its commit too.
- A change to `full-body` after a review has to be carried over to `outfit-mods` and `full-body-preview`.
