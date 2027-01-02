// @vitest-environment jsdom
// B4 FN: file names in an answer that lead to the file's changes (b4-changes-view-tests.md T-B4-80, 81); how they look is in the preview's stage1-settled state.
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import { discardedU, must } from "./a4-fixtures";
import {
  CANARY,
  PRIVATE,
  SAYS,
  back,
  file,
  finished,
  hiddenDiff,
  landed,
  many,
  maybePage,
  open,
  opened,
  reveals,
  serve,
  task,
  under,
  useViews,
} from "./b4-fixtures";
import { click, next, sent, tell, text, turns, useO9Env } from "./o9-fixtures";
import {
  WAITING,
  answer,
  failedRun,
  gateCard,
  press,
  said,
} from "./ui2-fixtures";

useO9Env(["notify_waiting", "hold_close"]);
const views = useViews();

const MOD = "src/net/mod.rs";
const FILES = [
  file(MOD),
  file("src/old.rs", { status: "deleted" }),
  file(PRIVATE, { hidden: "denyRule" }),
  file("a b.txt"),
  file("Cargo.toml"),
  file("crates/x/lib.rs"),
  file("lib.rs"),
];
const configure = serve({ t1: FILES }, { [PRIVATE]: hiddenDiff("denyRule") });

const links = () =>
  Array.from(
    document.querySelectorAll<HTMLButtonElement>(
      'button[data-from^="change:in:"]',
    ),
  );
const names = () => links().map((b) => b.textContent);
const link = (path: string, at = 0) =>
  must(links().filter((b) => b.textContent === path)[at]);

// A finished task whose last answer is this text, not a summary.
const spoken = (words: string, files = FILES): ChatEvent[] => [
  said("u1"),
  { type: "taskState", taskId: "t1", state: "running" },
  ...answer("m1", words),
  finished("t1", files),
];

const heldEvents = (words: string): ChatEvent[] => [
  ...spoken(words).slice(0, -1),
  failedRun(),
  gateCard({ filesChanged: FILES.length }),
  WAITING,
];

describe("T-B4-80 what becomes a link", () => {
  test.each(["a summary", "an answer"])(
    "%s: each changed file's whole path as code",
    async (how) => {
      const words = [
        `Changed \`${MOD}\` and **\`src/old.rs\`**.`,
        `- \`${PRIVATE}\`\n- \`a b.txt\``,
        "| file |\n| --- |\n| `Cargo.toml` |",
      ].join("\n\n");
      const s = await open(
        how === "a summary" ? task("t1", FILES, words) : spoken(words),
        configure,
      );
      expect(names()).toEqual([
        MOD,
        "src/old.rs",
        PRIVATE,
        "a b.txt",
        "Cargo.toml",
      ]);
      expect(sent(s, "task.changes")).toEqual([]);
      expect(sent(s, "task.diff")).toEqual([]);
    },
  );

  test.each([
    ["a bare name", "`mod.rs`"],
    ["a part of the path", "`net/mod.rs`"],
    ["one letter less", "`src/net/mod.r`"],
    ["one letter more", "`src/net/mod.rs2`"],
    ["its folder", "`src/net/`"],
    ["a longer folder", "`xsrc/net/mod.rs`"],
    ["a dot before it", "`./src/net/mod.rs`"],
    ["a slash before it", "`/src/net/mod.rs`"],
    ["backslashes", "`src\\net\\mod.rs`"],
    ["another letter case", "`SRC/net/mod.rs`"],
    ["the whole path on the disk", "`C:\\work\\beta\\src\\net\\mod.rs`"],
    ["a line number", "`src/net/mod.rs:12`"],
    ["a command", "`cat src/net/mod.rs`"],
    ["two paths", "`src/net/mod.rs src/old.rs`"],
    ["a zero-width space", "`src/net/\u200bmod.rs`"],
    ["a Cyrillic letter", "`src/net/m\u043ed.rs`"],
    ["an invented file", "`src/net/made_up.rs`"],
    ["a file that wasn't changed", "`README.md`"],
    ["no code marks", "src/net/mod.rs"],
    ["a code block", "```\nsrc/net/mod.rs\n```"],
    ["the model's own link", "[`src/net/mod.rs`](https://example.com)"],
    ["a top folder's file whose name another one has", "`lib.rs`"],
  ])("no link: %s", async (_, words) => {
    await open(task("t1", FILES, `See ${words}`), configure);
    expect(text(document.querySelector(".answer"))).toContain("See");
    expect(names()).toEqual([]);
  });

  test("a top folder's file is no link while not all changed files are known", async () => {
    const files = [file("Cargo.toml"), ...many(100)];
    await open(
      task("t1", files, "`Cargo.toml` and `f/003.rs`"),
      serve({ t1: files }),
    );
    expect(names()).toEqual(["f/003.rs"]);
  });

  test("a press opens the page at that file, and Back and Esc lead to the link", async () => {
    const s = await open(
      task("t1", FILES, `\`src/old.rs\` and \`${PRIVATE}\``),
      configure,
    );
    await click(link("src/old.rs"));
    expect(opened()).toEqual(["src/old.rs"]);
    expect(views.at(-1)?.getAttribute("data-path")).toBe("src/old.rs");
    expect(sent(s, "task.changes")).toEqual([
      { chatId: "c3", taskId: "t1", from: 0 },
    ]);
    await back();
    await landed(/^change:in:t1:src\/old\.rs$/);
    await click(link(PRIVATE));
    expect(under(PRIVATE)).toBe(`${SAYS.denyRule} ${SAYS.show}`);
    expect(document.body.textContent).not.toContain(CANARY);
    expect(reveals(s)).toEqual([]);
    await press("Escape");
    await landed(/^change:in:t1:private\/b\.txt$/);
    expect(document.activeElement).toBe(link(PRIVATE));
  });

  test("named twice, Back leads to the one that was pressed", async () => {
    await open(
      task("t1", FILES, `First \`${MOD}\`, then \`${MOD}\` again`),
      configure,
    );
    await click(link(MOD, 1));
    await back();
    await landed(/^change:in:t1:src\/net\/mod\.rs/);
    expect(document.activeElement).toBe(link(MOD, 1));
  });
});

describe("T-B4-81 in which answer", () => {
  const says = (taskId: string, words = `of ${taskId} \`${MOD}\``) =>
    task(taskId, FILES, words);
  const inAnswers = () =>
    links().map((b) => text(b.closest(".answer")).slice(0, 5));

  test("only the last answer of the newest finished task", async () => {
    await open(
      [
        ...says("t1"),
        said("u2"),
        { type: "taskState", taskId: "t2", state: "running" },
        ...answer("m2", `early \`${MOD}\``),
        ...answer("m3", `later \`${MOD}\``),
        finished("t2", FILES),
      ],
      configure,
    );
    expect(inAnswers()).toEqual(["later"]);
  });

  test("the links stay while a next task runs, and go when it has finished", async () => {
    for (const commit of ["abcdef1", null]) {
      const s = await open(says("t1"), configure);
      await tell(
        s,
        said("u2"),
        { type: "taskState", taskId: "t2", state: "running" },
        ...answer("m2", `now \`${MOD}\``),
      );
      await turns(s, "running");
      expect(inAnswers()).toEqual(["of t1"]);
      await tell(s, finished("t2", [file("x/y")], { commit }));
      await turns(s, "idle");
      expect(inAnswers()).toEqual([]);
      next();
    }
  });

  test.each<[string, ChatEvent[]]>([
    ["a held task", heldEvents(`\`${MOD}\``)],
    [
      "a discarded task",
      [...spoken(`\`${MOD}\``).slice(0, -1), discardedU("t1")],
    ],
    [
      "a task without a commit",
      [
        ...spoken(`\`${MOD}\``).slice(0, -1),
        finished("t1", FILES, { commit: null }),
      ],
    ],
  ])("%s has none", async (_, events) => {
    await open(events, configure);
    expect(document.body.textContent).toContain(MOD);
    expect(names()).toEqual([]);
  });

  test("a held task that was marked done has them", async () => {
    await open(
      [
        ...heldEvents(`\`${MOD}\``),
        { type: "gateCardAnswered", cardId: "g1", answer: "markDone" },
        finished("t1", FILES, { by: "user" }),
      ],
      configure,
    );
    expect(names()).toEqual([MOD]);
  });

  test("the first 100 files only", async () => {
    const files = many(101);
    await open(
      task("t1", files, "`f/099.rs` and `f/100.rs`"),
      serve({ t1: files }),
    );
    expect(names()).toEqual(["f/099.rs"]);
    await click(link("f/099.rs"));
    expect(maybePage()).not.toBeNull();
  });
});
