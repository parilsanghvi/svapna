# UI-4 step 3, speed (SP): test cases

Test agent, 24 Dec 2026, for #252. Source: [ui4-limits-and-checks.md](ui4-limits-and-checks.md), "Speed (SP)" with "SP1's baseline" and "SP7's fix", and what the reviewer of the code asked for. Written before the step's code was read. Steps 1 and 2 have [their own cases](ui4-limits-and-checks-tests.md), U4-01 to U4-102; the ids go on from there.

Purpose: the page got faster by telling, copying and drawing less. A person must see, hear and find exactly what they did before. None of these cases measures time.

The tests: U4-103 to U4-116 in `app/src/tests/ui4-speed.test.tsx`; U4-117 to U4-119 in `scripts/tests/ui-speed-static.test.mjs`, which `static.ps1` runs.

## Conventions

- **[M]** a test of the store alone, without a page. **[C]** a test of the page in jsdom, on the fake relay. **[N]** a node test. **[S]** a static check. **[H]** by hand on Paril's PC.
- **A batch** is one delivery of events from the daemon. **A listener** is what the page gives the store to hear of changes.
- **The story** is a long chat with one of each: messages, streamed text, tool calls with results that fit and that fail, a retry, a permission asked and answered, one cancelled, a task that ends, a task with memories, a gate card and a review card. It has more than 200 rows.
- **SAME(a, b)**: the two stores hold the same state, and have asked the daemon for the same things in the same order.

## The page hears of a batch once (SP7a)

**U4-103 One batch, one telling** [M]
- Rows: a batch of 1 event; of 2; of 500; one with notes for two chats.
- Expect: the listener is told once each time. When it is told, the state holds the whole batch, never a part.
- Two batches one after the other are told twice.

**U4-104 A batch that changes nothing** [M]
- Rows: an empty one; events the chat already has; events of a chat that isn't open; a message the app doesn't know.
- Expect: the listener is told zero times, and the state is the same object.

**U4-105 A batch with an event that fails** [M]
- Setup: five events, the third of which makes the store throw.
- Expect: the listener is told once. The first two are kept. The failure isn't hidden: it comes out where it did before.
- Then one single change. Expect: it is told at once, so the store isn't stuck in its batch.
- Row: the first event fails. Expect: told zero times, and the next single change at once.

**U4-106 One batch or many, the same end** [M]
- Do: the story in one batch; each event in a batch of its own; cut at 20 random places, five times, from a printed seed.
- Expect: SAME for all three.
- Rows: a story with a gap in its numbers, so that the store asks again; one in which the chat is deleted half way; one in which the connection is lost and comes back.

**U4-107 A change made while the page is told** [M]
- Setup: a listener that changes the store when it is told.
- Expect: that change is told too, and nothing is lost or told for ever.

**U4-108 What a screen reader hears** [C]
- Rows, each in one batch: an error comes and goes again; an error comes and stays; a permission is asked; one is asked and answered.
- Expect: what the live region says after the batch is what it says after the same events one by one. The one difference is an error that is gone at the end: it isn't spoken, since it was never on the screen. No message of the daemon's makes an error come and go today, so the test puts it there by hand.

## A new row copies little (SP7b)

**U4-109 Every row is found, at each side of the border** [M]
- Rows: chats of 0, 1, 63, 64, 65, 128, 129 and 200 rows.
- Expect: that many rows, in order, none twice. A later event for the first row, the last one and each at 62 to 66 changes that row and adds none.

**U4-110 A row far back** [M]
- Setup: a message still open and a tool still running, then 100 more rows.
- Expect: later text goes to that message, and the tool's result to that call. No row is added, and no other row changes.

**U4-111 A task that ends far from its start** [M]
- Setup: a task's own rows, then 70 rows, then its end.
- Expect: the end is drawn once, with its result. What the end marks as settled further back is marked. Rows: 1, 62, 63, 64 and 65 rows before it. And a review card 70 answers below its task still shows that task's failed runs.

**U4-112 An earlier view stays as it was** [M]
- Do: keep the view at 10, 64 and 130 rows. Then add rows, and change old ones.
- Expect: each kept view still equals the copy taken of it, and still finds the rows it had and none that came later.

## The sidebar draws only what changed (SP7c)

**U4-113 A click draws the two groups concerned** [C]
- Setup: five projects with chats, the first one's chat open.
- Do: click a chat of the third.
- Expect: the first and the third group are drawn again, and the other three aren't. A click on another chat of the same project draws that group alone.
- Rows: the chat clicked has a finished dot, which goes; news of one chat, which draws its own group.

**U4-114 The open mark moves** [C]
- Expect: exactly one row is marked as open, in the right group, after a click in another group, in the same group, and after Ctrl+J.
- A folded group that holds the open chat says so, and stops saying it once another is open.

**U4-115 One menu at a time** [C]
- Do: open a chat's menu in one group, then one in another group.
- Expect: only the second is open. Esc closes it, and the focus is on its button.

**U4-116 What must still show without a click** [C]
- Rows: a minute passes, and the times change in every group; a chat in another group finishes, and its dot shows; it waits for the person, and that shows; the connection is lost, and what it disables is disabled in every group, and enabled once it is back; a chat in a group that isn't open gets a new name; a second group is folded and opened; a chat is added to another group and one is deleted; Settings and Memory of another project are opened, and their buttons are marked.
- Expect: each shows in the group it concerns, at once.

## The script (SP3 to SP5)

**U4-117 The percentile and the median** [N]
- Rows: 100 numbers from 1 to 100 in any order, 95th percentile 95; one number alone; all the same; 5 numbers, their median the third; numbers of which only 5 of 100 are slow, which the 95th percentile leaves out, and 6, which it doesn't.
- Expect: as listed. The list given isn't changed. An empty list never counts as fast.

**U4-118 The verdict** [N]
- Rows: under the limit; exactly at it; just above it, by 0.1 ms.
- Expect: met, met, missed. A miss is named with its number and its limit, and is never rounded into a pass. One miss among passes is a miss.
- The limits are SP2's: 50 ms, 100 ms three times, and 1 s.

**U4-119 Not in CI, not in the app** (SP5) [S]
- Expect: no workflow, `ci.ps1` or hook runs `ui-speed.mjs` or `ui-speed.ps1`. Nothing under `app/src` names the speed page, and the built app holds nothing of it.
- Planted: a step in `ci.ps1`; one in the workflow; an import in the app. Expect: this case fails.

**U4-120 The numbers hold** (A3) [H]
- Do: `ui-speed.ps1` three times on Paril's PC.
- Expect: under a minute each, and each number within 20% or 10 ms of the others, whichever is more.

## Not covered

- **Time.** The numbers are read off real runs, never asserted by a test.
- **The daemon and the window's own bridge** (SP6).
- **How often the browser paints.**
