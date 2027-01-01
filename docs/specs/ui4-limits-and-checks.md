# Spec UI-4: speed limits and automatic UI checks

**Status:** approved by Paril on 23 Dec 2026, with CI-P1 changed: daily, not on every run. Base: `a678305`.

**Package:** batch 4 of 4 of the A+ plan's stages 1 and 2 ([plan](https://claude.ai/artifact/57YfnQH7fB4g2RKQGfC9QU)). **Issues:** #252, #101, #251. **Decided design:** Paril's calls on the plan, 22 Dec 2026. **Builds on:** `scripts/tests/ui-shots.ps1` and the preview page with its mock relay; [UI-1](ui1-app-fixes.md) and [UI-3](ui3-shared-parts.md), whose layout rules it checks.

## What this package delivers

- A measured baseline of the app's speed, then three limits it must keep.
- The app is checked in a real browser every day: it draws without errors, fits, reads and can be used from the keyboard.

It changes how we build svapna. Nothing here ships in the product, but for fixes the numbers call for.

## Where it lives

`scripts/tests/` (with a `package.json` and lockfile of its own), `scripts/ci.ps1`, `.github/workflows/ci.yml` (keeping the shots), `app/preview`, `docs/versions.md`; app code only for a fix. No Rust. V2.4 touches none of it.

## Browser checks (BC): #101

- **BC1 In CI, daily** (Paril, 23 Dec: not on every run; amends P1.6's "end-to-end checks run on demand, not in CI", for these checks only; the real-window ones stay on demand). A new `ui` step in `scripts/ci.ps1` builds the preview page, serves it on 127.0.0.1 at a free port, and opens it in the runner's own Edge with the mock relay. Any request or socket to anywhere else is refused and fails the state. It runs in the daily full run and from the "Run workflow" button, never on a pull request. A failure fails that run, which opens an issue as today. Before a push that changes how the app looks or works, its author runs BC7 for the states it touches.
- **BC2 The states** are those of `ui-shots.mjs` (50 today), each in light and dark. A new screen or card adds its state in the same pull request. Each state names the controls that must be in view; a named control that isn't on the page fails it, so nothing passes by matching nothing. The page says when a state is ready, and one that isn't within 15 seconds fails by name.
- **BC3 What fails:** a page error or console error, a layout rule (BC4), a motion rule (BC8) or an AC rule.
- **BC4 Layout rules:** UI-1 LY1, LY2 and NC4, and UI-3 NL4. They run at 720x480, 1000x700, 1440x900 and 2560x1440, then at 720x480, 1000x700 and 2560x1440 with the root text size doubled. Each state loads once and that page is resized, for light and dark together, since the theme is CSS alone; the run fails if any app code reads the theme (Paril, 24 Dec). At each size, both themes are checked at the top and at the end of what scrolls: a control that scrolls must be fully seen from one of the two, any other from both. It loads afresh when a size crosses UI-3 NL1's limit, so a narrow window's hidden sidebar doesn't carry over.
- **BC5 No pixel comparison.** Shots are kept with the run at 1000x700, and for any failure, for a person to look at, also when the step fails; nothing compares them. An Edge or font update on the runner would otherwise fail pull requests that changed nothing.
- **BC6 Time.** The step ends within 25 minutes on the runner (4 before AC was added, 10 before the dream screens, 15 before issue 411), with several pages at once. When five states or fewer fail, each is run once more alone, and the step's summary lists each that passed only then. More than five is a real fault and isn't retried.
- **BC7 The same command locally.** `node scripts/tests/ui-checks.mjs` runs the same checks, for one state (`--only`) or all.
- **BC8 Nothing moves by chance.** Checks run with reduced motion, where no animation may run, and with the date fixed while timers go on. For UI-3 IC4, one run has motion on: nothing animates after a 200-turn chat opens or scrolls, a live card's button works in its first frame, and the chat holds still while a fold opens. No rule depends on a text's exact width.
- **BC9 The feature checks.** `ui-shots.mjs`, about 350 checks of single features, runs in the same daily run and fails it (Paril, 24 Dec). It builds and serves the preview itself. A page that crashed or never loaded is tried once more, alone, and named in the summary; a check that found a fault is not tried again.

## Accessibility checks (AC): #251

- **AC1 Contrast.** One file lists every colour token of `tokens.css`, either in a pair to check (4.5:1 for text, 3:1 for field edges, icons and focus rings, in both themes) or as decoration, with the reason (`--border`, the dimmed layer). A token missing from it fails. UI-1 A2 uses the same file.
- **AC2 On the page,** in every state, at the four sizes, in both themes (#251): each control has a name, roles and states are valid, text meets its contrast as drawn. This uses `axe-core`'s WCAG 2.1 A and AA rules, without loosening the page's content policy. What it can't decide is listed, not failed.
- **AC3 Focus order,** at the same sizes, on a fresh load, after the checks that change nothing:
  - Tab from the top reaches each tab stop once, in document order, and wraps. A radio group, or a list moved through by arrows, is one stop. In a chat it covers the rows on screen.
  - The focused control is in view, and its ring is drawn and not cut off.
  - With a dialog or the slid-over sidebar open, only its controls are reached. Esc leaves it and gives focus back; a dialog that can't be dismissed (P2.6 U3) stays.
  - No control has a positive `tabindex`. Shift+Tab in the composer is the mode key (P2.6 M1), not a trap.
- **AC4 No silent exceptions.** An exception names its state, rule and reason in one file. It starts empty, and an entry that no longer matches a fault fails.

### How AC works (24 Dec 2026)

- **Looks.** The four sizes with text at its normal size. At each, axe-core's full rules run in light. Two more looks, 1,000 and 720 wide and as tall as their content (at most 16,000), judge the contrast of every text in both themes, also of those that are otherwise scrolled out of view; a text's colours don't depend on the window's size.
- **The Tab walk** is on loads of its own: light at 1000x700, 2560x1440 and 720x480, dark at 1440x900; at 720x480 also through the slid-over sidebar.
- **In view, with a ring.** A control is in view when nothing covers its middle or the middle of any of its sides, so half of it under a bar fails. A ring is a line that wasn't there before the focus came, that can be seen (a clear one can't), and that is whole.
- **Long lists.** With more than 150 tab stops the walk takes the first 60 and the last 15, and the summary says so (`CUT`; Paril, 24 Dec). Such lists, today in Memory and in the sidebar, should become one stop that arrows move through, which is a task of its own.
- **Rules left out** (Paril, 24 Dec), in code with their reasons, and printed by each run (`LEFT OUT`): `scrollable-region-focusable`, since Edge makes a scrolling box a tab stop itself and the walk fails when one isn't reached; and `label-content-name-mismatch` on tree rows only, since axe takes the whole open branch for the row's label, and a memory's marks come before its title so that a title can't fake one (KB1, ES9).
- **Undecided results** are one `UNSURE` line for each state and rule.
- **Not covered:** the walk with doubled text, and the ring in dark at the other three sizes.
- **Fixed in the app with it:** Tab goes on from the composer when it came there from the waiting card (P2.6 P3); the "waiting for your permission" line stays while it has the focus; after Esc, focus falls back to the page's heading; and a ring is no longer cut off in the status line, the sidebar's list, the line of a queued message, at the page's edges, and round Back on the Memory pages in a low window. A command box in the permission card is never taller than what fits above the card's buttons, so Tab shows all of it, and the list of held settings changes no longer ends behind Acknowledge.

## Speed (SP): #252

- **SP1 Baseline first.** Before any limit counts, one run on Paril's PC writes today's numbers into this spec: typing while an answer streams; a click that opens a tool line, that opens a review section, and that goes to a 10-turn chat; and opening a 200-turn chat.
- **SP2 The limits** (Paril's plan), on Paril's PC with the release build of the page: a typed character shows within 50 ms while an answer streams; a click shows its result within 100 ms; a 200-turn chat opens within 1 s.
- **SP3 How it's measured.** From the key or mouse event until what it asked for is on the page and painted, by the page's own fine clock. (The browser's event timing leaves out anything faster than 16 ms and stops before late results.) The chats are made by a script: 200 turns, 2,000 rows, code blocks, tables, and one 5,000-line diff in the last turn.
  - Typing: 100 keys, each after the last has painted, while 50 pieces a second stream. The 95th percentile counts.
  - Clicks: 100 of each kind with nothing running, each on a tool line, section or chat not opened before. The 95th percentile counts.
  - Opening: 5 times, each on a fresh page, until the last row is drawn. The median counts.
- **SP4 On Paril's PC** `scripts/tests/ui-speed.ps1` runs it on demand, in under a minute, and its result goes in each pull request that touches the chat's list, the composer or the store.
- **SP5 Not in CI** (SP-P1 (a), Paril, 23 Dec). #252 asks for limits on his PC, and SP4 holds them there.
- **SP6 What the page can't show.** The mock relay leaves out the daemon and the window's own bridge. One on-demand run against P1.6 C26's test build (a fake model, temporary folders) says what they add. If the real app misses an SP2 limit that the page meets, that goes to SP7.
- **SP7 Fixes.** If the baseline misses a limit, the fix gets its own short spec, and until it lands no pull request may make that number worse than the baseline by more than A3's margin. This one doesn't guess at causes.

### SP1's baseline (24 Dec 2026)

`ui-speed.ps1` on Paril's PC. The page is `app/preview/speed.html`: the 200-turn chat and 100 chats of 10 turns, each in a project of its own. The first two columns were measured with the PC about 40% busy with other work, the last one with it about 20% busy, on the final code. Three runs each with the fix.

| What | Limit | Before, busy PC | With SP7's fix, busy PC | With SP7's fix, quiet PC |
| --- | --- | --- | --- | --- |
| A typed character (95th percentile) | 50 ms | 17 ms | 19, 17, 27 ms | 18, 17, 17 ms |
| Opening a tool line (95th percentile) | 100 ms | 29 ms | 30, 31, 28 ms | 23, 23, 23 ms |
| Opening a review section (95th percentile) | 100 ms | 30 ms | 39, 40, 28 ms | 24, 23, 24 ms |
| Going to a 10-turn chat (95th percentile) | 100 ms | **160 ms** | **117, 115, 113 ms** | 59, 59, 59 ms |
| Opening a 200-turn chat (median) | 1 s | **2.1 s** | 0.23, 0.20, 0.23 s | 0.20, 0.20, 0.19 s |

The limits hold on a quiet PC. With other work running, going to a 10-turn chat is still about 15 ms over.

### SP7's fix: what made the two slow ones slow

- **SP7a The page hears of a batch once.** The daemon sends a chat's stored events in batches. The store told every part of the page after each event, so a 200-turn chat made them all look thousands of times. Now it tells them once, at the batch's end, also when an event in it fails. The events are applied in the same order as before, and nothing is drawn later than it was: the browser never drew between two events of a batch.
- **SP7b A new row copies little.** Each new row copied the whole list of where the rows are. The list is now in two parts, and only the small one (64 at most) is copied. Views stay values that never change. It is needed: with SP7a alone, and other work on the PC, the 200-turn chat took 1.6 s, and 0.32 s with both (medians of nine, taken in turn).
- **SP7c The sidebar draws only what changed.** A click on a chat drew all of the sidebar's groups again. A group is now drawn again only when something it shows has changed.
- **What is left** of going to a 10-turn chat, on a quiet PC, is about 30 ms of svapna's own script and 30 ms of the browser's layout and painting.
- **Not changed:** what is on the page, any wording, what the daemon sends, and what is stored.
- **Found with it and fixed:** a chat always opens at its end. After the reader had scrolled up in one chat, or opened a tool line or a review section, the next chat opened at its beginning.

## New development packages (DP-P1, approved by Paril, 23 Dec)

| Package | For | Notes |
|---|---|---|
| `playwright-core` | driving Edge; today it is passed in by path | Apache-2.0; downloads no browser |
| `axe-core` | AC2 | MPL-2.0; used in tests, never shipped |

Both go in a `package.json` of their own under `scripts/`, never in `app/`, so they can't reach the shipped app. They are pinned to an exact version, latest on the day, with a committed lockfile, and listed in `docs/versions.md`.

## Coding order

1. **SP1's baseline**: at any time, beside UI-1.
2. **BC**, with LY1 as its first layout rule, right after UI-1's first pull request.
3. **AC**, reporting only, then failing once UI-3 is in, with NL4 and the doubled text in BC4. Whether the Memory page waits for this is UI-1's ORD-P1, answered (a) on 23 Dec: it doesn't, and its author runs BC7 for its states.

## Must nots

- **N1** No check reaches the network, a model, or svapna's real data folder.
- **N2** No check is skipped quietly: a state that didn't run fails the step.
- **N3** Neither package is in the shipped app.

## Acceptance checks

- **A1** The step runs in the daily run and from the button, and not on a pull request; planted faults each fail it: a console error, a request to another port, a missing named control, a stale exception, a control pushed off screen, a 2:1 text colour, an unlabelled button, a wrong focus order, a state that never loads.
- **A2** With nothing planted it passes three times in a row on the runner, inside BC6's time.
- **A3** SP3's script gives numbers within 20% or 10 ms of each other, whichever is more, across three runs on Paril's PC.
- **A4** Neither package is in `app/package.json`, its lockfile or the built app.

## Calls for Paril (answered 23 Dec 2026 with the recommended option, but for CI-P1)

- **DP-P1 Two development packages:** `playwright-core` and `axe-core`, as in the table above. Without the first there are no browser checks in CI; without the second, labels and roles would need rules of our own. Recommended: yes to both.
- **CI-P1 When do the browser checks run in CI?** Answered by Paril, 23 Dec: not every time. They run daily and on demand (BC1), so no pull request takes longer (amends #101 and #251's "on every UI change").
- **SP-P1 Should CI check speed too?** (a) No: speed is measured on your PC, before each pull request that could change it. (b) Yes, in the daily run, against loose limits of three times the runner's usual. The runner's speed varies so much that it would catch only a collapse. Recommended: (a).

## Choices Fable settled, for Paril's veto

BC5, shots are kept but never compared; BC6's time (4 minutes, 10 with AC, 15 with the dream screens, 25 since issue 411) and one retry; the looks and themes in "How AC works"; the sizes in BC4; AC4's exceptions file; SP3's way of measuring; SP6's one run against the real app.
