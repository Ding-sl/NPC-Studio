# 0003: Offer the full body to the author

- **Date:** 2026-12-31
- **Status:** accepted, except that both parts are offered at once, see [0004](0004-offer-both-parts-at-once.md)
- **Discussion:** design session of 2026-12-31, after both earlier pull requests were merged

## Context

[0001](0001-full-body-preview.md) kept the full body in the fork "for now". On 2026-12-31 the author merged both open pull requests and
put them in version 1.2.1. The fork had to be brought up to that version anyway.

## Decision

- The full body is offered to the author. This replaces the point in 0001 that says it is not; the rest of 0001 stays.
- An issue and a pull request go out together, as with the earlier two.
- It goes in two steps. The first pull request has only the full body. **Show mods** ([0002](0002-names-of-mods-in-the-full-body.md))
  follows when the first is merged, and the issue mentions it in one sentence.
- **Hide clothes** and **Show body** stay in. The issue names them, says that children are never shown without clothes, and offers to
  take them out. Published pictures only show people who are dressed.
- `docs/adr/` stays in the fork.
- The module is called `outfit.rs` and the test command `probe outfits`, because version 1.2.0 has a `body.rs` and a `probe bodies` of its own.

## Alternatives

- **An issue first, the code after an answer:** would spare the author a review of something they may not want. Not chosen.
- **A draft pull request:** not chosen.
- **One pull request for everything, or never offering Show mods:** the first is heavier to review, the second leaves a part behind.
- **Leaving the buttons that show the body out:** the fork and the original would then differ for good.

## Consequences

- The author gets about 340 new lines for a feature they did not ask for, and may say no.
- If they ask for changes, these have to be made in the fork as well.
- Until the first pull request is merged, there are two branches to keep up to date: `full-body` for the author, and `full-body-preview`.
