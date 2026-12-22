# Spec UI-4: speed limits and automatic UI checks

**Status:** planner draft, not yet approved by Paril. Base: `a678305`.

**Package:** batch 4 of 4 of the A+ plan's stages 1 and 2 ([plan](https://claude.ai/artifact/57YfnQH7fB4g2RKQGfC9QU)). **Issues:** #252, #101, #251. **Decided design:** Paril's calls on the plan, 22 Dec 2026. **Builds on:** `scripts/tests/ui-shots.ps1` and the preview page with its mock relay; [UI-1](ui1-app-fixes.md) and [UI-3](ui3-shared-parts.md), whose layout rules it checks.

## What this package delivers

- A measured baseline of the app's speed, then three limits it must keep.
- Every change to the app is checked in a real browser: it draws without errors, fits, reads and can be used from the keyboard.

It changes how we build svapna. Nothing here ships in the product, but for fixes the numbers call for.

## Where it lives

`scripts/tests/`, `scripts/ci.ps1`, `app/preview`, `docs/versions.md`; app code only for a fix. No Rust. V2.4 touches none of it.

## Browser checks (BC): #101

- **BC1 In CI** (amends P1.6's "end-to-end checks run on demand, not in CI", for these checks only; the real-window ones stay on demand). A new `ui` step in `scripts/ci.ps1` runs the preview page in the runner's own Edge, with the mock relay and no network. It runs when `app/src`, `app/preview`, the app's packages, `scripts/tests/ui-*` or `scripts/ci.ps1` change, and in the daily full run. Every request off localhost is refused and fails the state. A failure fails the one `ci` result.
- **BC2 The states** are those of `ui-shots.mjs` (50 today), each in light and dark. A new screen or card adds its state in the same pull request.
- **BC3 What fails:** a page error or console error, a layout rule (BC4), or an AC rule.
- **BC4 Layout rules:** UI-1 LY1 and UI-3 NL4. Each state loads once per theme, and that page is resized through 720x480, 1000x700, 1440x900 and 2560x1440, then 720x480 and 1000x700 with the root text size doubled; the rules run at each.
- **BC5 No pixel comparison.** Shots are kept with the run at 1000x700, and for any failure, for a person to look at; nothing compares them. An Edge or font update on the runner would otherwise fail pull requests that changed nothing.
- **BC6 Time.** The step ends within 4 minutes on the runner, with several pages at once. A state that fails is run once more alone, and the step's summary lists each state that passed only on its second try.
- **BC7 The same command locally.** `ui-shots.ps1` runs the same checks, for one state or all.
- **BC8 Nothing moves by chance.** Checks run with reduced motion and a fixed clock; one state runs with motion on, for UI-3 IC4. No rule depends on a text's exact width.

## Accessibility checks (AC): #251

- **AC1 Contrast.** The text and field-edge colour pairs are listed in one file and computed from `tokens.css` in both themes: 4.5:1 for text, 3:1 for field edges, icons and focus rings. Every colour token is in at least one pair, or the check fails.
- **AC2 On the page,** in every state: each control has a name, roles and states are valid, text meets its contrast as drawn. This uses `axe-core`'s WCAG 2.1 A and AA rules, at 720x480 and 1000x700. What it can't decide is listed, not failed.
- **AC3 Focus order.** At the same two sizes, Tab from the top reaches every drawn, enabled control exactly once in document order; the focused one is in view with a visible ring; nothing traps focus but an open dialog or the slid-over sidebar, which Esc leaves. No control has a positive `tabindex`.
- **AC4 No silent exceptions.** An exception names its state, rule and reason in one file. It starts empty.

## Speed (SP): #252

- **SP1 Baseline first.** Before any limit counts, one run on Paril's PC writes today's numbers into this spec: typing while an answer streams, a click on a tool line, a section and a chat row, and opening a 200-turn chat.
- **SP2 The limits** (Paril's plan), on Paril's PC with the release build of the page: a typed character shows within 50 ms while an answer streams; a click shows its result within 100 ms; a 200-turn chat opens within 1 s.
- **SP3 How it's measured.** From the key or mouse event to the next painted frame, by the browser's own event timing. The chat is made by a script: 200 turns, 2,000 rows, code blocks, tables and one 5,000-line diff. The stream sends 50 pieces a second. Typing and clicks take the 95th percentile of 100; opening takes the median of 5, and ends when the chat's last row is drawn.
- **SP4 On Paril's PC** `scripts/tests/ui-speed.ps1` runs it on demand, in under a minute, and its result goes in each pull request that touches the chat's list, the composer or the store.
- **SP5 In CI** the same script runs once and uses medians, since the runner is slow and noisy (Paril, 9 Dec). Its limits are three times the runner's own median over 10 baseline runs. A miss runs it up to twice more, and the best counts. It only reports until 20 runs in a row pass. It catches a collapse, not a drift.
- **SP6 What the page can't show.** The mock relay leaves out the daemon and the window's own bridge. One on-demand run against the real app, after the baseline, says whether they add anything worth measuring.
- **SP7 Fixes.** If the baseline misses a limit, the fix gets its own short spec. This one doesn't guess at causes.

## New development packages (DP-P1, for Paril)

| Package | For | Notes |
|---|---|---|
| `playwright-core` | driving Edge; today it is passed in by path | Apache-2.0; downloads no browser |
| `axe-core` | AC2 | MPL-2.0; used in tests, never shipped |

Both go in a `package.json` of their own under `scripts/`, never in `app/`, so they can't reach the shipped app. They are pinned at the version that is latest on the day, in `docs/versions.md`.

## Coding order

1. **SP1's baseline**: at any time, beside UI-1.
2. **BC**, with LY1 as its first layout rule, right after UI-1's first pull request.
3. **AC**, reporting only, then failing once UI-3 is in. The Memory page doesn't wait for this.
4. **SP5**, after the baseline.

## Must nots

- **N1** No check reaches the network, a model, or svapna's real data folder.
- **N2** No check is skipped quietly: a state that didn't run fails the step.
- **N3** Neither package is in the shipped app.

## Acceptance checks

- **A1** The step runs for a style change and not for a Rust-only one; planted faults each fail it: a console error, a request off localhost, a control pushed off screen, a 2:1 text colour, an unlabelled button, a wrong focus order, a state that never loads.
- **A2** With nothing planted it passes three times in a row on the runner, inside BC6's time.
- **A3** SP3's script gives numbers within 20% across three runs on Paril's PC.
- **A4** The built app holds neither package.

## Calls for Paril

- **DP-P1 Two development packages:** `playwright-core` and `axe-core`, as in the table above. Without the first there are no browser checks in CI; without the second, labels and roles would need rules of our own. Recommended: yes to both.

## Choices Fable settled, for Paril's veto

BC1's triggers; BC5, shots are kept but never compared; BC6's 4 minutes and one retry; the sizes in BC4; AC4's exceptions file; SP3's way of measuring; SP5's CI limits; SP6's one run against the real app.
