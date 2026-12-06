# Checks live inside their spec, the agent runs them, and merging the spec's PR is the sign-off

Date: 2026-12-06 (roadmap #361). Retires the two standing queues, #120 (checks at Resolve) and #219 (checks at the app), which the "Loose ends" rules in `CONTRIBUTING.md` had set up.

Think of a builder's snag list. Before, every room's snags went onto one long list on the fridge, for the owner to work through some other day, and that list only grew. Now each builder checks their own room as they go, and the owner does one walkthrough before signing for the keys.

## Context

By December 2026 there were 52 open issues, and two queues that by rule never closed held 17 unticked boxes between them. A spec could close while its checks waited on a queue, so "done" never meant done, and the product owner could not see a finish line. The queues existed because agents could not drive Resolve's UI: `xdotool` clicks do not register in Resolve (XWayland). The product owner chose to install `ydotool` so agents can click in Resolve as well. With that, plus the screenshots, keystrokes and the UHD 50 bench script agents already use, agents can do most checks themselves.

## Decision

- **A check belongs to the spec whose work it checks**, as a sub-issue of that spec, never to a standing queue.
- **The agent runs every check it can during `/implement-spec`**: scripts, screenshots, keystrokes, ydotool clicks in Resolve, the UHD 50 bench. It records what it saw in the findings.
- **What only a person's eyes can judge** (look, feel, a real monitor at 1.5x and 2x, a real mouse) goes as a short checklist in the spec's PR to `main`.
- **Merging that PR is the product owner's sign-off.** It closes the spec, its tickets and its checks together. A spec is not finished while one of its checks is open.
- **One roadmap issue**, pinned (#361), holds the order of the specs and each spec's next step (grill, `/to-spec`, `/to-tickets`, `/implement-spec`). It is the only list of work outside the issues themselves. A **Parked** issue (#365) holds work deliberately left unscheduled, each item saying what it waits for (an idea for later, or hardware no agent has, like a capable Mac).
- The 17 open boxes became one issue each, with the text copied verbatim and filed under the spec they belong to. The mapping is on the roadmap. #120 and #219 closed with a pointer to it and keep their history.

## Alternatives considered

- **Keep the standing queues** (the old rule). Specs close on code alone and checks pile up separately. Rejected: it is what made the backlog feel endless.
- **A human-check ticket at the end of every spec, which `/implement-spec` waits for.** Strict, but it stops every unattended run partway. The PR checklist puts the same walkthrough at the merge, where the product owner already is.
- **A one-off "clear the queues" spec.** Rejected in favour of folding each box into the spec it belongs to, so a check runs while its code is still fresh.

## Consequences

- `scripts/check-done.sh` counts open `ready-for-human` issues only. The cap of 25 stays, as a brake on work that needs a person.
- `scripts/file-loose-end.sh` searches open issues only. There are no queue boxes left to search.
- Work that truly needs a person and cannot wait for a spec's PR (other-OS hardware, a design choice) is a `ready-for-human` issue under its spec, or sits in Parked with its blocker named.
- If ydotool stops working, checks that need Resolve clicks fall back to the PR checklist. The rule stays the same.
