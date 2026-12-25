// @vitest-environment jsdom
// The lines about what svapna picked up from the user's folder or couldn't (T-CU-59, 60, 63, 65), written by the test agent from catch-up-tests.md.
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { CatchUpSkipReason } from "../generated/CatchUpSkipReason";
import type { ChatEvent } from "../generated/ChatEvent";
import type { CopySkipReason } from "../generated/CopySkipReason";
import {
  AT,
  FOLDER,
  MAIN,
  NO_BRANCH,
  NOW,
  REVIEW,
  X,
  away,
  brought,
  button,
  buttons,
  caughtUp,
  count,
  events,
  finished,
  held,
  listen,
  must,
  noWireWords,
  openStored,
  page,
  press,
  runs,
  slotWith,
  slots,
  user,
  words,
  workspace,
} from "./catch-up-fixtures";
import {
  composer,
  openChat,
  push,
  rpcError,
  settle,
  stateChanged,
  type,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const PICKED = "Picked up";
const CHECKING = `Checking ${FOLDER} for changes…`;
const LONG = `src/${"deep-folder-name/".repeat(12)}`.slice(0, 194) + "end.ts";

const MIXED = caughtUp({
  added: ["src/new.txt"],
  changed: ["src/a.txt"],
  deleted: ["src/c.txt"],
});

const numbered = (n: number): string[] =>
  Array.from({ length: n }, (_, i) => `src/f${String(i).padStart(3, "0")}.ts`);

function listed(): string[] {
  return Array.from(slotWith(PICKED).querySelectorAll("li"), words);
}

async function unfold(): Promise<void> {
  await press(must(slotWith(PICKED).querySelector("button")));
}

describe("T-CU-59 the quiet line and its list", () => {
  test.each<[string, ChatEvent, string]>([
    [
      "changed, added and deleted",
      MIXED,
      `Picked up 3 files that changed in ${FOLDER}`,
    ],
    [
      "one file",
      caughtUp({ deleted: ["a.txt"] }),
      `Picked up 1 file that changed in ${FOLDER}`,
    ],
    [
      "after a move",
      caughtUp({ changed: numbered(214) }, { movedTo: X }),
      "Picked up 214 files from feature-x",
    ],
    [
      "one file after a move",
      caughtUp({ changed: ["a.txt"] }, { movedTo: X }),
      "Picked up 1 file from feature-x",
    ],
    [
      "after a move to no branch",
      caughtUp({ changed: numbered(2) }, { movedTo: NO_BRANCH }),
      "Picked up 2 files from commit 1a2b3c4",
    ],
    [
      "more than the lists hold",
      caughtUp({ changed: numbered(500) }, { totals: { changed: 700 } }),
      `Picked up 700 files that changed in ${FOLDER}`,
    ],
  ])("%s", async (_, event, line) => {
    await openStored([event, user("u1"), runs("t1")]);
    const [first, second] = slots();
    expect(words(first)).toBe(line);
    expect(words(second)).toContain("ask u1");
    const fold = must(first?.querySelector("button"));
    expect(fold.getAttribute("aria-expanded")).toBe("false");
    expect(first?.querySelectorAll("li")).toHaveLength(0);
  });

  test("opened: the rows of all three lists in path order, each with its word, and nothing else", async () => {
    await openStored([MIXED, user("u1"), runs("t1")]);
    await unfold();
    expect(listed()).toEqual([
      "src/a.txt · changed",
      "src/c.txt · deleted",
      "src/new.txt · new",
    ]);
    expect(page()).not.toContain("Not copied in");
    expect(page()).not.toMatch(/Show \d+ more|and \d+ more/);
    await unfold();
    expect(listed()).toEqual([]);
  });

  test("24 files: ten rows, then the other 14", async () => {
    await openStored([caughtUp({ changed: numbered(24) }), user("u1")]);
    await unfold();
    expect(listed()).toEqual(
      numbered(24)
        .slice(0, 10)
        .map((p) => `${p} · changed`),
    );
    await press(button("Show 14 more"));
    expect(listed()).toEqual(numbered(24).map((p) => `${p} · changed`));
    expect(page()).not.toContain("Show 14 more");
  });

  test("10 files: no button", async () => {
    await openStored([caughtUp({ added: numbered(10) }), user("u1")]);
    await unfold();
    expect(listed()).toHaveLength(10);
    expect(page()).not.toMatch(/Show \d+ more/);
  });

  test("what the record doesn't list, then the left-out files with a plain reason, then the rest of those", async () => {
    const reasons: CopySkipReason[] = [
      "secret",
      "link",
      "hardLink",
      "nestedRepo",
      "submodule",
      "locked",
      "onlineOnly",
      "sizeCap",
      "ioError",
      "copiedItem",
    ];
    await openStored([
      caughtUp(
        { changed: numbered(500) },
        {
          totals: { changed: 712, leftOut: 15 },
          leftOut: reasons.map((reason) => ({ path: `out/${reason}`, reason })),
        },
      ),
      user("u1"),
    ]);
    await unfold();
    await press(button("Show 490 more"));
    const text = words(slotWith(PICKED));
    const order = [
      "src/f499.ts · changed",
      "and 212 more changed files",
      "Not copied in:",
      "out/secret",
      "out/copiedItem",
      "and 5 more not copied in",
    ].map((part) => text.indexOf(part));
    expect(order).not.toContain(-1);
    expect(order).toEqual([...order].sort((a, b) => a - b));
    const why = listed()
      .slice(500)
      .map((row) => row.split(" · "));
    expect(why.map(([path]) => path)).toEqual(reasons.map((r) => `out/${r}`));
    const said = why.map(([, reason]) => must(reason));
    expect(new Set(said).size).toBe(reasons.length);
    for (const reason of said) {
      expect(reason).toMatch(/^[a-z][a-z0-9 ,'-]+( MB limit)?$/);
      expect(reason).not.toMatch(/[a-z][A-Z]/);
    }
  });

  test("a stored replay gives the same rows as the live events", async () => {
    const all = [
      MIXED,
      user("u1"),
      runs("t1"),
      finished("t1"),
      brought(["t1"]),
      skipped("locked", { paths: ["b.txt"] }),
      user("u2"),
      runs("t2"),
      finished("t2"),
      brought(["t2"]),
      away(),
      user("u3"),
    ];
    const live = await openStored([]);
    for (const [i, event] of all.entries()) {
      await push(live, events([event], i + 1));
    }
    const rows = must(live.store.getSnapshot().views.c1).rows;
    const shown = slots().map(words);
    expect(shown.some((t) => t.startsWith(PICKED))).toBe(true);
    document.body.innerHTML = "";
    const stored = await openStored(all);
    expect(must(stored.store.getSnapshot().views.c1).rows).toEqual(rows);
    expect(slots().map(words)).toEqual(shown);
  });

  test("the notes for the model add no row", async () => {
    const note = (kind: "caughtUp" | "folderBranch"): ChatEvent => ({
      type: "harnessNote",
      taskId: "t1",
      kind,
      text: "[svapna harness note, not from the user] words for the model",
    });
    await openStored([
      note("caughtUp"),
      MIXED,
      note("folderBranch"),
      user("u1"),
    ]);
    expect(slots()).toHaveLength(2);
    expect(page()).not.toContain("words for the model");
  });
});

describe("T-CU-60 while svapna looks", () => {
  const looking = (catchingUp: boolean) =>
    workspace({ chatBranch: MAIN, catchingUp });

  test("over a second: one line where the thinking line goes, with Stop, until the look ends", async () => {
    const s = await openStored([user("u1"), runs("t1"), finished("t1")]);
    await push(s, [looking(false)]);
    const send = s.fr.hold("chat.send");
    type(composer(), "next");
    fireEvent.keyDown(composer(), { key: "Enter" });
    await settle();
    expect(page()).not.toContain("Checking");
    expect(buttons("Stop")).toHaveLength(0);
    await push(s, [looking(true)]);
    expect(count(CHECKING)).toBe(1);
    expect(buttons("Stop")).toHaveLength(1);
    expect(page()).not.toContain("Working…");
    const line = must(
      Array.from(document.querySelectorAll(".rows .working")).find(
        (e) => words(e) === CHECKING,
      ),
    );
    expect(
      must(slots().at(-1)).compareDocumentPosition(line) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
    await push(s, [
      looking(false),
      ...events([MIXED, user("u2", "next"), runs("t2")], 4),
      stateChanged("c1", "running", 6),
    ]);
    send.resolve({ seq: 5, taskId: "t2" });
    await settle();
    expect(page()).not.toContain("Checking");
    expect(count("Working…")).toBe(1);
    expect(composer().value).toBe("");
  });

  test.each(["button", "Escape"])(
    "a Stop by %s: the line goes and the text is in the message box, without an error",
    async (how) => {
      const s = await openStored([user("u1"), runs("t1"), finished("t1")]);
      const send = s.fr.hold("chat.send");
      type(composer(), "don't lose me");
      fireEvent.keyDown(composer(), { key: "Enter" });
      await settle();
      await push(s, [looking(true)]);
      if (how === "button") {
        await press(button("Stop"));
      } else {
        fireEvent.keyDown(composer(), { key: "Escape" });
        await settle();
      }
      expect(s.fr.requests("chat.cancel")).toEqual([{ chatId: "c1" }]);
      send.reject(rpcError(-32602, "stopped"));
      await push(s, [looking(false)]);
      expect(page()).not.toContain("Checking");
      expect(buttons("Stop")).toHaveLength(0);
      expect(composer().value).toBe("don't lose me");
      expect(document.querySelector(".composer-error")).toBeNull();
      expect(page()).not.toContain("Something went wrong");
      expect(s.fr.requests("chat.send")).toHaveLength(1);
      expect(s.fr.requests("chat.queue")).toHaveLength(0);
    },
  );

  test("the look failed: the text stays and a plain sentence says it", async () => {
    const s = await openStored([]);
    const said = listen();
    s.fr.on("chat.send", () => {
      throw rpcError(-32602, "catchUpFailed", { message: "disk full" });
    });
    type(composer(), "don't lose me");
    fireEvent.keyDown(composer(), { key: "Enter" });
    await settle();
    expect(composer().value).toBe("don't lose me");
    expect(said.assertive).toHaveLength(1);
    const line =
      "Your message wasn't sent, because svapna couldn't bring this chat's private copy up to date: disk full. Send it again.";
    expect(said.assertive).toEqual([line]);
    expect(count(line)).toBe(1);
    expect(noWireWords()).toBe(true);
  });

  test("what was wrong shows as text and with one full stop", async () => {
    const s = await openStored([]);
    s.fr.on("chat.send", () => {
      throw rpcError(-32602, "catchUpFailed", {
        message: "can't read a\u202eb<b>c</b>.",
      });
    });
    type(composer(), "x");
    fireEvent.keyDown(composer(), { key: "Enter" });
    await settle();
    expect(page()).toContain(
      "up to date: can't read a<U+202E>b<b>c</b>. Send it again.",
    );
  });

  test("Enter twice while the answer is out sends one request; the next message is a new one", async () => {
    const s = await openStored([]);
    const send = s.fr.hold("chat.send");
    type(composer(), "once");
    const enter = async () => {
      fireEvent.keyDown(composer(), { key: "Enter" });
      await settle();
    };
    await enter();
    await enter();
    await push(s, [looking(true)]);
    await enter();
    expect(s.fr.requests("chat.send")).toHaveLength(1);
    expect(s.fr.requests("chat.queue")).toHaveLength(0);
    send.resolve({ seq: 1, taskId: "t1" });
    await push(s, [
      looking(false),
      ...events([user("u1", "once"), runs("t1"), finished("t1", "done", 0)]),
    ]);
    expect(composer().value).toBe("");
    s.fr.on("chat.send", () => ({ seq: 4, taskId: "t2" }));
    type(composer(), "twice");
    await enter();
    expect(s.fr.requests("chat.send")).toHaveLength(2);
    expect(s.fr.requests("chat.queue")).toHaveLength(0);
  });

  test("a chat whose workspace says nothing of a look shows none", async () => {
    const s = await openStored([user("u1")]);
    await push(s, [workspace()]);
    expect(page()).not.toContain("Checking");
    expect(buttons("Stop")).toHaveLength(0);
  });
});

function skipped(
  reason: CatchUpSkipReason,
  more: { detail?: string; paths?: string[]; since?: string } = {},
): ChatEvent {
  return {
    type: "catchUpSkipped",
    reason,
    since: "2026-12-25T10:42:00",
    at: AT,
    ...more,
  };
}

const CANT = "Couldn't pick up the latest changes";
const AGAIN = `${CANT}. svapna tries again with your next task.`;
const TODAY = /^ svapna works with the files from 10:42( [AP]M)?\.$/i;

describe("T-CU-63 the lines when it can't", () => {
  test.each<[string, ChatEvent, string]>([
    [
      "a merge",
      skipped("checkoutNotReady", {
        detail: "a merge, rebase, cherry-pick or revert is in progress there",
      }),
      `${CANT}: finish or abort the merge in ${FOLDER}.`,
    ],
    [
      "submodules",
      skipped("unsupportedChange", { detail: "submodules" }),
      `${CANT}: ${FOLDER} now uses submodules, which svapna can't copy.`,
    ],
    [
      "a driver",
      skipped("unsupportedChange", {
        detail: "a diff driver that runs a program",
        paths: [".gitattributes"],
      }),
      `${CANT}: ${FOLDER} now uses a diff driver that runs a program, which svapna can't copy.`,
    ],
    [
      "line endings",
      skipped("lineEndings"),
      `The line-ending settings of ${FOLDER} changed. Start a new chat to work on its files.`,
    ],
    [
      "too much",
      skipped("tooMuch"),
      `Too much changed in ${FOLDER} to pick it up here. Start a new chat to work on it.`,
    ],
    ["changing", skipped("changing"), AGAIN],
    ["too slow", skipped("tooSlow"), AGAIN],
    ["failed", skipped("failed"), AGAIN],
    ["interrupted", skipped("interrupted"), AGAIN],
    [
      "locked",
      skipped("locked", { paths: ["src/b.txt"] }),
      `${CANT}: another program has src/b.txt open.`,
    ],
    [
      "in the way",
      skipped("inTheWay", { paths: ["src/b.txt"] }),
      `${CANT}: src/b.txt is in the way in the private copy. Start a new chat to work on it.`,
    ],
    [
      "a path of 200 letters",
      skipped("inTheWay", { paths: [LONG] }),
      `${CANT}: ${LONG} is in the way in the private copy. Start a new chat to work on it.`,
    ],
  ])("%s", async (_, event, line) => {
    const s = await openStored([]);
    const said = listen();
    await push(s, events([event, user("u1"), runs("t1")]));
    const [first, second] = slots();
    const text = words(first);
    expect(text.startsWith(line)).toBe(true);
    expect(text.slice(line.length)).toMatch(TODAY);
    expect(words(second)).toContain("ask u1");
    expect(first?.querySelector("button, .stop, .task-error")).toBeNull();
    expect(said.assertive).toEqual([]);
    expect(noWireWords()).toBe(true);
  });

  test.each([
    "it isn't a git repo any more",
    "git wasn't found",
    "git is older than 2.45.2",
    "it uses Git LFS or other filters",
    "it is a shallow or partial clone",
    "a bisect is in progress there",
    "its .git folder is a link or points elsewhere",
  ])("a folder that isn't ready: %s", async (detail) => {
    await openStored([skipped("checkoutNotReady", { detail }), user("u1")]);
    const text = words(slots()[0]);
    expect(text.startsWith(`${CANT}: `)).toBe(true);
    expect(text).toContain(FOLDER);
    expect(text).toContain(detail);
    expect(text).toMatch(/svapna works with the files from 10:42( [AP]M)?\.$/i);
    expect(text).not.toContain("..");
  });

  test.each<[string, string, RegExp]>([
    ["today", "2026-12-25T10:42:00", /from 10:42( [AP]M)?\.$/i],
    [
      "yesterday, less than a day ago",
      "2026-12-24T23:42:00",
      /from yesterday, (23:42|11:42 PM)\.$/i,
    ],
    [
      "this year",
      "2026-12-04T10:42:00",
      /from (4 Dec|Dec 4), 10:42( [AP]M)?\.$/i,
    ],
    [
      "another year",
      "2025-12-04T10:42:00",
      /from (4 Dec 2025|Dec 4, 2025), 10:42( [AP]M)?\.$/i,
    ],
  ])("the time: %s", async (_, since, line) => {
    await openStored([skipped("failed", { since }), user("u1")]);
    expect(words(slots()[0])).toMatch(line);
  });

  const waits = (press: string) =>
    `${FOLDER} changed, but a finished task isn't brought back yet. ${press}, and your next task gets the changes.`;

  test("finished work waits: the words lead to the task, which gets the focus", async () => {
    const s = await openStored([
      user("u1"),
      runs("t1"),
      finished("t1", "abandoned"),
      skipped("waiting"),
      user("u2"),
      runs("t2"),
      finished("t2", "done", 0),
    ]);
    const link = "Press Bring back now on that task";
    const line = slotWith("changed, but a finished task");
    expect(words(line)).toBe(waits(link));
    await press(button(link, line));
    const focused = must(document.activeElement);
    expect(words(focused)).toContain("Not brought back");
    expect(buttons(NOW, focused)).toHaveLength(1);
    expect(s.fr.requests("task.bringBack")).toEqual([]);
  });

  test("a task kept in the private copy waits: the words lead to it", async () => {
    await openStored([
      user("u1"),
      runs("t1"),
      finished("t1"),
      REVIEW,
      { type: "reviewCardAnswered", cardId: "rv1", answer: "keep" },
      skipped("waiting"),
      user("u2"),
    ]);
    const link = "Press Bring back now on that task";
    const line = slotWith("changed, but a finished task");
    expect(words(line)).toBe(waits(link));
    await press(button(link, line));
    const focused = must(document.activeElement);
    expect(focused.contains(line)).toBe(false);
    expect(buttons(NOW, focused)).toHaveLength(1);
  });

  test("a review waits: the words lead to its card", async () => {
    await openStored([
      user("u1"),
      runs("t1"),
      finished("t1"),
      REVIEW,
      skipped("waiting"),
      user("u2"),
    ]);
    const link = "Answer the review above first";
    const line = slotWith("changed, but a finished task");
    expect(words(line)).toBe(waits(link));
    await press(button(link, line));
    const focused = must(document.activeElement);
    expect(focused.contains(line)).toBe(false);
    expect(slots().findIndex((e) => e.contains(focused))).toBeLessThan(
      slots().indexOf(line),
    );
    expect(words(focused)).toMatch(/review|Bring back/i);
  });

  test("a clash waits: the words lead to its choices", async () => {
    await openStored([
      user("u1"),
      runs("t1"),
      finished("t1"),
      {
        type: "taskBringBackHeld",
        taskIds: ["t1"],
        reason: "clash",
        paths: ["src/a.txt"],
        clashes: [
          { path: "src/a.txt", kind: "changed", mine: "1f", theirs: "2e" },
        ],
        total: 1,
        others: 0,
      },
      skipped("waiting"),
      user("u2"),
    ]);
    const link = "Choose the versions above first";
    const line = slotWith("changed, but a finished task");
    expect(words(line)).toBe(waits(link));
    await press(button(link, line));
    expect(words(document.activeElement)).toContain("src/a.txt");
  });

  test("a later line doesn't change an earlier one", async () => {
    const s = await openStored([
      skipped("locked", { paths: ["src/b.txt"] }),
      user("u1"),
      runs("t1"),
      finished("t1"),
      held(["t1"], "changedSince"),
      skipped("waiting"),
      user("u2"),
      runs("t2"),
      finished("t2"),
    ]);
    const before = slots().map(words);
    await push(
      s,
      events([brought(["t1", "t2"]), MIXED, user("u3"), runs("t3")], 10),
    );
    const after = slots().map(words);
    expect(after[0]).toBe(before[0]);
    const at = before.findIndex((t) => t.includes("changed, but a finished"));
    expect(after[at]).toBe(before[at]);
  });
});

describe("T-CU-65 keyboard, screen reader, odd names", () => {
  test.each<[string, ChatEvent, string]>([
    ["picked up", MIXED, `Picked up 3 files that changed in ${FOLDER}`],
    ["can't", skipped("tooMuch"), `Too much changed in ${FOLDER}`],
    ["another branch", away(), `${FOLDER} is on feature-x now.`],
  ])(
    "%s: said once, politely, and not again after a chat switch",
    async (_, event, line) => {
      const s = await openStored([user("u0")]);
      const said = listen();
      await push(s, events([event], 2));
      await push(s, [
        ...events([user("u1"), runs("t1")], 3),
        stateChanged("c1", "running", 4),
      ]);
      expect(said.polite).toHaveLength(1);
      expect(said.polite[0]?.startsWith(line)).toBe(true);
      await openChat(s, "c2");
      await openChat(s, "c1");
      await push(s, events([finished("t1", "done", 0)], 5));
      expect(said.polite.filter((t) => t.startsWith(line))).toHaveLength(1);
      expect(said.assertive).toEqual([]);
    },
  );

  test("an old chat's lines aren't said when it opens", async () => {
    const s = await openStored([]);
    await openChat(s, "c2");
    const said = listen();
    s.fr.on("chat.subscribe", () => ({ lastSeq: 2 }));
    await openChat(s, "c1");
    await push(s, events([MIXED, user("u1")]));
    expect(page()).toContain(PICKED);
    expect(said.polite.join()).not.toContain(PICKED);
  });

  test("the look is said once", async () => {
    const s = await openStored([]);
    const said = listen();
    await push(s, [workspace({ chatBranch: MAIN, catchingUp: true })]);
    await push(s, [
      workspace({ chatBranch: MAIN, folderBranch: MAIN, catchingUp: true }),
    ]);
    expect(said.polite).toEqual([CHECKING]);
  });

  test("Working… is still said when no line came before it", async () => {
    const s = await openStored([user("u1"), runs("t1")]);
    const said = listen();
    await push(s, [stateChanged("c1", "running", 2)]);
    expect(said.polite).toEqual(["Working…"]);
  });

  test("the list is worked by a button that says whether it is open, and Show more keeps the focus in the list", async () => {
    await openStored([caughtUp({ changed: numbered(24) }), user("u1")]);
    const fold = must(slotWith(PICKED).querySelector("button"));
    expect(fold.tabIndex).toBe(0);
    expect(fold.type).toBe("button");
    expect(fold.getAttribute("aria-expanded")).toBe("false");
    for (const key of ["Enter", " "]) {
      act(() => {
        fold.focus();
      });
      expect(fireEvent.keyDown(fold, { key })).toBe(true);
      expect(fireEvent.keyUp(fold, { key })).toBe(true);
    }
    await press(fold);
    expect(
      must(slotWith(PICKED).querySelector("button")).getAttribute(
        "aria-expanded",
      ),
    ).toBe("true");
    await press(button("Show 14 more"));
    const focused = must(document.activeElement);
    expect(focused.closest("ul")).not.toBeNull();
    expect(slotWith(PICKED).contains(focused)).toBe(true);
    expect(words(focused)).toBe("src/f010.ts · changed");
  });

  test("odd names show as text", async () => {
    await openStored([
      caughtUp(
        { changed: ["<b>x</b>.txt", "a\u200fb.txt"] },
        { leftOut: [{ path: "<i>y</i>\u202e.env", reason: "secret" }] },
      ),
      skipped("locked", { paths: ["<b>z</b>\u202e.txt"] }),
      user("u1"),
    ]);
    await unfold();
    expect(listed()).toEqual([
      "<b>x</b>.txt · changed",
      "a<U+200F>b.txt · changed",
      expect.stringMatching(/^<i>y<\/i><U\+202E>\.env · /),
    ]);
    expect(page()).toContain("another program has <b>z</b><U+202E>.txt open.");
    expect(document.querySelector(".rows b, .rows i")).toBeNull();
    expect(words(document.body)).not.toMatch(/[\u200f\u202e]/);
  });
});
