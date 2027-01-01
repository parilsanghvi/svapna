// @vitest-environment jsdom
// B4 CV8, CV9, CV11: hidden files, what counts for the review card, and what happens while the changes page is open (b4-changes-view-tests.md T-B4-20 to 22, 28, 30 to 34, 36 to 39).
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { GateCardAnswer } from "../generated/GateCardAnswer";
import { conn, disconnected, note, push, rpcError, settle } from "./harness";
import { discardedU, must } from "./a4-fixtures";
import {
  BRING,
  CANARY,
  CRITICAL,
  type Diffs,
  ENV,
  FILES,
  HeldDiffs,
  KEEP,
  KINDS,
  NOTE,
  PRIVATE,
  REST,
  SAYS,
  WEAKENED,
  WHOLE,
  alerts,
  asked,
  back,
  cardFile,
  diffOf,
  file,
  finished,
  fold,
  fromCard,
  fromTask,
  gateLink,
  gone,
  heldTask,
  hiddenDiff,
  landed,
  lines,
  many,
  maybePage,
  noWrites,
  open,
  openCard,
  openStore,
  opened,
  patch,
  paths,
  pg,
  readOnly,
  reveals,
  reviewCard,
  row,
  rows,
  says,
  section,
  serve,
  show,
  task,
  theCard,
  top,
  under,
  unfold,
  useViews,
  waitsFor,
} from "./b4-fixtures";
import {
  START,
  type Setup9,
  UP,
  button,
  buttons,
  chatRow,
  click,
  key,
  next,
  sent,
  tell,
  text,
  useO9Env,
} from "./o9-fixtures";
import { press, said } from "./ui2-fixtures";

useO9Env(["notify_waiting"]);
useViews();

const SHOW_CARD = "Show this file";
const COPY_GONE = "The private copy of this task can't be read any more.";
const NOT_LOADED = "This diff wasn't loaded.";
const over = () => text(pg().querySelector(".change-over"));

// A finished task with one hidden file of this kind.
function openHidden(
  why: string,
  answer: Diffs[string] = hiddenDiff(why),
): Promise<Setup9> {
  const files = [file("h", { hidden: why as "secretName" })];
  return open(task("t1", files), serve({ t1: files }, { h: answer }));
}

describe("T-B4-20 why a file is hidden, and Show", () => {
  test.each(KINDS)("%s", async (why) => {
    const s = await openHidden(why);
    await fromTask("h");
    const line = `${SAYS[why]} ${SAYS.show}`;
    expect(under("h")).toBe(line);
    if (why !== "secretName") {
      expect(under("h")).not.toMatch(/secret/i);
    }
    await click(fold("h"));
    await click(fold("h"));
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    await tell(s, said("u9"));
    expect(under("h")).toBe(line);
    expect(reveals(s)).toEqual([]);
    await click(show("h"));
    expect(sent(s, "task.diff").at(-1)).toEqual({
      chatId: "c3",
      taskId: "t1",
      path: "h",
      reveal: true,
    });
    expect(lines("h")).toEqual([`1|+|${CANARY}`]);
    expect(buttons(row("h"), SAYS.show)).toEqual([]);
    expect(reveals(s)).toEqual(["h"]);
  });

  test("binary and cut of a hidden answer are not read before Show", async () => {
    await openHidden("denyRule", (reveal) => ({
      ...diffOf("h"),
      text: null,
      hidden: "denyRule",
      binary: true,
      cut: !reveal,
    }));
    await fromTask("h");
    expect(under("h")).toBe(`${SAYS.denyRule} ${SAYS.show}`);
    await click(show("h"));
    expect(under("h")).toBe(SAYS.binary);
  });

  test("two presses ask once", async () => {
    const d = new HeldDiffs();
    const s = await open(task(), d.configure);
    await fromTask();
    await d.answer("src/a.rs", hiddenDiff("denyRule")(false));
    const button_ = show("src/a.rs");
    await click(button_);
    await click(button_);
    expect(reveals(s)).toEqual(["src/a.rs"]);
  });

  test.each(["an error", "no text"])(
    "%s to Show is said, never an empty diff, and it can be pressed again",
    async (how) => {
      let ok = false;
      const s = await openHidden("besideHidden", (reveal) => {
        if (reveal && !ok) {
          if (how === "an error") {
            throw rpcError(-32603);
          }
          return { ...hiddenDiff("besideHidden")(true), text: "" };
        }
        return hiddenDiff("besideHidden")(reveal);
      });
      await fromTask("h");
      await click(show("h"));
      expect(under("h")).toBe(
        `${SAYS.besideHidden} ${SAYS.show}${SAYS.failed}`,
      );
      ok = true;
      await click(show("h"));
      expect(lines("h")).toEqual([`1|+|${CANARY}`]);
      expect(reveals(s)).toHaveLength(2);
    },
  );
});

describe("T-B4-21 the text goes when the page closes", () => {
  const LEAVE: [string, (s: Setup9) => Promise<void>][] = [
    ["Back", back],
    ["Esc", () => press("Escape")],
    ["another chat", () => click(chatRow("c1"))],
    [
      "Memory",
      (s) =>
        openStore(() => {
          s.store.openMemory({ kind: "user" });
        }),
    ],
  ];

  test.each(LEAVE)("a task's, by %s", async (_, leave) => {
    const s = await openHidden("denyRule");
    await fromTask("h");
    await click(show("h"));
    expect(pg().textContent).toContain(CANARY);
    await leave(s);
    gone(s);
    await openStore(() => {
      s.store.openChat("c3");
    });
    await fromTask("h");
    expect(under("h")).toBe(`${SAYS.denyRule} ${SAYS.show}`);
    expect(reveals(s)).toHaveLength(1);
  });

  test.each(LEAVE)("a card's, by %s", async (_, leave) => {
    for (const path of [ENV, PRIVATE]) {
      const s = await openCard();
      await fromCard(CRITICAL, path);
      await click(show(path));
      expect(pg().textContent).toContain(CANARY);
      await leave(s);
      gone(s);
      next();
    }
  });

  test("shown on the card, it is hidden on the page; shown on the page, it is hidden on the card", async () => {
    const s = await openCard();
    await unfold(CRITICAL);
    await click(button(cardFile(CRITICAL, PRIVATE), SHOW_CARD));
    expect(text(theCard())).toContain(CANARY);
    await fromCard(CRITICAL, PRIVATE);
    expect(under(PRIVATE)).toBe(`${SAYS.denyRule} ${SAYS.show}`);
    gone(s);
    await click(show(PRIVATE));
    await back();
    expect(text(cardFile(CRITICAL, PRIVATE))).toContain(
      `${SAYS.denyRule} ${SHOW_CARD}`,
    );
    gone(s);
  });
});

describe("T-B4-22 answers after the page closed", () => {
  test("the list, and the second hundred", async () => {
    const s = await open(task("t1", many(150)), serve({ t1: many(150) }));
    const first = s.fr.hold("task.changes");
    await fromTask("f/007.rs");
    await back();
    first.resolve({ files: many(100), total: 150 });
    await settle();
    expect(s.store.getSnapshot().changes).toBeNull();
    expect(asked(s)).toEqual([]);
    await fromTask("f/007.rs");
    const second = s.fr.hold("task.changes");
    await click(button(pg(), SAYS.more));
    await back();
    await fromTask("f/008.rs");
    second.resolve({ files: many(150).slice(100), total: 150 });
    await settle();
    expect(rows()).toHaveLength(100);
    expect(asked(s)).toEqual(["f/007.rs", "f/008.rs"]);
  });

  test("a diff of another task's page with the same path", async () => {
    const d = new HeldDiffs();
    const s = await open([...task(), ...task("t2")], d.configure);
    await fromTask("src/a.rs", 0);
    await back();
    await fromTask("src/a.rs", 1);
    await d.answer(
      "src/a.rs",
      diffOf("src/a.rs", { text: patch(`@@ -0,0 +1 @@\n+${CANARY}`) }),
    );
    expect(under("src/a.rs")).toBe(SAYS.loading);
    gone(s);
    await d.answer("src/a.rs");
    expect(lines("src/a.rs")).toHaveLength(2);
  });

  test("a revealed one neither shows nor counts on the card", async () => {
    const d = new HeldDiffs();
    const s = await openCard(
      reviewCard({
        sections: [section("criticalPaths", [PRIVATE], { flagged: true })],
      }),
      d.configure,
    );
    await unfold(CRITICAL);
    await d.answer(PRIVATE, hiddenDiff("denyRule")(false));
    await fromCard(CRITICAL, PRIVATE);
    await click(show(PRIVATE));
    await back();
    await d.answer(PRIVATE, hiddenDiff("denyRule")(true));
    gone(s);
    expect(waitsFor()).toContain(CRITICAL);
  });
});

test("T-B4-28 what the diff says of a file counts, not what the list said before a rule changed", async () => {
  const files = [
    file("new", { added: 1, removed: 0 }),
    file("old", { hidden: "denyRule" }),
  ];
  const s = await open(
    task("t1", files),
    serve({ t1: files }, { new: hiddenDiff("denyRule") }),
  );
  await fromTask("new");
  await click(fold("old"));
  expect(under("new")).toBe(`${SAYS.denyRule} ${SAYS.show}`);
  expect(says("new")).toBe("changed · you told svapna not to read it");
  expect(lines("old")).toHaveLength(2);
  expect(says("old")).toBe("changed · +1 -1");
  expect(reveals(s)).toEqual([]);
});

describe("T-B4-30 seen on the page, counted on the card", () => {
  test("once its section is unfolded, and without asking again", async () => {
    const s = await openCard();
    await fromCard(WEAKENED, "a.rs");
    await click(fold("t.rs"));
    await back();
    expect(waitsFor()).toBe(`Open ${CRITICAL} to bring this back.`);
    next();

    const d = await openCard();
    await fromCard(REST, "c.rs");
    await click(fold("a.rs"));
    await click(fold("t.rs"));
    await back();
    expect(waitsFor()).toContain(WEAKENED);
    const before = asked(d).length;
    await unfold(WEAKENED);
    expect(asked(d)).toHaveLength(before);
    expect(waitsFor()).toBe(`Open ${CRITICAL} to bring this back.`);
    noWrites(s);
  });

  test("one that is out or failed on the page counts nothing", async () => {
    const d = new HeldDiffs();
    await openCard(
      reviewCard({
        sections: [section("criticalPaths", ["a.rs"], { flagged: true })],
      }),
      d.configure,
    );
    await fromCard(CRITICAL, "a.rs");
    await back();
    expect(waitsFor()).toContain(CRITICAL);
    await d.answer("a.rs", rpcError(-32603));
    expect(waitsFor()).toContain(CRITICAL);
  });

  test("shown on the card first, it still counts after a visit to the page", async () => {
    await openCard();
    await unfold(WEAKENED);
    expect(waitsFor()).toBe(`Open ${CRITICAL} to bring this back.`);
    await fromCard(WEAKENED, "a.rs");
    await back();
    expect(waitsFor()).toBe(`Open ${CRITICAL} to bring this back.`);
  });
});

test("T-B4-31 one file isn't the section", async () => {
  const d = new HeldDiffs();
  const s = await openCard(reviewCard(), d.configure);
  await unfold(CRITICAL);
  await fromCard(CRITICAL, "a.rs");
  await d.answer("a.rs");
  expect(lines("a.rs")).toHaveLength(2);
  await back();
  const waits = () => {
    expect(waitsFor()).toContain(CRITICAL);
  };
  waits();
  await d.answer(ENV, hiddenDiff("secretName")(false));
  waits();
  await d.answer(PRIVATE, hiddenDiff("denyRule")(false));
  waits();
  await unfold(WEAKENED);
  await d.answer("t.rs");
  expect(waitsFor()).toBe(`Open ${CRITICAL} to bring this back.`);
  await click(button(cardFile(CRITICAL, PRIVATE), SHOW_CARD));
  waits();
  await d.answer(PRIVATE, hiddenDiff("denyRule")(true));
  expect(waitsFor()).toBeNull();
  await click(button(theCard(), BRING));
  const [answer] = sent(s, "review.answer");
  expect(must(answer).opened).toEqual(["criticalPaths", "weakenedTests"]);
  expect(must(answer).answer).toBe("bringBack");
});

describe("T-B4-32 what counts as shown", () => {
  const one = (answer: Diffs[string]) =>
    openCard(
      reviewCard({
        sections: [section("criticalPaths", ["x"], { flagged: true })],
      }),
      serve({}, { x: answer }),
    );
  const failing = () => {
    throw rpcError(-32603);
  };

  test.each<[string, Diffs[string], boolean]>([
    ["text", () => diffOf("x"), true],
    ["a binary file", () => diffOf("x", { binary: true, text: null }), true],
    ["a cut text", () => diffOf("x", { cut: true }), true],
    ["a secret name's hidden line", hiddenDiff("secretName"), true],
    ["a denied file's hidden line", hiddenDiff("denyRule"), false],
    ["a file beside a removed hidden one", hiddenDiff("besideHidden"), false],
    ["rules that can't be read", hiddenDiff("rulesUnreadable"), false],
    ["a kind this window doesn't know", hiddenDiff("laterKind"), false],
    ["a failed one", failing, false],
  ])("%s", async (_, answer, counts) => {
    const s = await one(answer);
    await fromCard(CRITICAL, "x");
    await back();
    expect(waitsFor() === null).toBe(counts);
    expect(reveals(s)).toEqual([]);
  });

  test.each([
    ["on the page", "text"],
    ["on the page", "binary"],
    ["on the page", "cut"],
    ["on the card", "text"],
  ])("a denied file after Show %s, with %s", async (where, what) => {
    await one((reveal) => ({
      ...hiddenDiff("denyRule")(reveal),
      ...(what === "binary" ? { binary: true, text: null } : {}),
      cut: what === "cut",
    }));
    await unfold(CRITICAL);
    expect(waitsFor()).not.toBeNull();
    if (where === "on the page") {
      await fromCard(CRITICAL, "x");
      await click(show("x"));
      await back();
    } else {
      await click(button(cardFile(CRITICAL, "x"), SHOW_CARD));
    }
    expect(waitsFor()).toBeNull();
    await click(chatRow("c1"));
    await click(chatRow("c3"));
    expect(waitsFor()).toBeNull();
  });

  test("a Show that failed doesn't count, and a later failure takes nothing back", async () => {
    let ok = false;
    await one((reveal) =>
      reveal && !ok ? failing() : hiddenDiff("denyRule")(reveal),
    );
    await fromCard(CRITICAL, "x");
    await click(show("x"));
    await back();
    expect(waitsFor()).not.toBeNull();
    ok = true;
    await fromCard(CRITICAL, "x");
    await click(show("x"));
    await back();
    expect(waitsFor()).toBeNull();
    ok = false;
    await fromCard(CRITICAL, "x");
    await click(show("x"));
    await back();
    expect(waitsFor()).toBeNull();
  });
});

test("T-B4-33 nothing flagged: every file seen on the page, then Show the whole change", async () => {
  const s = await openCard(
    reviewCard({ sections: [section("rest", ["c.rs", PRIVATE])] }),
  );
  await fromCard("Changed files", "c.rs");
  await click(fold(PRIVATE));
  await click(show(PRIVATE));
  await back();
  expect(button(theCard(), BRING).disabled).toBe(true);
  await unfold(WHOLE);
  expect(button(theCard(), BRING).disabled).toBe(false);
  expect(reveals(s)).toEqual([PRIVATE]);
  await click(button(theCard(), BRING));
  expect(sent(s, "review.answer")[0]?.opened).toEqual(["diff"]);
});

describe("T-B4-34 another card, and the page's powers", () => {
  test("a newer card starts with nothing counted", async () => {
    const s = await openCard();
    await fromCard(WEAKENED, "a.rs");
    await click(fold("t.rs"));
    await tell(s, reviewCard({ cardId: "rv2" }));
    expect(over()).toBe(
      "This review isn't waiting any more, so nothing more is loaded here.",
    );
    await back();
    expect(waitsFor()).toContain(WEAKENED);
    expect(waitsFor()).toContain(CRITICAL);
  });

  test("the page has no control that answers", async () => {
    const s = await openCard();
    await fromCard(CRITICAL, PRIVATE);
    for (const name of [BRING, KEEP, "Discard", "Mark done", "Open all"]) {
      expect(buttons(pg(), name)).toEqual([]);
    }
    for (const k of ["y", "n", "a", "b", "k", "Enter"]) {
      await key(k, pg());
    }
    expect(maybePage()).not.toBeNull();
    noWrites(s);
    expect(reveals(s)).toEqual([]);
  });
});

describe("T-B4-36 answered or discarded while the page is open", () => {
  const REVIEW_OVER =
    "This review isn't waiting any more, so nothing more is loaded here.";
  const HELD_OVER =
    "This task doesn't wait for you any more, so nothing more is loaded here.";
  const gateAnswer = (answer: GateCardAnswer): ChatEvent => ({
    type: "gateCardAnswered",
    cardId: "g1",
    answer,
  });
  const ENDS: [string, ChatEvent][] = [
    ["Let it try again", gateAnswer("tryAgain")],
    ["Mark done anyway", gateAnswer("markDone")],
    ["Keep working", gateAnswer("keepWorking")],
    ["Discard", discardedU("t1")],
  ];

  test.each(ENDS)("a held task: %s", async (_, end) => {
    const files = [
      file("a", { added: 1, removed: 1 }),
      file("h", { hidden: "denyRule" }),
      ...many(150),
    ];
    const s = await open(
      heldTask(files.length),
      serve({ t1: files }, { h: hiddenDiff("denyRule") }),
    );
    await click(must(gateLink()));
    await click(fold("a"));
    await click(fold("h"));
    const out = s.fr.hold("task.diff");
    await click(fold("f/001.rs"));
    await tell(s, end);
    expect(over()).toBe(HELD_OVER);
    expect(pg().textContent.split(HELD_OVER)).toHaveLength(2);
    out.resolve(diffOf("f/001.rs"));
    await settle();
    expect(under("f/001.rs")).not.toBe(SAYS.loading);
    const before = asked(s).length;
    expect(lines("a")).toHaveLength(2);
    await click(fold("a"));
    await click(fold("a"));
    expect(lines("a")).toHaveLength(2);
    expect(show("h").disabled).toBe(true);
    expect(button(pg(), SAYS.more).disabled).toBe(true);
    await click(fold("f/002.rs"));
    expect(under("f/002.rs")).toBe(NOT_LOADED);
    expect(asked(s)).toHaveLength(before);
    expect(sent(s, "task.changes")).toHaveLength(1);
    expect(top()).toBe("Changes 152 files");
  });

  const CARD_ENDS: [string, ChatEvent][] = [
    [
      "kept in another window",
      { type: "reviewCardAnswered", cardId: "rv1", answer: "keep" },
    ],
    [
      "brought back in another window",
      { type: "reviewCardAnswered", cardId: "rv1", answer: "bringBack" },
    ],
    ["replaced", reviewCard({ cardId: "rv2" })],
  ];

  test.each(CARD_ENDS)("a review card: %s", async (_, end) => {
    const s = await openCard();
    await fromCard(REST, "c.rs");
    await click(fold(PRIVATE));
    await click(show(PRIVATE));
    await click(fold(ENV));
    await tell(s, end);
    expect(over()).toBe(REVIEW_OVER);
    const before = asked(s).length;
    expect(lines("c.rs")).toHaveLength(2);
    await click(fold("c.rs"));
    await click(fold("c.rs"));
    expect(lines("c.rs")).toHaveLength(2);
    expect(show(ENV).disabled).toBe(true);
    await click(fold("t.rs"));
    expect(under("t.rs")).toBe(NOT_LOADED);
    expect(asked(s)).toHaveLength(before);
    await back();
    gone(s);
  });

  test.each(CARD_ENDS)(
    "a diff that was out when the card was %s doesn't load for ever",
    async (_, end) => {
      const d = new HeldDiffs();
      const s = await openCard(reviewCard(), d.configure);
      await fromCard(REST, "c.rs");
      expect(under("c.rs")).toBe(SAYS.loading);
      await tell(s, end);
      await d.answer("c.rs");
      expect(under("c.rs")).not.toBe(SAYS.loading);
    },
  );
});

describe("T-B4-37 the private copy is damaged or gone", () => {
  const damaged = (from: () => boolean) => (s: Setup9["fr"]) => {
    serve()(s);
    for (const method of ["task.changes", "task.diff"] as const) {
      const files = { files: FILES, total: FILES.length };
      s.on(method, (p) => {
        if (from()) {
          throw readOnly();
        }
        return method === "task.changes" ? files : diffOf(p.path as string);
      });
    }
  };

  test("while the page is open: the list stays and the file says why", async () => {
    let bad = false;
    await open(
      task(),
      damaged(() => bad),
    );
    await fromTask();
    bad = true;
    await click(fold("src/b.rs"));
    expect(under("src/b.rs")).toBe(COPY_GONE);
    expect(lines("src/a.rs")).toHaveLength(2);
    expect(rows()).toHaveLength(5);
    expect(says("src/gone.rs")).toBe("deleted · -9");
  });

  test("before it: the files the chat has, without counts", async () => {
    const files = many(150);
    await open(
      task("t1", files),
      damaged(() => true),
    );
    await fromTask("f/007.rs");
    expect(alerts()).toEqual([COPY_GONE]);
    expect(top()).toBe("Changes 150 files");
    expect(paths()).toEqual(files.slice(0, 100).map((f) => f.path));
    expect(opened()).toEqual(["f/007.rs"]);
    expect(says("f/008.rs")).toBe("changed");
    expect(under("f/007.rs")).toBe(COPY_GONE);
    expect(buttons(pg(), SAYS.more)).toEqual([]);
  });

  test("a held task: the line stands alone", async () => {
    await open(
      heldTask(5),
      damaged(() => true),
    );
    await click(must(gateLink()));
    expect(alerts()).toEqual([COPY_GONE]);
    expect(rows()).toEqual([]);
    expect(pg().textContent).not.toMatch(/\b0 files/);
  });

  test("other reasons of a list that can't be read", async () => {
    for (const [e, words] of [
      [
        rpcError(-32602, "noChange"),
        "svapna has no stored change for this task any more.",
      ],
      [rpcError(-32603), "svapna couldn't load this change."],
    ] as const) {
      await open(heldTask(5), (fr) => {
        fr.on("task.changes", () => {
          throw e;
        });
      });
      await click(must(gateLink()));
      expect(alerts()).toEqual([words]);
      next();
    }
  });

  test("a card's file says what the card says", async () => {
    await openCard(
      reviewCard(),
      serve(
        {},
        {
          "c.rs": () => {
            throw readOnly();
          },
        },
      ),
    );
    await fromCard(REST, "c.rs");
    expect(under("c.rs")).toBe(SAYS.failed);
  });
});

test("T-B4-37 another window deletes the chat: the page says why nothing loads, and Back works", async () => {
  const s = await open(
    task(),
    serve(
      {},
      {
        "src/b.rs": () => {
          throw rpcError(-32602, "unknownChat");
        },
      },
    ),
  );
  await fromTask();
  await push(s, [note("chat.deleted", { chatId: "c3" })]);
  await click(fold("src/b.rs"));
  expect(under("src/b.rs")).toBe(SAYS.failed);
  await back();
  expect(maybePage()).toBeNull();
});

test("T-B4-38 the connection drops and comes back", async () => {
  const d = new HeldDiffs();
  const s = await open(task(), d.configure);
  await fromTask();
  await d.answer("src/a.rs");
  await click(fold("z/kind"));
  await d.answer("z/kind", hiddenDiff("denyRule")(false));
  await click(fold("src/b.rs"));
  await push(s, [conn("reconnecting")]);
  await d.answer("src/b.rs", disconnected());
  await click(fold("src/gone.rs"));
  expect(lines("src/a.rs")).toHaveLength(2);
  expect(under("src/b.rs")).toBe(SAYS.failed);
  expect(under("src/gone.rs")).toBe(SAYS.failed);
  expect(show("z/kind").disabled).toBe(true);
  const before = asked(s);
  await push(s, [UP]);
  expect(asked(s)).toEqual(before);
  expect(show("z/kind").disabled).toBe(false);
  await click(fold("src/b.rs"));
  await click(fold("src/b.rs"));
  await d.answer("src/b.rs");
  expect(lines("src/b.rs")).toHaveLength(2);
  expect(reveals(s)).toEqual([]);
});

test.each(["a held task", "a card"])(
  "T-B4-38 %s still waits after the connection came back",
  async (what) => {
    const s = await (what === "a card" ? openCard() : open(heldTask(5)));
    await (what === "a card"
      ? fromCard(REST, "c.rs")
      : click(must(gateLink())));
    await push(s, [conn("reconnecting")]);
    expect(pg().querySelector(".change-over")).toBeNull();
    await push(s, [UP]);
    expect(pg().querySelector(".change-over")).toBeNull();
    const before = asked(s).length;
    await click(fold(what === "a card" ? "a.rs" : "src/a.rs"));
    expect(asked(s)).toHaveLength(before + 1);
  },
);

test("T-B4-38 opened while there is no connection, it says so and has the chat's files", async () => {
  const s = await open(task());
  await push(s, [conn("reconnecting")]);
  await fromTask();
  expect(alerts()).toEqual(["Not connected"]);
  expect(rows()).toHaveLength(5);
  expect(sent(s, "task.changes")).toEqual([]);
});

test("T-B4-39 a new task in the chat changes nothing on a finished task's page", async () => {
  const s = await open(task());
  await fromTask();
  const before = pg().textContent.replace(NOTE.hint, "");
  expect(pg().textContent).toContain(NOTE.hint);
  await tell(
    s,
    said("u2"),
    { type: "taskState", taskId: "t2", state: "running" },
    finished("t2", [file("other.rs")]),
  );
  expect(pg().textContent).toBe(before);
  expect(pg().querySelector(".change-over")).toBeNull();
  await click(fold("src/b.rs"));
  expect(lines("src/b.rs")).toHaveLength(2);
  await back();
  await landed(/^change:t1:src\/a\.rs$/);
});

test("T-B4-52 the window's console and storage hold no path and no line", async () => {
  const said2: unknown[] = [];
  const real = { ...console };
  for (const name of ["log", "info", "warn", "error", "debug"] as const) {
    console[name] = (...all: unknown[]) => {
      said2.push(...all);
    };
  }
  try {
    const s = await open(
      [...START, finished("t1", [file(CANARY), file("b")])],
      serve(
        { t1: [file(CANARY), file("b")] },
        {
          [CANARY]: () => {
            throw rpcError(-32603);
          },
        },
      ),
    );
    await fromTask(CANARY);
    await click(fold("b"));
    expect(asked(s)).toEqual([CANARY, "b"]);
  } finally {
    Object.assign(console, real);
  }
  expect(said2.map(String).join("\n")).not.toMatch(
    new RegExp(`${CANARY}|new b`),
  );
  for (const kept of [localStorage, sessionStorage]) {
    expect(JSON.stringify(Object.entries(kept))).not.toContain(CANARY);
  }
});
