# UI-4, automatic UI checks: test cases for step 1, the browser checks (written from the spec, before any code)

Test agent, 24 Dec 2026. Source: [ui4-limits-and-checks.md](ui4-limits-and-checks.md), BC1 to BC8, N1 to N3, A1, A2 and A4, with the reviewed coding plan for step 1 (#101). Also read: the rules it cites in [UI-1](ui1-app-fixes.md) and [UI-3](ui3-shared-parts.md), `ci.ps1`, `ci.yml`, the test harnesses, `ui-shots` and the preview page as they are on main. None of step 1's code was opened. AC (#251) and SP (#252) are later steps and get their own cases.

## Conventions

- **[N]** a node test that runs the checker on small pages in real Edge, or calls one of its parts. **[S]** a static check that reads repo files, `ci.ps1` and `ci.yml` among them. **[H]** by hand, or read off a real run on GitHub.
- **The checker** is `node scripts/tests/ui-checks.mjs [--only a,b] [--out folder]`. **The list** is `app/preview/states.ts`.
- **GOOD** is a small page that keeps every rule: a message box, Send, a column, a layout that turns narrow at NL1's limit, and the ready mark. A **planted** page is GOOD with one change.
- **The test's server** serves the planted pages and notes every load, with its time. It sends the app's real content policy unless a case says otherwise. **ELSEWHERE** is a second server on 127.0.0.1 at another port, which notes whatever reaches it.
- **Looks:** the seven of BC4.

| Layout | Text at 100% | Text doubled |
|---|---|---|
| wide | 1000x700, 1440x900, 2560x1440 | 2560x1440 |
| narrow | 720x480 | 720x480, 1000x700 |

- **FAILS(x)**: the exit code is 1, and the summary names the state, the theme, the look where the fault has one, and x. It names no other fault, and GOOD, run beside it, passes.
- Tests may shorten the 15 s limit and the deadline, and open 2 pages at once instead of 4 (Q1). The real values are checked in U4-13 and U4-30.
- Unless a case is about retries, a planted page is as broken the second time.

**Automated:** the [N] cases in `scripts/tests/ui-checks.test.mjs`, with the planted pages in `scripts/tests/ui-checks-pages/`; `node --test scripts/tests/ui-checks.test.mjs`. The [S] cases are in `scripts/tests/ui-checks-static.test.mjs`, which `scripts/tests/static.ps1` runs in every CI run and before a push, with two more there that ask `ci.ps1`'s own plan (U4-43) and `ci.yml`'s own condition (U4-47). Each [S] case also plants its faults, in the text it reads and never in a file. U4-02, 44 and 46 stay by hand: only a real run on GitHub shows them.

## How the planted faults get in

No fault, switch or test hook goes into the shipped app.

- The pages are files beside the tests, under `scripts/tests/`. The test hands them to the checker with a list of its own (Q1).
- "Fails, then passes": the test watches the browser that the checker launches, and tells a page how often its state was opened before. A page that mends is GOOD from its second try on.
- The React warning, a build that breaks and a changed config go into a temporary copy of the preview page's source, built by a copy of the checker.
- The motion checks run on the real preview page as built, with a planted script or style beside it.
- Faults in `ci.ps1`, `ci.yml` or the list are planted in a text copy that the static check is given.
- U4-49 checks that `app/src` knows nothing of all this.

## Nothing planted

**U4-01 GOOD passes** (BC1, A2) [N]
- Do: run GOOD as three states.
- Expect: exit code 0; three states in two themes are reported as run; nothing is retried. The checker's own work (doubling the text, taking shots) breaks no content policy.

**U4-02 The real page passes** (A2, BC6) [H]
- Do: three runs in a row on the runner from the "Run workflow" button.
- Expect: each passes, and the step takes under 4 minutes each time. The pull request links the three.

**U4-03 Two runs at once** (BC1) [N]
- Do: start two runs at the same moment.
- Expect: both pass. Each has its own port, and each server listens on 127.0.0.1 only.

## Planted faults, one case each (A1)

**U4-04 A console error** (BC3) [N]
- Rows: `console.error` before ready; one only after the first resize; one in dark only.
- Expect: FAILS with the message's text. The last row names dark and not light. A `console.warn` alone passes.

**U4-05 A page error** (BC3) [N]
- Rows: a thrown error; one thrown in a timer; a rejected promise that nobody handles.
- Expect: FAILS with the error's text.

**U4-06 A React warning** (BC3) [N]
- Setup: a list drawn without keys, built by the checker's own build step.
- Expect: FAILS with React's text. This also proves that the build is React's development build.

**U4-07 A request to another port** (BC1, N1) [N]

| Page | Policy | Expect |
|---|---|---|
| `fetch` to ELSEWHERE | none | FAILS, naming the address as refused |
| an image, a script, a frame and a `window.open` to ELSEWHERE, one page each | none | the same |
| `fetch` to `http://ipc.localhost`, which the app's policy allows | real | the same |
| `fetch` to ELSEWHERE | real | FAILS, as a refused request or as the policy's console error |
| an image from the page's own server | real | passes |

- In every row ELSEWHERE got nothing.

**U4-08 A WebSocket elsewhere** (BC1, N1) [N]
- Rows, with no policy: a socket to ELSEWHERE; one to another host's name (`svapna.invalid`, so that nobody real is ever asked).
- Expect: FAILS, naming the address. ELSEWHERE got no connection.

**U4-09 A missing named control** (BC2) [N]
- Rows: the control isn't on the page; it is there with `display: none`; with no size; under another element.
- Expect: FAILS with the control's name.

**U4-10 A control pushed off screen** (BC4, NL4, NC4) [N]
- Rows: Send below the bottom edge; Send half past the right edge in a box that hides its overflow; an unnamed button past the right edge.
- Expect: FAILS with the control and the look. An unnamed button further down a list that scrolls passes.

**U4-11 A sideways scroll** (BC4, LY1) [N]
- Rows: the page, the body, the main pane, the chat's list, the settings pane, the sidebar and a dialog, each 1 px too wide.
- Expect: FAILS, naming which one. A code box that scrolls inside itself passes (NL6).

**U4-12 A header out of its column** (BC4, LY2) [N]
- Setup: the header's content starts 3 px left of the column.
- Expect: FAILS at 1000x700 and 1440x900, and at 720x480, where the layout is narrow. At 1 px it passes.
- Row: `--content-width` isn't set. Expect: FAILS, saying so.

**U4-13 A state that never loads** (BC2) [N]
- Rows: the ready mark never comes; the page doesn't answer; the state's own action finds nothing to press.
- Expect: FAILS with the state's name and that it wasn't ready, or what the action missed. The other states still run. One run with the real limit gives up after 15 s, not before.

**U4-14 An unknown state name** (BC2, N2) [N]
- Do: build the real preview page and open it with a name that isn't in the list.
- Expect: the page throws an error with the name in it, never sets the ready mark, and doesn't show the default chat. The checker given that name FAILS.

**U4-15 An animation under reduced motion** (BC8) [N]
- Rows: an endless CSS animation; a long transition that starts on a resize; one on a pseudo-element; one started by script.
- Rows that are over before the first look: 120 ms as the page loads, by style and by script; the same on an element that is then taken away.
- Expect: FAILS with the element and the look. The same page with the animation off under `prefers-reduced-motion` passes.

**U4-16 A state left out by the deadline** (N2, BC6) [N]
- Setup: twelve states that take 3 s each and a deadline of 5 s.
- Expect: exit code 1 soon after 5 s. The summary names every state that didn't finish, those cut off half way included, and says that the deadline ended the run. No state is both passed and left out, and none is missing from the summary.

## The list

**U4-17 One list, both ways** (BC2, N2) [S]
- Expect: the preview page and the checker both import the list. Every state name the preview page compares with is in it, and so is every state `ui-shots.mjs` opens by a name written at the call.
- Planted: a state added to the preview page only; a name taken out of the list. Each fails with the name.

**U4-18 Nothing passes by matching nothing** (BC2) [N]
- Rows: an entry with no named controls; one that names controls for the wide layout only; an empty list.
- Expect: exit code not 0, with the entry named, before a page opens.

**U4-19 A control for one layout only** (BC2, BC4) [N]
- Setup: a control named for the wide layout only (Q3).
- Expect: missing in the narrow layout, it passes; missing in the wide one, FAILS.

## How a state is looked at

**U4-20 Every look happens** (BC4) [N]
- Rows: for each of the seven looks, a page whose Send is off screen in that look only.
- Expect: each FAILS, naming that look and no other.

**U4-21 Fresh loads** (BC4) [N]
- Expect: each state loads twice, once wide and once narrow; light and dark share the load (Paril, 24 Dec). A page that remembers having been wide, and is wrong when narrow because of it, passes.
- Rows: Send off screen only in light at the top, light at the end, dark at the top, dark at the end. Expect: each FAILS at all seven sizes, in that theme only.

**U4-22 Narrow or wide is asserted** (BC4) [N]
- Rows: a page that stays wide at 720x480; one that is narrow at 1000x700 with text at 100%; one that stays wide at 1000x700 with doubled text.
- Expect: FAILS, saying which layout it expected.

**U4-23 Ready, not a fixed wait** (BC2) [N]
- Rows: a page that is ready after 2 s and only then shows its control; one that settles its layout in the first frame after a resize, after the doubling, and after the state's action.
- Expect: each passes. The first is not looked at before it is ready.

**U4-24 The real page's ready mark** (BC2) [N]
- Do: open every state of the list on the real preview page.
- Expect: each gets ready within 15 s, `review-loading` too, whose answer never comes by design. When the mark is set, what the state's last timer brings is on the page.
- In the second after it, no text arrives and none in view goes. The chat's list may still drop rows far out of view.
- A page that crashes meanwhile is replaced and its state tried once more. A second crash fails the test, which still closes its browser and its server, so it ends.

**U4-25 The date stands still, timers don't** (BC8) [N]
- Setup: a page that throws if the date changes within a second, and gets ready from a timer.
- Expect: it passes, and two runs show the same date.

**U4-26 Service workers** (BC1) [N]
- Setup: a page that registers a worker which would answer in the server's place.
- Expect: the worker never runs.

**U4-27 The app's real content policy** (BC1) [N]
- Expect: the checker's own server sends exactly `csp` of `tauri.conf.json`, not `devCsp`. A page with an inline script FAILS.
- Do: change a copy of the config. Expect: the header follows it.

**U4-28 Four pages at most** (BC6) [N]
- Setup: six states that never get ready, with 2 pages asked for.
- Expect: two pages are open at most, and at some moment two are. The checker's own number is 4, and neither the command line nor the machine's cores change it.

## Retries (BC6)

The server's loads prove who ran again. "Fails" means in both themes, unless said.

**U4-29 The rules** [N]

| First run | Second try | Expect |
|---|---|---|
| 1 state fails | passes | exit code 0; the summary lists it as passed only on the second try |
| 1 state fails | fails | exit code 1; listed as failed, not as passed alone |
| 1 state fails, in dark only | passes | exit code 0; listed once |
| 5 states fail, 10 pages in all | 3 pass, 2 fail | exit code 1; the 3 and the 2 are listed apart |
| 5 states fail | all pass | exit code 0; all 5 are listed |
| 6 states fail | not run | exit code 1; no state is loaded again |

- A state is never tried a third time.

**U4-30 Alone, and inside the deadline** [N] [S]
- Do: two states that never get ready, twice.
- Expect: the second one's second try starts only after the first one's has ended.
- Do: let the deadline fall during a retry. Expect: exit code 1; the state stays failed, and any not tried again is named.
- [S] The 15 s and the deadline are fixed numbers in the checker. It has no option and reads no variable that could change them, and `ci.ps1` gives it nothing.

## The three motion checks (BC8, UI-3 IC4)

**U4-31 The real page** [N]
- Expect: with motion on, all three pass: a 200-turn chat opens and scrolls with no animation; a live card's button works in its first frame; a fold's line stays while it opens.

**U4-32 Alone** [N]
- Expect: the first motion page loads after every other page is done, and one ends before the next starts.

**U4-33 They can see an animation** [N]
- Rows: a page where the expected animation never comes; one that says it is hidden.
- Expect: the check FAILS, saying that it saw no animation or that the page wasn't visible. It doesn't pass for lack of movement.

**U4-34 A chat that animates** [N]
- Rows: an animation as the chat opens; one on a row that scrolling draws.
- Expect: FAILS.

**U4-35 A button that is dead at first** [N]
- Setup: a live card whose button takes no press until its fade ends.
- Expect: FAILS.

**U4-36 A fold's line that moves** [N]
- Rows: the line jumps for one frame and comes back; it ends up somewhere else; the fold never opens; the page draws only 4 frames.
- Expect: each FAILS with its own reason. A slow page that draws 5 frames with the line still passes.

## Running it, and what it leaves

**U4-37 Exit codes** (BC1, N2) [N]

| Run | Code |
|---|---|
| all pass, or pass on the second try | 0 |
| any fault, or the deadline | 1 |
| it can't start: no Edge, no `playwright-core`, the page doesn't build, an unknown option | not 0 (Q2), and the output says what is missing |

- After each, no Edge or server of this run is left. With no Edge, nothing is downloaded.

**U4-38 `--only`** (BC7) [N]
- Do: `--only a,b`. Expect: exactly those two run, in both themes at every look, and the summary counts two.
- Rows: a name that isn't in the list; one good and one wrong name; an empty value.
- Expect: exit code not 0 before a page opens, naming the wrong one. Never "0 states passed".

**U4-39 Edge dies half way** (N2) [N]
- Do: end this run's Edge while states are running.
- Expect: exit code 1 before the deadline, and every state that didn't finish is named.

**U4-40 What a passing run leaves** (BC5, BC6) [N]
- Expect: the summary has Edge's version, the number of states and the time taken. The folder has one shot per state and theme at 1000x700 with text at 100%, named after both.
- With `--out` the shots are there. Without it they are in a temporary folder that the last line names. The work tree is unchanged.

**U4-41 What a failing run leaves** (BC5) [N]
- Expect: the same, plus a shot of each failing look, named by state, theme, size and end (top or end of the list). A control unseen from both ends has a shot of each. A state that never got ready has a shot of what was there, named by its load (wide or narrow). A state that passed on the second try keeps the shot of its first failure. The summary points to them.
- An error text with `|`, a line break or HTML in it doesn't break the summary.

**U4-42 No pixel comparison** (BC5) [S]
- Expect: no photo or screenshot file (png, jpg, webp, gif, bmp) is under `scripts/`, and the checker writes its shots without reading or comparing one.

## CI

**U4-43 Which modes run it** (BC1, A1) [S]
- Expect: `ci.ps1` has one `ui` step, and only full mode can reach it: not `changed`, `hook`, `advisories` or `launcher`. It doesn't hang on the plan that a pull request falls back to when it fails closed. `ci.yml` calls the checker only through `ci.ps1`, and pull requests only with `-Mode changed`.
- Planted: the step under the plan's own switch; the step called from `ci.yml`. Each fails.

**U4-44 Real runs** (BC1, A1) [H]
- Expect, from the logs: the step is in a daily full run and in a manual one. It isn't in a pull request's run, nor in one that failed closed into running everything.

**U4-45 After the caches' go-ahead** (plan) [S]
- Expect: the `ui` step comes after the line that writes `build_ok=true`, and before the clean tree check. A failure stops `ci.ps1` with a code that isn't 0.

**U4-46 A failure is seen** (BC1, BC5) [H]
- Do: on a branch with a planted console error, press "Run workflow".
- Expect: the run fails at the `ui` step, the summary names the state, the shots can be downloaded, and the caches were saved. A failed run on main opens the issue as today; that is read off the first real one.

**U4-47 The shots are kept** (BC5) [S]
- Expect: `ci.yml` uploads the folder `ci.ps1` gives the checker, also when the step failed, and never in a pull request's run. The action is pinned by its full commit id. The folder is outside the work tree.

**U4-48 Neither package reaches the app** (N3, A4) [S], and [N] for the built page
- Expect: `playwright-core` and `axe-core` are not in `app/package.json`, its lockfile or any import under `app/`. After `vite build`, no file in `app/dist` holds either name.
- `scripts/package.json` names an exact version, its lockfile is committed and agrees, CI installs from the lockfile only, and `docs/versions.md` lists the version.

**U4-49 The shipped app knows nothing of the checks** (N3) [S], and [N] for the built page
- Expect: nothing under `app/src` imports the list, the preview page or a file of `scripts/`, or mentions the ready mark. `app/dist` holds no preview page, no list and no ready mark.

**U4-50 Nothing real is touched** (N1) [S]
- Expect: the checker starts only node, the build and Edge, with a fresh profile. It names no svapna program, no data folder and no key.

**U4-51 A file that reads the theme** (BC4) [N]
- Setup: a folder where a script, a style and a preview file mention `prefers-color-scheme` or `color-scheme`, beside `src/tokens.css` and a test that do too.
- Expect: `themeReaders` names the first three and not the last two, and names none in the real app.
- Do: plant one in the preview page. Expect: exit code 1, with the file in the summary.

**U4-52 A control that scrolls** (BC4, NL4) [N]
- Setup: a named button at the end of the chat's scrolling list.
- Expect: seen from the end only, it passes, also when it is drawn only there.
- Rows: covered at both ends; out of view from both; taller than the list; absent at both ends. Expect: FAILS.
- Rows: covered in dark only; absent in dark only; covered in light only. Expect: FAILS in that theme only; the other theme's result excuses nothing.

**U4-53 A control that doesn't scroll** (BC4, NL4) [N]
- Rows: the message box covered from the top only; from the end only; Send absent from the end only.
- Expect: each FAILS.
- Row: a button in a box that scrolls in a low window and not in a high one, covered from the end only. Expect: FAILS at the sizes where the box doesn't scroll, and only there.

**U4-54 A status line that stops short** (BC4, LY1) [N]
- Setup: a screen without a column.
- Rows: the line ends 10 px before the right edge; it starts 10 px in.
- Expect: FAILS with where it starts and ends. The same screen with a whole line passes.

**U4-55 A look waits for the page's answer** (BC4, BC6) [N]
- Setup: the page takes 40 ms for each frame, and Send goes off screen when the list is scrolled to its end.
- Expect: FAILS at the end in all seven sizes, light and dark, and never at the top. A look taken before the page has handled the scroll would miss some.

**U4-56 A feature check whose page crashed** (BC6) [N]
- Setup: `ui-shots.mjs` with four checks in place of its own: one crashes its page the first time, one every time, one finds a fault, one is slow.
- Expect: both that crashed run once more, after the slow one and alone. The first then passes, the second FAILS. The one with a fault runs once and FAILS. The last line and the summary name the two that were tried again.

## Not covered

- **AC and SP.** A1's stale exception, 2:1 text colour, unlabelled button and wrong focus order come with step 2; A3 with step 3.
- **A movement by script that is no animation**, such as a style changed frame by frame. The checks note animations and transitions only.
- **"No rule depends on a text's exact width"** (BC8): for the code's reviewer.
- **The real window:** WebView2 itself, the policy as Tauri rewrites it at build time, Windows scaling, and the daemon. The mock relay can also be wrong about the daemon.
- **What the shots look like.** Nobody is told to look at them.
- **The feature checks in `ui-shots.mjs`** run daily, not on a pull request, so one that goes stale shows up a day later.
- **A state name that `ui-shots.mjs` hands on through a list of its own** isn't read by U4-17. The preview page throws on it when the shot runs.
- **A screen nobody put in the preview page.** U4-17 compares the page and the list, not the app and the list.
- **The 4 minutes** are only read off real runs (U4-02). A node test on a busy PC would say nothing about the runner.

## Questions for the coder, answered 24 Dec 2026

- **Q1 How do the tests hand over their own pages?** `check` is exported and takes a folder to serve, the list, the policy, the motion checks, the number of pages, the 15 s limit and the deadline. `buildPreview`, `appPolicy` and `themeReaders` are exported too.
- **Q2 The code when it can't start:** whatever node gives an uncaught error, so "not 0".
- **Q3 Controls that depend on the look:** `show` names those of every size, `wide` those of the wide layout only.
- **Q4 Do the motion checks count as states?** Yes, for the five and the retry. They are named `motion-...`, and `--only` takes them.
- **Q5 The deadline:** 240 s from the start of `check`. The build comes before it and takes about a second.
- **Q6 Before or after the dependency checks?** After them, just before the clean tree check.
- **Q7 When do the [N] cases run?** Before a push that changes the checker, and daily outside the 4 minutes, never on a pull request.
