# AEP roadmap

What we plan to build in the 5.x releases after 5.0.1, described by what you get. This is a plan, not a promise: order, scope and version numbers can change as we learn. Feedback is welcome. If something here matters to you, or something you need is missing, [open an issue](https://github.com/memorysaver/agentic-engineering-patterns/issues).

Shipped changes are listed in the [changelog](CHANGELOG.md).

## v5.1: Finish what you started

Close work cleanly, so the project shows only what is still open.

- **Retire planned work** that will not be built, with the reason recorded.
- **Mark one change as replaced by another**, so readers follow the change that is current.
- **Close a layer** once all its stories are integrated or retired.
- **Mark a roadmap record delivered.**

## v5.2: Clearer feedback

When AEP refuses something or stops, it tells you why and what to do.

- **Help that fits the record:** each record kind's help lists only the options that kind supports.
- **Refusals that say what was expected**, for example "not a record ID".
- **A clear answer at the parallel limit:** when the limit on parallel attempts is reached, AEP says which attempts hold the slots, and attempts whose story is already integrated no longer count.

## v5.3: Pick up where you left off

Come back to a project and know at once where it stands.

- **One read-only briefing:** where the project stands, what is waiting on you, the next ready step, and recent decisions with their reasons.
- **Questions that wait for you:** agents record a question with its options and a recommendation, and the briefing lists it until you answer.

## v5.4: Safer records

- **No duplicate IDs:** a new record whose ID already exists on the fetched main branch is refused.
- **Evidence that stays valid:** verification evidence is invalidated only by decisions about the same work, not by unrelated ones.

## Later

Ideas we intend to take up after v5.4, not yet scheduled:

- **A release audit step**, for the changes since the last release and for the whole project, with recorded receipts.
- **Project rule templates** written by `aep init`.
- **A `DESIGN.md` scaffold** that keeps a project's visual design consistent.
