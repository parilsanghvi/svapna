# UI-4, automatic UI checks: test cases for step 1, the browser checks, and step 2, accessibility (written from the spec, before any code)

Test agent, 24 Dec 2026. Source: [ui4-limits-and-checks.md](ui4-limits-and-checks.md), BC1 to BC8, N1 to N3, A1, A2 and A4, with the reviewed coding plan for step 1 (#101). Also read: the rules it cites in [UI-1](ui1-app-fixes.md) and [UI-3](ui3-shared-parts.md), `ci.ps1`, `ci.yml`, the test harnesses, `ui-shots` and the preview page as they are on main. None of step 1's code was opened. Step 2, accessibility (AC1 to AC4, #251), has [its own section](#step-2-accessibility-ac), U4-57 to U4-102, U4-121 and U4-122, written the same way. SP (#252) is a later step and gets its own cases.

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
- Expect: each passes, and the step takes under 4 minutes each time, 10 from step 2 on (U4-94), 15 with the dream screens, 25 since issue 411. The pull request links the three.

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
- Expect: for the looks each state loads twice, once wide and once narrow; light and dark share the load (Paril, 24 Dec). Step 2 adds two loads for the tab walk (U4-87). A page that remembers having been wide, and is wrong when narrow because of it, passes.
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

## Step 2, accessibility (AC)

Written on 24 Dec 2026 from AC1 to AC4 and A1, before any of the step's code; step 1's checker and the app as they are were read. Changed the same day, once the code was there, where the spec's "How AC works" and the answers below say otherwise. Purpose: a person who uses only the keyboard, who uses a screen reader or who needs contrast can use every screen, and a fault that would shut them out can't slip in unnoticed.

- **The colour list** is `scripts/tests/ui-colours.json`: `pairs`, each with an `ink`, the grounds it is drawn `on`, the `least` ratio and what it is `for`; and `decoration`, each with a `token` and a `why`. A **colour token** is a custom property of `tokens.css` whose whole value is a colour. `colourFaults(css, list)` in `scripts/tests/ui-access.mjs` gives every fault of AC1.
- **The exceptions** are in `scripts/tests/ui-exceptions.json`, each with a `state`, a `rule` and a `reason`. `check()` takes them as `exceptions`, by default none.
- **Automated** in the same two files as step 1, with the planted pages in `scripts/tests/ui-checks-pages/preview/access.js`. The Tab key between the message box and a waiting card, and Esc on the first-run key card, are app tests: T-P2.6-99 to 103 in [p2.6-cards-tests.md](p2.6-cards-tests.md).
- **The looks of AC2** are the four sizes in light with text at 100%, for all of axe-core's rules, and two tall looks, 1,000 and 720 wide and as tall as the content, in light and in dark, for the contrast alone. A tall one reads "1000 wide, all of it, dark, …".
- **The looks of AC3** are 1000x700, 2560x1440 and 720x480 in light, and 1440x900 in dark.
- **A fault** reads "look, rule: what". For AC2 the rule is `axe-core`'s own id. For AC3 it is `tab-order`, `tab-trap`, `tab-view`, `tab-ring`, `tab-dialog` or `tab-index`. FAILS(rule) means FAILS with that rule and the control's name.
- **The tab walk** is AC3's check: a fresh load of its own per state and layout, and real presses of Tab.
- From this step GOOD also keeps the AC rules. When narrow it has a sidebar that slides over, with a button that opens it.
- A page planted for step 1 can break an AC rule too: a Send that is off screen is also out of view for the keyboard. Its case then asks for its own fault and allows that AC fault, but no other.

### The colours (AC1)

**U4-57 The real colours pass** (AC1) [S]
- Do: `colourFaults` on the real `tokens.css` and the real list.
- Expect: no fault.
- The list holds what UI-1 decided: `--border-field` at 3:1 and `--muted` at 4.5:1, both on `--bg`, `--panel` and `--surface-raised`; `--added` at 4.5:1 on `--panel`. It holds the colour that `--focus-ring` names, at 3:1 or more.
- Planted in a copy: `--focus-ring` drawn in `--border`. Expect: this case fails, since no pair covers it.

**U4-58 A pair that is too faint** (AC1, A1) [S]

| Ink on white | Ratio | At 4.5 | At 3 |
|---|---|---|---|
| `#b4b4b4` | 2.07 | fault | fault |
| `#777777` | 4.48 | fault | passes |
| `#767676` | 4.54 | passes | passes |
| `#959595` | 2.995 | fault | fault |
| `#949494` | 3.03 | passes | passes |

- A fault names the ink, the ground, the theme, the ratio and the least. A ratio just under the least isn't rounded up into looking like a pass.
- Rows: faint in light only; faint in dark only; dark changes the ground but not the ink; one faint ground among three good ones. Expect: a fault for that theme and ground only.
- Two faint pairs give two faults, not the first alone.

**U4-59 Every colour token is listed** (AC1) [S]
- Rows: a new token in both themes; one that only the dark block declares; one written as a short hex, as `rgb()`, as `hsl()`, as a colour's name. Expect: a fault with the token's name.
- Rows: a listed ink, a listed ground and a listed decoration that `tokens.css` no longer has. Expect: a fault with its name.
- A token that is only a ground counts as listed.
- No fault for what is not a colour (`--focus-ring`, `--shadow-card`, sizes, fonts, times), nor for a token inside a comment.

**U4-60 Decoration needs a reason** (AC1) [S]
- Rows: no `why`; an empty one; one of spaces. Expect: a fault with the token's name.
- Row: a token that is both in a pair as ink and decoration. Expect: a fault.
- The real list's decoration is `--border` and `--scrim`, and nothing else. Planted: `--muted` moved there. Expect: this case fails, so nobody silences a faint text by calling it decoration.

**U4-61 The list can't be made to check nothing** (AC1) [S]
- Rows: a pair with an empty `on`; one with no `least`; a `least` of 2, and of "4.5" as text; one without `for`; a `tokens.css` in which no colour token is found.
- Expect: a fault each time.

**U4-62 Colours that can't be taken as they are** (AC1) [S]
- Row: an ink of `rgb(0 0 0 / 50%)` on white. Expect: judged as it is drawn, 4.0 or just under, so a fault at 4.5 and none at 3.
- Rows: a ground that is see-through; a listed colour in a notation the check can't read. Expect: a fault that says so, never a pass.

**U4-63 One list, and it is really used** (AC1, A1) [S], and [N] for the last
- Expect: UI-1's own colour test (U1-12) takes its pairs from the same file and holds no ratio of its own.
- `ui-access.mjs` loads without `playwright-core` and `axe-core`, so the colours are also checked in a pull request's run, where neither is installed.
- Do: run the command in a copy of the checker whose `tokens.css` has a 2:1 text colour. Expect: exit code 1, and the summary names the token.

### On the page (AC2)

**U4-64 Text that is too faint as drawn** (AC2, A1) [N]
- Rows: a line at 2:1; one just under 4.5:1; a good colour drawn at half opacity; a faint line further down a list that scrolls; faint text in an open dialog.
- Expect: FAILS(color-contrast).
- Rows: text at 3.4:1 in the normal size. Expect: FAILS. The same colour as large text, for which 3:1 is enough. Expect: passes.

**U4-65 Every look is checked** (AC2) [N]
- Rows: for each of the four sizes, a line that is faint at that size only; one faint in dark only; one in light only.
- Expect: each FAILS(color-contrast), naming that size or that theme and no other. Dark is named by the two tall looks.
- Row: a faint line far down the list, out of view at every size. Expect: FAILS(color-contrast) in both tall looks and both themes, and at no size.

**U4-66 A control without a name** (AC2, A1) [N]
- Rows: an empty button; a button with only a hidden icon; a text field, a choice box and a tick box without a label; a link without text; a picture without a text.
- Expect: FAILS with `axe-core`'s rule for it (`button-name` for the first two).
- An icon button with an `aria-label` passes.

**U4-67 Roles and states** (AC2) [N]
- Rows: a role that doesn't exist; a state that doesn't exist (`aria-chekced`); a state with an impossible value; a tick box role that doesn't say whether it is ticked; a list role without its items; a button inside a part that is hidden from screen readers.
- Expect: FAILS with the rule for it.

**U4-68 Only WCAG 2.1 A and AA** (AC2) [N]
- Rows: a heading level left out, which is only advice; two tiny buttons side by side, which is a rule of WCAG 2.2; a faint disabled button; a faint text that isn't displayed.
- Expect: each passes.

**U4-69 What can't be decided is listed** (AC2) [N]
- Setup: text over a picture.
- Expect: exit code 0, and a line that starts with UNSURE and names the state, the rule and the element. It comes once per state and rule, not once per look. The state isn't tried again.
- Row: the same page with an unlabelled button too. Expect: FAILS(button-name), and the UNSURE line is still there.
- Row: GOOD alone. Expect: no UNSURE line.

**U4-70 The content policy stays as strict** (AC2) [N]
- Setup: the app's real policy.
- Expect: GOOD passes, and a page with an unlabelled button FAILS, so the rules did run under it. The header still equals `csp` of `tauri.conf.json`. The checker opens no page that may bypass its policy, and a page with an inline script still FAILS.
- Row: a page on which `axe-core` can't start. Expect: FAILS, saying so. It never passes because nothing was looked at.

**U4-71 It only looks** (AC2, AC3) [N]
- Setup: a page that logs an error when focus moves.
- Expect: no such error in the loads of the looks. The tab walk is on a load of its own.

### From the keyboard (AC3)

**U4-72 A good page raises no alarm** (AC3) [N]
- Setup: GOOD with one of each: a link, a tick box, a choice box, a `<summary>`, a code box that scrolls and has nothing to press in it, a skip link that shows itself on focus, a Copy button that is clear until focus.
- And with what is no stop: a disabled button, a disabled group of fields, a part that is `inert`, one that isn't displayed, one that is `visibility: hidden`, the inside of a closed `<details>`, a heading with `tabindex="-1"`.
- Expect: it passes at every look.

**U4-73 A wrong order** (AC3, A1) [N]
- Rows: a script that swaps two stops; one that starts the page in the middle; one that goes back to the second stop, not the first, after the last.
- Expect: FAILS(tab-order), naming the control that came and the one that was due.

**U4-74 A stop reached twice or never** (AC3) [N]
- Rows: a script that jumps over a button; one that goes back once to an earlier stop; an element with a button's role that takes no focus at all; focus that falls to nothing half way.
- Expect: FAILS(tab-order), naming the control.

**U4-75 A trap** (AC3) [N]
- Rows: a field that keeps Tab for itself; two buttons that send focus to each other; the last stop, which doesn't let go, so nothing wraps.
- Expect: FAILS(tab-trap), naming where focus stuck. The stops behind it aren't each named as never reached.

**U4-76 One stop for a group** (AC3) [N]
- Rows that pass: a radio group with its second choice picked; one with none picked; two groups side by side; a group with a disabled choice; a tree moved through by arrows, whose active row is not the first.
- Rows that FAIL(tab-order): a tree where every row is a stop; a tree where no row is; a radio group that Tab jumps over.

**U4-77 Shift+Tab in the message box** (AC3, P2.6 M1) [N]
- Setup: a message box that takes Shift+Tab to change the mode.
- Expect: it passes, and the mode is the same after the walk.
- Row: a message box that takes Tab too. Expect: FAILS(tab-trap).

**U4-78 Focus out of view** (AC3) [N]
- Rows: a focused button that is off screen; one that its box cuts off; one under a bar pinned at the bottom of the list; one that stays clear on focus.
- Expect: FAILS(tab-view).
- Row: a button whose lower half is under such a bar. Expect: FAILS, since its ring can't be whole. (Q23)
- Row: a button far down a list, which the browser scrolls into view on focus. Expect: passes.

**U4-79 The ring** (AC3) [N]
- Rows: no outline; a clear outline; an outline in the colour of what is behind it; a ring cut off on one side by its box; one cut off on every side by a box of the control's own size; one cut off by the window's edge; an outline that is there without the focus too, on the control or on the box around it; a ring missing in dark only.
- Expect: FAILS(tab-ring). The last names 1440x900 dark, and no look in light.

**U4-80 Rings the app draws in other ways** (AC3) [N]
- Rows: a ring inside the control's edge; a tree row that rings its inner part; a message box whose surrounding box changes its edge; a ring that shows only for the keyboard, not for a click.
- Expect: each passes.
- Row: the surrounding box doesn't change either. Expect: FAILS(tab-ring).

**U4-81 An open dialog holds the keyboard** (AC3) [N]
- Rows that pass: a native modal dialog with three controls; one with one control; two dialogs, where only the top one is walked.
- Row: Tab reaches the page behind the dialog. Expect: FAILS(tab-dialog).
- Row: Tab jumps over one of the dialog's own controls. Expect: FAILS(tab-order).

**U4-82 Esc leaves a dialog** (AC3) [N]
- Rows that pass: Esc closes it and the button that opened it has focus; that button is gone and the message box has focus; of two dialogs Esc closes the top one, and focus is in the other.
- Rows: Esc does nothing; it closes and nothing has focus; focus goes to a control that isn't displayed; one Esc closes both.
- Expect: FAILS(tab-dialog).

**U4-83 A dialog that can't be dismissed** (AC3, P2.6 U3) [N]
- Setup: a dialog that says so with `closedby="none"`.
- Rows: Esc leaves it open with focus inside. Expect: passes.
- Rows: Esc closes it; it stays, but focus leaves it. Expect: FAILS(tab-dialog).

**U4-84 The slid-over sidebar** (AC3, UI-3 NL2 and NL2a) [N]
- Expect: in the narrow layout GOOD's sidebar is opened, walked and left by Esc, and its button has focus again. In the wide layout nothing slides over and nothing is asked.
- Rows: the page under it can still be reached; the status line can; Esc doesn't close it; it closes and focus is lost; focus goes to another control than its button.
- Expect: FAILS(tab-dialog) at the narrow looks only.

**U4-85 A positive `tabindex`** (AC3) [N]
- Rows: on the third control, which also spoils the order; on the first, which spoils nothing.
- Expect: FAILS(tab-index), the first row with `tab-order` as well. A `tabindex` of 0 or -1 passes.

**U4-86 A long chat** (AC3) [N]
- Setup: a list of 200 rows with a button each, which draws only the rows near the view.
- Expect: it passes. The rows on screen are walked, and those that scrolling draws may be too.
- Row: a button in a row on screen that Tab jumps over. Expect: FAILS(tab-order).

**U4-87 Every size, on a fresh load** (AC3) [N]
- Rows: for each of the four sizes, a trap at that size only, and a missing ring at that size only. Expect: FAILS(tab-trap) or FAILS(tab-ring), naming that size with its theme and no other.
- Expect: with the tab walk each state loads four times, twice for the looks and twice for the walk.

**U4-88 The walk always ends** (AC3, N2) [N]
- Rows: a page that adds a new button at every focus; a button that takes itself away on focus.
- Expect: FAILS, naming the state, long before the deadline. The states beside it still run and pass.

### No silent exceptions (AC4)

**U4-89 An exception excuses its own fault only** (AC4) [N]
- Setup: an unlabelled button in state a, with an exception for a and `button-name`.
- Expect: exit code 0. The summary lists the exception in use, with its reason and what it excused.
- Rows: the same fault in state b; a faint text in a as well; a console error in a as well; a control pushed off screen in a. Expect: FAILS with that fault, and the excused one isn't among the failures.
- Row: an exception for a rule of AC3, such as `tab-ring`. Expect: it works the same.

**U4-90 An entry that is itself wrong** (AC4) [N]
- Rows: no reason; an empty one; one of spaces; no rule; no state; a state that isn't in the list; `*` as the state.
- Expect: exit code not 0, naming the entry and what is wrong with it. It excuses nothing.

**U4-91 A stale exception** (AC4, A1) [N]
- Rows: the fault is gone; the state has a fault, but of another rule; the rule's name is mistyped; the rule is no AC rule.
- Expect: exit code 1, naming the entry as stale.
- Row: the fault is there in dark at one size only. Expect: not stale.

**U4-92 An exception for a state that wasn't looked at** (AC4, BC7) [N]
- Rows: `--only a` with an exception for b, which is in the list. Expect: passes, with no word of b.
- Rows: `--only a` with a stale exception for a; with one for a state that isn't in the list. Expect: exit code not 0.
- Rows: the exception's state never got ready; the deadline cut it off. Expect: FAILS for that, and the entry isn't called stale.

**U4-93 The real file** (AC4) [S], and [N] for the last
- Expect: it is a list, and each entry has a known state, a rule and a reason. It is empty when step 2 is merged; the pull request shows that.
- Do: run the command in a copy of the checker with a stale entry in the file, and in one without the file. Expect: exit code not 0 both times, so the command does read it.

### All of it together

**U4-94 The real page passes** (A2) [N], and [H] for the time
- Do: every state of the list on the real preview page, with the real exceptions.
- Expect: no fault. A state that opens a dialog, a narrow one with its sidebar, the tree of the Memory page, a radio group and the long chat are among those walked.
- By hand: the three runs of U4-02 again, now with AC in them, each under 10 minutes (15 since the dream screens, 25 since issue 411).

**U4-95 AC faults and the second try** (BC6) [N]
- Rows: a trap that is gone on the second try, which is listed as passed only alone; six states with an unlabelled button, of which none is loaded again.

**U4-96 A fault can't hide behind others** (AC2, AC3) [N]
- Setup: a state with a console error, a faint line, an unlabelled button and a missing ring, each at every look.
- Expect: the summary names each of the four at least once, with its control. A shot of a failing look is kept.

### Added once the code was there

**U4-97 A scrolling box that Tab can't reach** (AC3) [N]
- Setup: axe-core's own rule for this is left out, since the walk covers it.
- Rows: a script that jumps over a code box that scrolls; such a box with `tabindex="-1"`, which takes it out of the order. Nothing in the box can take the focus.
- Expect: FAILS(tab-order), naming the box.

**U4-98 What is left out is said** (AC2) [N]
- Expect: every run prints one `LEFT OUT` line for `scrollable-region-focusable` and one for `label-content-name-mismatch` on tree rows, each with its reason, also when all is well.
- Rows: a tree row whose name lacks the text it shows. Expect: passes. A button with the same fault. Expect: FAILS(label-content-name-mismatch).

**U4-99 A page with many stops** (AC3) [N]
- Rows: 150 stops; 151; 205. Expect: no word about the first; `CUT <state>: Tab walked 75 of N stops` for the other two.
- Rows, on 205 stops: a fault at the first stop; at the 59th; the 60th; the 15th from the end; the 14th from the end; the last. Each as a missing ring; those at the seams also as a ring that can't be told from its ground, and as a control that can't be seen. Expect: each FAILS.
- Row: a fault at the 101st. Expect: passes, with the CUT line that says why.

### Where a chat opens

Fixed on 24 Dec 2026 (62a584d9). App tests, in `app/src/tests/ui4-open.test.tsx`.

**U4-100 A chat opens at its end** [app test]
- Setup: two chats of 150 answers. In the first, one of: scroll up; open a tool line; open a section of a review.
- Do: go to the other chat, whose rows arrive once it is shown.
- Expect: its last row shows, not its first. Going back to the first chat shows that one's last row too.

**U4-101 Ctrl+J still goes to the card** [app test]
- Setup: as U4-100, after each of the three, with a permission card waiting at the end of the other chat.
- Expect: Ctrl+J opens that chat with its card in view.

**U4-102 Back from a memory still goes to the link** (M5 TL3) [app test]
- Expect: Back returns to the link that opened the memory, with the focus on it, also far above the end of a long chat. T-M5-155 in `m5-tasks.test.tsx` has these rows.

### A long command in a low window

Fixed on 24 Dec 2026 (a97db481). U4-103 to U4-120 are the speed cases, in `ui4-speed-tests.md`.

**U4-121 The command box fits above the pinned buttons** [N]
- Setup: the real page's `ask-tall`, with the focus on the command. Sizes: 1440x900 and 1000x700; 720x480; 1000x700 and 720x480 with doubled text, which the Tab walk doesn't have.
- Expect: the box's middle and both its ends are in view at every size. It is 320 px high at the first two, as before, and lower at the others, but never lower than four lines.
- Planted: 320 px at 720x480. Expect: it is partly under the buttons.

### Held changes on the Memory page

Fixed on 24 Dec 2026 (69e91a99). App tests, in `app/src/tests/ui4-held.test.tsx`.

**U4-122 A diff that arrives draws only its own change again** [app test]
- Setup: 25 held changes, of which the first 20 are read by themselves, in turn.
- Do: open the 23rd, and let its diff arrive later. Expect: only that row is drawn again, both times, and it shows its diff.
- Do: let the first diffs arrive one by one. Expect: each draws its own row and the next one, whose reading starts.
- Do: with a row whose diff failed, lose the connection and get it back. Expect: the row's Try again is off and names why, then is on again and reads the diff.

### Questions for the coder, step 2

Q8 to Q22 were answered on 24 Dec 2026: the assumed answers below stand, with the changes in brackets. Q23 too.

- **Q8 Where does AC1 run?** In `static.ps1`, so in every CI run, and at the start of the command, so that it fails the `ui` step (A1). (U4-63)
- **Q9 Which looks does AC2 have?** All seven of BC4, in both themes, at the top and at the end. The spec says "the four sizes"; doubled text is included. [Changed: the four sizes with text at 100%, in light, and the contrast in both themes in two tall looks.] (U4-65)
- **Q10 Does the tab walk look at both themes?** The order once, the ring in both, since a style can take the ring away in dark only. [Changed: light at 1000x700, 2560x1440 and 720x480, dark at 1440x900, for the order and the ring alike.] (U4-79)
- **Q11 What is a ring?** Any change that focus makes to an outline, an edge or a shadow, on the control, on the part that surrounds it or on its inner part. The message box today only changes its box's edge. (U4-80)
- **Q12 Is the confirmation in the page a dialog?** The alert in the page (`role="alertdialog"`, not modal) is walked as a part of the page. The rule covers modal dialogs, any other `role="dialog"`, and the sidebar. (U4-81)
- **Q13 Where must focus go after Esc?** For the sidebar, to the button that opened it. For a dialog, to its opener if that is still there and known, otherwise to a control that is in view, never to nothing. [It may also be the page's heading.] (U4-82)
- **Q14 How is a dialog known as one that can't be dismissed?** By `closedby="none"`, as P2.6 U3 sets it. A dialog that ignores Esc without it fails. (U4-83)
- **Q15 In which states is the sidebar opened?** In every narrow state where nothing modal is open. If its button isn't there, the state fails. (U4-84)
- **Q16 Is an element with a control's role that takes no focus a stop?** Yes, one that is never reached. A row of a tree or a list that arrows move through is not. (U4-74, U4-76)
- **Q17 What if a listed colour is another token (`var(--text)`)?** It counts as a colour token, with the value it stands for, so that a second name can't escape the list. The definition above doesn't say. (no row until answered)
- **Q18 Which `least` may a pair have?** 3 or 4.5 and nothing else. (U4-61)
- **Q19 Does a wrong entry stop the run before a page opens?** Either way is fine for the cases, as long as the run fails and names it. [Before a page opens.] (U4-90)
- **Q20 One exception, how much?** Its rule in its state, at every look and for every control, since AC4 names no control. The summary lists what it excused, so a second fault under it can be seen. (U4-89)
- **Q21 The summary shows three faults per state today.** With AC it names each broken rule at least once. (U4-96)
- **Q22 Does AC only report at first?** No. UI-3 is in, so it fails from the start, as the spec's coding order says.
- **Q23 Is a control that something half covers in view?** No: the spec asks for a ring that isn't cut off, and a covered half has none to see. (U4-78)

### Not covered in step 2

- **The Tab walk with doubled text,** and the ring in dark at the three sizes that are walked in light.
- **The middle of a page with more than 150 stops.** Its CUT line says so.
- **A real screen reader.** The rules check names, roles and states, not whether what is read out makes sense.
- **Colours on hover and on focus,** other than the ring, and Windows high contrast.
- **A placeholder's contrast as drawn.** The pair of `--muted` covers the token (UI-1 CO2).
- **An edge or icon drawn in the wrong token.** `axe-core` judges text only, and AC1 judges the token, not where it is used.
- **An order that differs from what the eye sees,** when a style moves a control. The rule is document order.
- **Shift+Tab** backwards through the page, and what the arrow keys do inside a group.
- **Something that only a click works on** and that has no role. No rule can see it.
- **Rows of a long chat that aren't drawn.**

## Not covered

- **SP.** A3 comes with step 3. A1's stale exception, 2:1 text colour, unlabelled button and wrong focus order are in step 2 (U4-91, 58, 63, 64, 66 and 73), and what that step leaves out is listed there.
- **A movement by script that is no animation**, such as a style changed frame by frame. The checks note animations and transitions only.
- **"No rule depends on a text's exact width"** (BC8): for the code's reviewer.
- **The real window:** WebView2 itself, the policy as Tauri rewrites it at build time, Windows scaling, and the daemon. The mock relay can also be wrong about the daemon.
- **What the shots look like.** Nobody is told to look at them.
- **The feature checks in `ui-shots.mjs`** run daily, not on a pull request, so one that goes stale shows up a day later.
- **A state name that `ui-shots.mjs` hands on through a list of its own** isn't read by U4-17. The preview page throws on it when the shot runs.
- **A screen nobody put in the preview page.** U4-17 compares the page and the list, not the app and the list.
- **The 4 minutes** are only read off real runs (U4-02). A node test on a busy PC would say nothing about the runner.

## Questions for the coder, step 1, answered 24 Dec 2026

- **Q1 How do the tests hand over their own pages?** `check` is exported and takes a folder to serve, the list, the policy, the motion checks, the number of pages, the 15 s limit and the deadline. `buildPreview`, `appPolicy` and `themeReaders` are exported too.
- **Q2 The code when it can't start:** whatever node gives an uncaught error, so "not 0".
- **Q3 Controls that depend on the look:** `show` names those of every size, `wide` those of the wide layout only.
- **Q4 Do the motion checks count as states?** Yes, for the five and the retry. They are named `motion-...`, and `--only` takes them.
- **Q5 The deadline:** 240 s from the start of `check`, 10 minutes from step 2 on, 15 since the dream screens (Paril, 28 Dec 2026), 25 since issue 411 (1 Jan 2027: 221 states ran into the 15 minutes on a slow runner). The build comes before it and takes about a second.
- **Q6 Before or after the dependency checks?** After them, just before the clean tree check.
- **Q7 When do the [N] cases run?** Before a push that changes the checker, and daily outside the 4 minutes, never on a pull request. Since 27 Dec 2026 a full run on GitHub runs them only when a checker file changed or in the week's first full run, and only U4-56 when `ui-shots.mjs` alone changed (P1.0 C24.35, T-P1.0-456 to 459).
