// @vitest-environment jsdom
// B4 CV: the changes page's ways in and out, its list and its diffs (b4-changes-view-tests.md T-B4-01 to 19, 54); how it looks is in the preview's changes states.
import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import { changeLines, countsCopy } from "../model/changes";
import { STOP_LIST_COPY } from "../model/copy";
import { discardedU, must } from "./a4-fixtures";
import { palette } from "./b2-fixtures";
import {
  CARD_DIFFS,
  CRITICAL,
  ENV,
  FILES,
  HeldDiffs,
  KINDS,
  PRIVATE,
  REST,
  SAYS,
  SUMMARY,
  WEAKENED,
  alerts,
  asked,
  back,
  cardFile,
  cardLink,
  diffOf,
  file,
  finished,
  fold,
  fromCard,
  fromTask,
  gateLink,
  heldTask,
  hiddenDiff,
  isOpen,
  landed,
  lines,
  many,
  maybePage,
  noWrites,
  open,
  openCard,
  openLists,
  openStore,
  opened,
  part,
  partHead,
  patch,
  paths,
  pg,
  reveals,
  reviewCard,
  reviewed,
  row,
  rows,
  says,
  section,
  serve,
  show,
  task,
  taskLink,
  taskLists,
  theCard,
  top,
  under,
  unfold,
  useViews,
} from "./b4-fixtures";
import {
  Deferred,
  composer,
  conn,
  disconnected,
  type,
  push,
  rpcError,
  settle,
} from "./harness";
import {
  HS,
  HS_SHOWN,
  START,
  UP,
  button,
  buttons,
  chatRow,
  click,
  finishedG,
  key,
  next,
  plainText,
  sent,
  tell,
  text,
  useO9Env,
} from "./o9-fixtures";
import { WAITING, gateCard, press, said } from "./ui2-fixtures";

useO9Env(["notify_waiting", "pick_folder"]);
const views = useViews();

const title = () => must(pg().querySelector("h1"));
const focused = () => document.activeElement;
const lastView = () => views.at(-1)?.getAttribute("data-path");
const allLinks = () =>
  Array.from(document.querySelectorAll('button[data-from^="change:"]'));
const more = () => buttons(pg(), SAYS.more)[0];

describe("T-B4-01 the ways in", () => {
  test("a file in a finished task's list: that file is open and in view", async () => {
    const s = await open(task());
    await fromTask("src/b.rs");
    expect(text(title())).toBe("Changes");
    expect(top()).toBe("Changes 5 files");
    expect(text(pg().querySelector(".search-where"))).toBe(SUMMARY);
    expect(button(pg(), SAYS.back)).toBeDefined();
    expect(opened()).toEqual(["src/b.rs"]);
    expect(lastView()).toBe("src/b.rs");
    expect(sent(s, "task.changes")).toEqual([
      { chatId: "c3", taskId: "t1", from: 0 },
    ]);
    expect(sent(s, "task.diff")).toEqual([
      { chatId: "c3", taskId: "t1", path: "src/b.rs" },
    ]);
    noWrites(s);
  });

  test("the gate card's link: no file is open, no diff is asked for, the title has the focus", async () => {
    const s = await open(heldTask(5));
    await click(must(gateLink()));
    expect(top()).toBe("Changes 5 files");
    expect(opened()).toEqual([]);
    expect(asked(s)).toEqual([]);
    expect(focused()).toBe(title());
    expect(sent(s, "task.changes")).toEqual([
      { chatId: "c3", taskId: "t1", from: 0 },
    ]);
    noWrites(s);
  });

  test.each([
    ["inspect", CRITICAL, "a.rs"],
    ["inspect", REST, "c.rs"],
    ["approve", CRITICAL, "a.rs"],
  ] as const)("%s, %s: Open in Changes", async (level, name, path) => {
    const s = await openCard(reviewCard({ level }));
    await fromCard(name, path);
    expect(top()).toBe("Changes 5 files");
    expect(opened()).toEqual([path]);
    expect(lastView()).toBe(path);
    expect(asked(s).filter((p) => p === path)).toHaveLength(1);
    expect(sent(s, "task.changes")).toEqual([]);
    expect(sent(s, "task.diff")).toEqual([]);
    expect(sent(s, "review.diff").at(-1)).toEqual({
      chatId: "c3",
      cardId: "rv1",
      path: expect.any(String) as string,
    });
    noWrites(s);
  });

  test("a click on the file's own row still opens its diff in the card", async () => {
    const s = await openCard();
    await unfold(REST);
    await click(partHead(cardFile(REST, "c.rs")));
    expect(maybePage()).toBeNull();
    expect(asked(s)).toEqual(["c.rs"]);
    expect(text(cardFile(REST, "c.rs"))).toContain("+new c.rs");
  });

  test("a hidden file opens with the line why, and no text", async () => {
    const files = [file("a.rs"), file(ENV, { hidden: "secretName" })];
    let s = await open(
      task("t1", files),
      serve({ t1: files }, { [ENV]: hiddenDiff("secretName") }),
    );
    await fromTask(ENV);
    expect(opened()).toEqual([ENV]);
    expect(under(ENV)).toBe(`${SAYS.secretName} ${SAYS.show}`);
    expect(reveals(s)).toEqual([]);
    next();
    s = await openCard();
    await fromCard(CRITICAL, PRIVATE);
    expect(opened()).toEqual([PRIVATE]);
    expect(under(PRIVATE)).toBe(`${SAYS.denyRule} ${SAYS.show}`);
    expect(reveals(s)).toEqual([]);
  });
});

describe("T-B4-02 where there is no way in", () => {
  const ANSWERED: ChatEvent = {
    type: "gateCardAnswered",
    cardId: "g1",
    answer: "keepWorking",
  };
  test.each<[string, ChatEvent[], "idle" | "running"]>([
    ["a running task", START, "running"],
    [
      "a task done without a commit",
      [...START, finished("t1", FILES, { commit: null })],
      "idle",
    ],
    ["a discarded task", [...START, discardedU("t1")], "idle"],
    ["a gate card from before", heldTask(), "idle"],
    ["a gate card without a change", heldTask(0), "idle"],
    ["an answered gate card", [...heldTask(5), ANSWERED], "idle"],
    [
      "an answered review card",
      [
        ...START,
        finishedG(),
        reviewCard(),
        { type: "reviewCardAnswered", cardId: "rv1", answer: "keep" },
      ],
      "idle",
    ],
  ])("%s", async (_, events, state) => {
    const s = await open(events, serve(), state);
    await openLists();
    expect(allLinks()).toEqual([]);
    expect(document.body.textContent).not.toContain(SAYS.link);
    expect(sent(s, "task.changes")).toEqual([]);
  });

  test("only the newest review card has links", async () => {
    await open([
      ...START,
      finishedG(),
      reviewCard(),
      reviewCard({ cardId: "rv2" }),
    ]);
    await unfold(REST);
    const keys = allLinks().map((b) => b.getAttribute("data-from"));
    expect(keys.length).toBeGreaterThan(0);
    expect(keys.filter((k) => !k?.startsWith("change:rv2:"))).toEqual([]);
  });

  test("a finished task keeps its links while a newer one runs", async () => {
    await open(
      [
        ...task(),
        said("u2"),
        { type: "taskState", taskId: "t2", state: "running" },
      ],
      serve(),
      "running",
    );
    await fromTask();
    expect(opened()).toEqual(["src/a.rs"]);
  });
});

test.each([
  [5, "5 files changed"],
  [1, "1 file changed"],
  [300, "300 files changed"],
])("T-B4-03 a gate card of %i files has one link", async (n, words) => {
  const s = await open(heldTask(n));
  expect(text(must(gateLink()))).toBe(words);
  expect(allLinks()).toHaveLength(1);
  act(() => {
    must(gateLink()).focus();
  });
  for (const k of ["Enter", "y", "1"]) {
    await key(k);
  }
  expect(sent(s, "gate.answer")).toEqual([]);
});

describe("T-B4-04 Back and Esc", () => {
  const LEAVE = [
    ["Back", back],
    ["Esc", () => press("Escape")],
  ] as const;

  test.each(LEAVE)("%s: a finished task's file", async (_, leave) => {
    const s = await open([...task(), ...task("t2")]);
    type(composer(), "not sent yet");
    await fromTask("src/b.rs", 1);
    await click(fold("src/a.rs"));
    await leave();
    await landed(/^change:t2:src\/b\.rs$/);
    expect(focused()).toBe(taskLink("src/b.rs", taskLists().length - 1));
    expect(composer().value).toBe("not sent yet");
    expect(sent(s, "chat.cancel")).toEqual([]);
    noWrites(s);
  });

  test.each(LEAVE)("%s: a gate card", async (_, leave) => {
    await open(heldTask(5));
    await click(must(gateLink()));
    await leave();
    await landed(/^change:g1$/);
  });

  test.each(LEAVE)(
    "%s: the file's row in its own section of a review card",
    async (_, leave) => {
      await openCard();
      await fromCard(WEAKENED, "a.rs");
      await leave();
      await landed(/^change:rv1:weakenedTests:a\.rs$/);
      expect(partHead(part(WEAKENED)).getAttribute("aria-expanded")).toBe(
        "true",
      );
    },
  );

  test("20 messages came meanwhile", async () => {
    const s = await open(task());
    await fromTask("src/b.rs");
    await tell(
      s,
      ...Array.from({ length: 20 }, (_, i) => said(`n${String(i)}`)),
    );
    await back();
    await landed(/^change:t1:src\/b\.rs$/);
  });

  test("the link is gone meanwhile: the message box has the focus", async () => {
    let s = await open(heldTask(5));
    await click(must(gateLink()));
    await tell(s, {
      type: "gateCardAnswered",
      cardId: "g1",
      answer: "keepWorking",
    });
    await back();
    const inBox = () =>
      waitFor(
        () => {
          expect(focused()).toBe(composer());
        },
        { timeout: 5_000 },
      );
    await inBox();
    next();
    s = await openCard();
    await fromCard(CRITICAL, "a.rs");
    await tell(s, {
      type: "reviewCardAnswered",
      cardId: "rv1",
      answer: "keep",
    });
    await back();
    await inBox();
  });
});

describe("T-B4-05 Esc with something on top, and other ways out", () => {
  test("the palette closes first", async () => {
    await open(task());
    await fromTask();
    await press("k", { ctrlKey: true });
    expect(palette()).not.toBeNull();
    await press("Escape");
    expect(palette()).toBeNull();
    expect(maybePage()).not.toBeNull();
    await press("Escape");
    expect(maybePage()).toBeNull();
  });

  test("Ctrl+F does nothing", async () => {
    const s = await open(task());
    await fromTask();
    await press("f", { ctrlKey: true });
    expect(maybePage()).not.toBeNull();
    expect(s.store.getSnapshot().finding).toBeNull();
  });

  test("another chat and Ctrl+N close it, and nothing is sent for it", async () => {
    for (const leave of [
      () => click(chatRow("c1")),
      () => press("n", { ctrlKey: true }),
    ]) {
      const s = await open(task());
      await fromTask();
      const before = asked(s).length;
      await leave();
      expect(maybePage()).toBeNull();
      expect(document.querySelector('[role="alertdialog"]')).toBeNull();
      expect(s.store.getSnapshot().changes).toBeNull();
      expect(asked(s)).toHaveLength(before);
      noWrites(s);
      next();
    }
  });

  test("Memory's Back leads to the page again, asked anew", async () => {
    const s = await open(task());
    await fromTask();
    await openStore(() => {
      s.store.openMemory({ kind: "user" });
    });
    expect(maybePage()).toBeNull();
    await press("Escape");
    expect(top()).toBe("Changes 5 files");
    expect(opened()).toEqual([]);
    expect(sent(s, "task.changes")).toHaveLength(2);
    await press("Escape");
    await landed(/^change:t1:src\/a\.rs$/);
  });
});

describe("T-B4-06 one task, or one card", () => {
  const two = { t1: [file("a.rs")], t2: [file("a.rs"), file("b.rs")] };
  const events = [
    ...task("t1", two.t1, "the first"),
    ...task("t2", two.t2, "the second"),
  ];

  test("each page has its own task's diff", async () => {
    const s = await open(events, (fr) => {
      serve(two)(fr);
      fr.on("task.diff", (p) => ({
        ...diffOf("a.rs"),
        text: patch(`@@ -0,0 +1 @@\n+of ${p.taskId as string}`),
      }));
    });
    for (const [at, taskId, words] of [
      [0, "t1", "the first"],
      [1, "t2", "the second"],
    ] as const) {
      await fromTask("a.rs", at);
      expect(lines("a.rs")).toEqual([`1|+|of ${taskId}`]);
      expect(text(pg().querySelector(".search-where"))).toBe(words);
      expect(sent(s, "task.diff").at(-1)?.taskId).toBe(taskId);
      await back();
    }
  });

  test("a card over both: each file once, with the card's diff", async () => {
    const s = await open([
      ...events,
      reviewCard({
        taskIds: ["t1", "t2"],
        tasks: [reviewed("t1", "the first"), reviewed("t2", "the second")],
      }),
    ]);
    await fromCard(CRITICAL, "a.rs");
    expect(paths().filter((p) => p === "a.rs")).toHaveLength(1);
    expect(lines("a.rs")).toEqual(["1|-|old a.rs", "1|+|new a.rs"]);
    expect(text(pg().querySelector(".search-where"))).toBe("2 tasks");
    expect(sent(s, "task.diff")).toEqual([]);
  });

  test("a task without a summary has no line", async () => {
    await open(task("t1", FILES, null));
    await fromTask();
    expect(pg().querySelector(".search-where")).toBeNull();
  });
});

describe("T-B4-07 the rows", () => {
  test("the answer's order, the status and the counts", async () => {
    const files = [
      ...FILES,
      file("odd", { status: "moved" as "added", added: 0, removed: 2 }),
      file("mode.sh", { added: 0, removed: 0 }),
      ...KINDS.map((hidden, i) => file(`h/${String(i)}`, { hidden })),
    ];
    await open(heldTask(files.length), serve({ t1: files }));
    await click(must(gateLink()));
    expect(paths()).toEqual(files.map((f) => f.path));
    expect(paths().map(says)).toEqual([
      "added",
      "changed · +12 -3",
      "added · +48",
      "deleted · -9",
      "type changed",
      "changed · -2",
      "changed",
      "changed · may hold secrets",
      "changed · you told svapna not to read it",
      "changed · your rules can't be read",
      "changed · may be a hidden file's text",
    ]);
    expect(pg().textContent).not.toMatch(/[+-]0/);
  });

  test("one file", async () => {
    await open(heldTask(1), serve({ t1: [file("a")] }));
    await click(must(gateLink()));
    expect(top()).toBe("Changes 1 file");
    expect(countsCopy(1, 2)).toBe("+1 -2");
  });
});

describe("T-B4-08 300 files", () => {
  const configure = serve({ t1: many(300) });
  const events = task("t1", many(300));

  test("a hundred more at each press, and open folds stay", async () => {
    const s = await open(events, configure);
    await fromTask("f/007.rs");
    expect(top()).toBe("Changes 300 files");
    expect(rows()).toHaveLength(100);
    await click(must(more()));
    expect(rows()).toHaveLength(200);
    await click(must(more()));
    expect(paths()).toEqual(many(300).map((f) => f.path));
    expect(more()).toBeUndefined();
    expect(opened()).toEqual(["f/007.rs"]);
    expect(lines("f/007.rs")).toHaveLength(2);
    expect(asked(s)).toEqual(["f/007.rs"]);
    expect(sent(s, "task.changes").map((p) => p.from)).toEqual([0, 100, 200]);
  });

  test("the focus is not lost when the last press takes the button away", async () => {
    await open(task("t1", many(150)), serve({ t1: many(150) }));
    await fromTask("f/007.rs");
    act(() => {
      must(more()).focus();
    });
    await click(must(more()));
    expect(more()).toBeUndefined();
    expect(focused()).not.toBe(document.body);
  });

  test("exactly 100 files have no button", async () => {
    await open(task("t1", many(100)), serve({ t1: many(100) }));
    await fromTask("f/099.rs");
    expect(rows()).toHaveLength(100);
    expect(more()).toBeUndefined();
  });

  test("a file after the first 100 is open and in view", async () => {
    const s = await open(events, configure);
    await openStore(() => {
      s.store.openChanges(
        "c3",
        { kind: "finished", taskId: "t1" },
        "f/250.rs",
        null,
      );
    });
    expect(rows()).toHaveLength(300);
    expect(opened()).toEqual(["f/250.rs"]);
    expect(lastView()).toBe("f/250.rs");
    expect(asked(s)).toEqual(["f/250.rs"]);
  });

  test("the same on a card, whose files are all at hand", async () => {
    await openCard(
      reviewCard({
        sections: [
          section(
            "rest",
            many(250).map((f) => f.path),
          ),
        ],
      }),
    );
    await fromCard("Changed files", "f/130.rs");
    expect(opened()).toEqual(["f/130.rs"]);
    expect(rows()).toHaveLength(200);
    await click(must(more()));
    expect(rows()).toHaveLength(250);
    expect(more()).toBeUndefined();
  });

  test("a second press while the answer is out sends nothing", async () => {
    const s = await open(events, configure);
    await fromTask("f/007.rs");
    const held = s.fr.hold("task.changes");
    await click(must(more()));
    await click(must(more()));
    expect(sent(s, "task.changes")).toHaveLength(2);
    held.resolve({ files: many(300).slice(100, 200), total: 300 });
    await settle();
    expect(rows()).toHaveLength(200);
  });
});

test.each(["a failed answer", "a lost connection"])(
  "T-B4-09 %s to Show 100 more",
  async (how) => {
    const s = await open(task("t1", many(150)), serve({ t1: many(150) }));
    await fromTask("f/007.rs");
    const held = s.fr.hold("task.changes");
    await click(must(more()));
    held.reject(how === "a failed answer" ? rpcError(-32603) : disconnected());
    await settle();
    expect(rows()).toHaveLength(100);
    expect(alerts()).toEqual(["svapna couldn't load more files."]);
    await click(must(more()));
    expect(rows()).toHaveLength(150);
    expect(new Set(paths()).size).toBe(150);
    expect(alerts()).toEqual([]);
  },
);

describe("T-B4-10 a card's list", () => {
  test("each file once, in the sections' order; counts and kind come with the diff", async () => {
    const s = await openCard(
      reviewCard(),
      serve(
        {},
        { ...CARD_DIFFS, "c.rs": () => ({ ...diffOf("c.rs"), cut: true }) },
      ),
    );
    await fromCard(REST, "c.rs");
    expect(paths()).toEqual(["a.rs", ENV, PRIVATE, "t.rs", "c.rs"]);
    expect(paths().map(says)).toEqual(Array(5).fill("changed"));
    for (const path of ["a.rs", ENV, PRIVATE]) {
      await click(fold(path));
    }
    expect(paths().map(says)).toEqual([
      "changed · +1 -1",
      "changed · may hold secrets",
      "changed · you told svapna not to read it",
      "changed",
      "changed",
    ]);
    expect(sent(s, "task.changes")).toEqual([]);
  });

  test("files that stand in no list are said", async () => {
    await openCard(
      reviewCard({
        sections: [
          section("testsAndCheckConfig", ["a.rs", "b.rs"], { omitted: 3 }),
          section("rest", ["a.rs", "b.rs"], { omitted: 7 }),
        ],
      }),
    );
    await fromCard(REST, "a.rs");
    expect(top()).toBe("Changes 2 files and at least 7 more");
  });
});

describe("T-B4-11 a diff is asked for when its fold opens, and kept", () => {
  test("once for each opened file", async () => {
    const s = await open(task());
    await fromTask();
    expect(pg().textContent).not.toMatch(/open all/i);
    await click(fold("src/b.rs"));
    await click(fold("src/b.rs"));
    expect(under("src/b.rs")).toBe("");
    await click(fold("src/b.rs"));
    expect(lines("src/b.rs")).toHaveLength(2);
    expect(asked(s)).toEqual(["src/a.rs", "src/b.rs"]);
    await back();
    await fromTask();
    expect(asked(s)).toEqual(["src/a.rs", "src/b.rs", "src/a.rs"]);
  });

  test("an open fold whose answer is out says so, and asks only once", async () => {
    const d = new HeldDiffs();
    const s = await open(task(), d.configure);
    await fromTask();
    expect(under("src/a.rs")).toBe(SAYS.loading);
    for (let i = 0; i < 4; i += 1) {
      await click(fold("src/a.rs"));
    }
    expect(asked(s)).toEqual(["src/a.rs"]);
    await d.answer("src/a.rs");
    expect(lines("src/a.rs")).toHaveLength(2);
  });
});

const read = (hunks: string) =>
  changeLines(patch(hunks)).map((l) =>
    l.kind === "gap"
      ? "…"
      : l.kind === "plain"
        ? l.text
        : `${String(l.n)}${l.sign}${l.text}`,
  );

describe("T-B4-12, 13 lines, their numbers and what is left out", () => {
  test.each<[string, string, string[]]>([
    [
      "one column of numbers",
      "@@ -118,5 +118,6 @@ impl X\n a\n b\n-c\n+d\n+e\n f\n g",
      ["…", "118 a", "119 b", "120-c", "120+d", "121+e", "122 f", "123 g"],
    ],
    [
      "the second part's own numbers",
      "@@ -1,2 +1,3 @@\n a\n+b\n c\n@@ -9,2 +10 @@\n-d\n e",
      ["1 a", "2+b", "3 c", "…", "9-d", "10 e"],
    ],
    [
      "three parts",
      "@@ -1 +1 @@\n-a\n+b\n@@ -5 +5 @@\n-c\n+d\n@@ -9 +9 @@\n-e\n+f",
      ["1-a", "1+b", "…", "5-c", "5+d", "…", "9-e", "9+f"],
    ],
    ["an added file", "@@ -0,0 +1,2 @@\n+a\n+b", ["1+a", "2+b"]],
    ["a deleted file", "@@ -1,2 +0,0 @@\n-a\n-b", ["1-a", "2-b"]],
    [
      "lines that look like a header",
      "@@ -1,2 +1,2 @@\n--- x\n+++ y\n @@ -1 +1 @@",
      ["1--- x", "1+++ y", "2 @@ -1 +1 @@"],
    ],
    [
      "no newline at the end, on both sides",
      "@@ -1 +1,2 @@\n-a\n\\ No newline at end of file\n+a\n+b\n\\ No newline at end of file",
      [
        "1-a",
        "No newline at end of file",
        "1+a",
        "2+b",
        "No newline at end of file",
      ],
    ],
    [
      "empty lines and spaces",
      "@@ -1,2 +1,4 @@\n \n+\n+  \n x",
      ["1 ", "2+", "3+  ", "4 x"],
    ],
  ])("%s", (_, hunks, want) => {
    expect(read(hunks)).toEqual(want);
  });

  test("a file that became a link is its old lines, then its new one", () => {
    const old = patch("@@ -1 +0,0 @@\n-v1", "l");
    const now = patch("@@ -0,0 +1 @@\n+../t", "l");
    expect(
      changeLines(old + now).map((l) =>
        l.kind === "line" ? `${String(l.n)}${l.sign}${l.text}` : l.kind,
      ),
    ).toEqual(["1-v1", "1+../t"]);
  });

  test("a change without lines shows its header", () => {
    const head = "diff --git a/x b/x\n";
    const said2 = (rest: string) =>
      changeLines(head + rest).map((l) => (l.kind === "plain" ? l.text : l));
    expect(said2("old mode 100644\nnew mode 100755\n")).toEqual([
      "old mode 100644",
      "new mode 100755",
    ]);
    expect(said2("new file mode 100644\nindex 0000000..e69de29\n")).toEqual([
      "new file mode 100644",
    ]);
    expect(changeLines(head)).toHaveLength(1);
  });

  test("on the page, with the sign as text and as many lines as the row counts", async () => {
    const text_ = patch(
      "@@ -118,4 +118,5 @@\n a\n-b\n+c\n+d\n e\n@@ -130 +131 @@\n-f\n+g",
    );
    const files = [file("a.rs", { added: 3, removed: 2 })];
    await open(
      task("t1", files),
      serve({ t1: files }, { "a.rs": () => diffOf("a.rs", { text: text_ }) }),
    );
    await fromTask("a.rs");
    expect(lines("a.rs")).toEqual([
      "…",
      "118| |a",
      "119|-|b",
      "119|+|c",
      "120|+|d",
      "121| |e",
      "…",
      "130|-|f",
      "131|+|g",
    ]);
    expect(says("a.rs")).toBe("changed · +3 -2");
    expect(row("a.rs").textContent).not.toMatch(/@@|diff --git|index 1/);
  });
});

test("T-B4-14 no text to show", async () => {
  const LINK =
    "diff --git a/l b/l\nnew file mode 120000\nindex 0..1\n--- /dev/null\n+++ b/l\n@@ -0,0 +1 @@\n+../target\n\\ No newline at end of file\n";
  const files = ["bin", "link", "cut", "notin", "empty"].map((p) => file(p));
  await open(
    task("t1", files),
    serve(
      { t1: files },
      {
        bin: () => diffOf("bin", { binary: true, text: null }),
        link: () => diffOf("link", { text: LINK }),
        cut: () => diffOf("cut", { cut: true }),
        notin: () => {
          throw rpcError(-32602, "unknownPath");
        },
        empty: () => diffOf("empty", { text: "" }),
      },
    ),
  );
  await fromTask("bin");
  for (const { path } of files.slice(1)) {
    await click(fold(path));
  }
  expect(under("bin")).toBe(SAYS.binary);
  expect(lines("link")).toEqual(["1|+|../target", "No newline at end of file"]);
  expect(lines("cut")).toHaveLength(2);
  expect(under("cut")).toMatch(new RegExp(`${SAYS.cut}$`));
  expect(under("notin")).toBe(SAYS.notIn);
  expect(under("empty")).toBe(SAYS.failed);
});

test("T-B4-15 one read fails: it is asked for again only when its file is opened again", async () => {
  let ok = false;
  const s = await open(
    task(),
    serve(
      {},
      {
        "src/a.rs": (_, path) => {
          if (!ok) {
            throw rpcError(-32603);
          }
          return diffOf(path);
        },
      },
    ),
  );
  await fromTask();
  await click(fold("src/b.rs"));
  expect(under("src/a.rs")).toBe(SAYS.failed);
  expect(lines("src/b.rs")).toHaveLength(2);
  expect(rows()).toHaveLength(5);
  ok = true;
  await push(s, [conn("reconnecting")]);
  await push(s, [UP]);
  await tell(s, said("u9"));
  expect(under("src/a.rs")).toBe(SAYS.failed);
  await click(fold("src/a.rs"));
  await click(fold("src/a.rs"));
  expect(lines("src/a.rs")).toHaveLength(2);
  expect(asked(s)).toEqual(["src/a.rs", "src/b.rs", "src/a.rs"]);
});

test("T-B4-16 nothing of a path, a line or a summary comes alive", async () => {
  const files = [file(HS), file("javascript:x")];
  const s = await open(
    task("t1", files, HS),
    serve(
      { t1: files },
      {
        [HS]: () =>
          diffOf(HS, { text: patch(`@@ -0,0 +1,2 @@\n+${HS}\n+a\rb`) }),
      },
    ),
  );
  await openLists();
  await click(taskLink(HS_SHOWN));
  expect(asked(s)).toEqual([HS]);
  expect(text(pg().querySelector(".search-where"))).toBe(HS_SHOWN);
  const [first] = rows();
  expect(text(must(first).querySelector("code"))).toBe(HS_SHOWN);
  expect(must(first).querySelector("code")?.title).toBe(HS_SHOWN);
  expect(lines(HS)).toEqual([`1|+|${HS_SHOWN}`, "2|+|a<U+000D>b"]);
  plainText(pg());
  await click(fold("javascript:x"));
  plainText(pg());
});

describe("T-B4-19 by keyboard alone", () => {
  const stops = () =>
    Array.from(pg().querySelectorAll<HTMLElement>("button")).filter(
      (b) => b.tabIndex >= 0 && !b.matches(":disabled"),
    );

  test("the files are one Tab stop with arrow keys", async () => {
    await open(task("t1", many(150)), serve({ t1: many(150) }));
    await fromTask("f/002.rs");
    expect(focused()).toBe(fold("f/002.rs"));
    expect(pg().querySelector("ul")?.getAttribute("aria-description")).toBe(
      STOP_LIST_COPY,
    );
    await key("ArrowDown");
    expect(focused()).toBe(fold("f/003.rs"));
    expect(stops()).toEqual([
      button(pg(), SAYS.back),
      fold("f/003.rs"),
      must(more()),
    ]);
    await key("ArrowUp");
    await key("ArrowUp");
    expect(focused()).toBe(fold("f/001.rs"));
    await key("End");
    expect(focused()).toBe(fold("f/099.rs"));
    await key("Home");
    expect(focused()).toBe(fold("f/000.rs"));
    await key("ArrowRight");
    expect(isOpen("f/000.rs")).toBe(true);
    await key("ArrowLeft");
    expect(isOpen("f/000.rs")).toBe(false);
    const own = row("f/002.rs").querySelectorAll("[tabindex='0']");
    expect(Array.from(own).map((el) => el.className)).toEqual([
      expect.stringContaining("change-line"),
    ]);
  });

  test.each(["a task", "a card"])(
    "%s: the file it was opened from is the list's Tab stop",
    async (from) => {
      if (from === "a task") {
        await open(task());
        await fromTask("src/b.rs");
      } else {
        await openCard();
        await fromCard(REST, "c.rs");
      }
      const first = focused();
      expect(opened().map(fold)).toEqual([first]);
      expect(stops()).toEqual([button(pg(), SAYS.back), first]);
    },
  );

  test("an open hidden file's Show is a Tab stop after its row, and the focus goes to the row after it", async () => {
    const files = [file("a"), file(ENV, { hidden: "secretName" })];
    await open(
      heldTask(2),
      serve({ t1: files }, { [ENV]: hiddenDiff("secretName") }),
    );
    await click(must(gateLink()));
    act(() => {
      fold("a").focus();
    });
    await key("ArrowDown");
    await click(fold(ENV));
    expect(stops()).toEqual([button(pg(), SAYS.back), fold(ENV), show(ENV)]);
    act(() => {
      show(ENV).focus();
    });
    await click(show(ENV));
    expect(focused()).toBe(fold(ENV));
  });

  test("a fold says whether it is open", async () => {
    await open(task());
    await fromTask();
    expect(fold("src/a.rs").getAttribute("aria-expanded")).toBe("true");
    expect(fold("src/b.rs").getAttribute("aria-expanded")).toBe("false");
  });

  test("a list that comes late takes the focus to the file, unless the user went elsewhere", async () => {
    for (const away of [false, true]) {
      const list = new Deferred<unknown>();
      await open(task(), (fr) => {
        serve()(fr);
        fr.on("task.changes", () => list.promise);
      });
      await fromTask();
      expect(focused()).toBe(title());
      if (away) {
        act(() => {
          (chatRow("c1") as HTMLElement).focus();
        });
      }
      list.resolve({ files: FILES, total: 5 });
      await settle();
      expect(focused()).toBe(away ? chatRow("c1") : fold("src/a.rs"));
      next();
    }
  });
});

test("T-B4-54 a kind of hidden file that this window doesn't know stays hidden", async () => {
  const files = [file("a", { hidden: "laterKind" as "secretName" })];
  const s = await open(
    task("t1", files),
    serve({ t1: files }, { a: hiddenDiff("laterKind") }),
  );
  await fromTask("a");
  expect(buttons(row("a"), SAYS.show)).toHaveLength(1);
  expect(under("a")).not.toContain("old x");
  expect(reveals(s)).toEqual([]);
});

test("the card's link names its file for a screen reader", async () => {
  await openCard();
  await unfold(CRITICAL);
  expect(text(cardLink(CRITICAL, "a.rs"))).toBe(SAYS.link);
  expect(theCard().querySelectorAll("button button")).toHaveLength(0);
});

test("a newer gate card takes the link with it", async () => {
  const s = await open(heldTask(5));
  await tell(
    s,
    { type: "gateCardAnswered", cardId: "g1", answer: "tryAgain" },
    gateCard({ cardId: "g2", filesChanged: 6 }),
    WAITING,
  );
  expect(allLinks().map((b) => text(b))).toEqual(["6 files changed"]);
});
