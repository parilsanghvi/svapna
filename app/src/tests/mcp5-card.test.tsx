// @vitest-environment jsdom
// V2.6 MCP5 5c: the card before a call to an MCP tool and before a program starts (docs/specs/mcp5-screens-tests.md, T-MCP5-69 to T-MCP5-78).
import { describe, expect, test } from "vitest";
import type { OutsideBefore } from "../generated/OutsideBefore";
import type { OutsideWhy } from "../generated/OutsideWhy";
import type { ServerKey } from "../model/serverCopy";
import { must } from "./a4-fixtures";
import { composer, conn, push, rpcError } from "./harness";
import {
  type Call,
  TASK,
  THREE,
  TWO,
  answered,
  answers,
  asks,
  buttonsOf,
  call,
  card,
  cardOf,
  filled,
  goneOf,
  hiddenOf,
  hit,
  inputOf,
  inputs,
  later,
  line,
  linesNow,
  openCard,
  openChat5,
  pairs,
  reasons,
  result,
  says,
  showAll,
  shownOf,
  start,
  told,
  useCardEnv,
  used,
} from "./mcp5-chat-fixtures";
import { has, press, t, words } from "./mcp5-fixtures";
import { UP, click, next, useO9Env } from "./o9-fixtures";

useO9Env(["notify_waiting"]);
useCardEnv();

const PLACE = () => must(card().querySelector(".out-place"));
const HEAD = () => must(card().querySelector(".out-head"));

describe("T-MCP5-69 who, what and which data", () => {
  test("the tool, the server and its address, and each value whole, also those that look like nothing", async () => {
    await openCard(
      call({
        input: {
          text: "two\nlines",
          empty: "",
          none: null,
          no: false,
          zero: 0,
          list: [1, "a"],
          group: { a: { b: true } },
        },
      }),
      THREE,
    );
    expect(words(HEAD())).toBe("create_comment on Tracker");
    expect(HEAD().querySelector("code")?.textContent).toBe("create_comment");
    expect(words(PLACE())).toBe("https://tools.example.test/mcp");
    expect(says("card.service")).toBe(true);
    expect(says("card.sent")).toBe(true);
    expect([...inputs().keys()]).toEqual([
      "text",
      "empty",
      "none",
      "no",
      "zero",
      "list",
      "group",
    ]);
    expect(
      ["text", "none", "no", "zero", "list"].map((name) => shownOf(name)),
    ).toEqual(["two\nlines", "null", "false", "0", '[1, "a"]']);
    expect(JSON.parse(shownOf("group"))).toEqual({ a: { b: true } });
    expect(says("card.covers", { project: "alpha" })).toBe(true);
  });

  test("no input, a program and a service on this PC have their own words", async () => {
    for (const [patch, key] of [
      [{ isProgram: true, place: "npx -y files" }, "risk.program"],
      [{ place: "http://localhost:4100/mcp" }, "risk.local"],
      [{ place: "https://localhost.example.test/" }, "card.service"],
    ] as const) {
      await openCard(call({ ...patch, input: {} }));
      expect(says("card.nothing")).toBe(true);
      expect(says(key)).toBe(true);
      expect(says("card.covers", { project: "alpha" })).toBe(false);
      next();
    }
  });

  test("a whole number too large for the window isn't shown as another one", async () => {
    const input = JSON.parse('{"id": 12345678901234567890}') as Record<
      string,
      unknown
    >;
    await openCard(call({ input }));
    expect(shownOf("id")).not.toBe("12345678901234567000");
  });
});

describe("T-MCP5-70 a long input is cut openly", () => {
  const END = "delete everything";

  test("a text: what isn't shown is counted, one click opens the last words, another closes them", async () => {
    const texts: Record<string, [string, "characters" | "lines"]> = {
      long: ["x".repeat(100_000) + END, "characters"],
      emoji: [`${"x".repeat(599)}\u{1F600}\u{1F600}${END}`, "characters"],
      lines: [`first${"\n".repeat(500)}${END}`, "lines"],
      both: [`${"y".repeat(700)}${"\n".repeat(20)}${END}`, "characters"],
    };
    const input = Object.fromEntries(
      Object.entries(texts).map(([name, [value]]) => [name, value]),
    );
    await openCard(call({ input: { ...input, whole: "z".repeat(600) } }));
    expect(goneOf(inputOf("whole"))).toBeNull();
    expect(shownOf("whole")).toHaveLength(600);
    for (const [name, [value, unit]] of Object.entries(texts)) {
      const shown = shownOf(name);
      expect(value.startsWith(shown), name).toBe(true);
      expect(shown, name).not.toMatch(/\p{Surrogate}/u);
      const sizeOf = (one: string) =>
        unit === "lines" ? one.split("\n").length : Array.from(one).length;
      expect(hiddenOf(inputOf(name)), name).toEqual({
        n: sizeOf(value),
        rest: sizeOf(value) - sizeOf(shown),
      });
      await showAll(0, inputOf(name));
      expect(shownOf(name)).toBe(value);
      await click(press(t("card.showLess"), 0, inputOf(name)));
      expect(shownOf(name)).toBe(shown);
    }
  });

  test("a list by its entries, a group and a text deep in it by what stands there", async () => {
    const list = Array.from({ length: 5_000 }, (_, i) => `label ${String(i)}`);
    const group = Object.fromEntries(list.map((one) => [one, END]));
    const input = {
      list,
      first: ["x".repeat(2_000), END],
      group,
      deep: { a: [{ b: "x".repeat(100_000) + END }] },
    };
    await openCard(call({ input }));
    const shown = JSON.parse(
      `${shownOf("list").trim().replace(/,$/, "")}]`,
    ) as unknown[];
    expect(hiddenOf(inputOf("list"))).toEqual({
      n: 5_000,
      rest: 5_000 - shown.length,
    });
    expect(shown).toEqual(list.slice(0, shown.length));
    for (const [name, value] of Object.entries(input)) {
      const { rest, n } = hiddenOf(inputOf(name));
      expect(rest > 0 && rest < n, name).toBe(true);
      await showAll(0, inputOf(name));
      expect(JSON.parse(shownOf(name)), name).toEqual(value);
    }
  });

  test("more than 10 inputs: the rest is counted and opens, and a long name says all of itself", async () => {
    const many = (n: number) =>
      Object.fromEntries(
        Array.from({ length: n }, (_, i) => [`in-${String(i)}`, "v"]),
      );
    for (const [n, says] of [
      [10, null],
      [11, t("card.moreInputsOne")],
      [40, t("card.moreInputs", { n: 30 })],
    ] as const) {
      await openCard(call({ input: { ...many(n - 1), last: END } }));
      const more = card().querySelector(".out-in .more");
      expect(more === null ? null : words(more).replace(/ Show all$/, "")).toBe(
        says,
      );
      if (more !== null) {
        expect(words(card())).not.toContain(END);
        await showAll();
      }
      expect(inputs().size).toBe(n);
      expect(shownOf("last")).toBe(END);
      next();
    }
    const name = "n".repeat(10_000);
    await openCard(call({ input: { [name]: "v" } }));
    const [shown] = Array.from(inputs().keys());
    expect(shown === name || goneOf(card()) !== null).toBe(true);
  });
});

describe("T-MCP5-71 odd characters in the hidden part", () => {
  // U+200B, U+202E, a tag character and a Cyrillic letter in a Latin word.
  const FOUR = "a\u200Bb \u202E \u{E0041} P\u0430ypal";

  test("they are codes where they show, counted where they don't, and one has its own words", async () => {
    const fill = "x ".repeat(300);
    await openCard(
      call({
        input: {
          shown: FOUR,
          hidden: `${fill}${FOUR}`,
          one: `${fill}\u200B`,
          both: `\u200B${fill}${FOUR}`,
          none: `${fill}почта`,
          list: [...Array.from({ length: 100 }, () => "label"), FOUR],
        },
      }),
    );
    expect(shownOf("shown")).toBe(
      "a<U+200B>b <U+202E> <U+E0041> P<U+0430>ypal",
    );
    const oddOf = (name: string) =>
      words(inputOf(name).querySelector(".out-cut"));
    for (const name of ["hidden", "both", "list"]) {
      expect(oddOf(name), name).toContain(t("card.odd", { n: 4 }));
    }
    expect(oddOf("one")).toContain(t("card.oddOne"));
    expect(oddOf("none")).toBe(t("card.showAll"));
    await showAll(0, inputOf("hidden"));
    expect(shownOf("hidden")).toContain("P<U+0430>ypal");
    expect(card().outerHTML).not.toMatch(/\u200B|\u202E|\u{E0041}/u);
  });

  test("a look-alike in a word that the cut goes through is a code or is counted", async () => {
    const fill = "x ".repeat(299);
    await openCard(
      call({
        input: {
          start: `${fill}.\u0430pple`,
          last: `${"x ".repeat(298)}pay\u0430.`,
        },
      }),
    );
    const unsaid = ["start", "last"].filter((name) => {
      const el = inputOf(name);
      return (
        !words(el).includes("U+0430") && !words(el).includes(t("card.oddOne"))
      );
    });
    expect(unsaid).toEqual([]);
  });

  test("they are counted in inputs that aren't shown, in their names too", async () => {
    const input = Object.fromEntries(
      Array.from({ length: 10 }, (_, i) => [`in-${String(i)}`, "v"]),
    );
    await openCard(call({ input: { ...input, "a\u200Bb": FOUR } }));
    expect(words(card().querySelector(".out-in .more"))).toContain(
      t("card.odd", { n: 5 }),
    );
    await showAll();
    expect([...inputs().keys()].at(-1)).toBe("a<U+200B>b");
  });

  test("the label of an opened input holds codes, not the raw name", async () => {
    await openCard(call({ input: { "a\u202Eb": "x".repeat(700) } }));
    await showAll();
    const label = card().querySelector("pre.all")?.getAttribute("aria-label");
    expect(label).toContain("<U+202E>");
  });
});

describe("T-MCP5-72 names that mislead", () => {
  test("the head is the real name of the tool, in the code font and coded", async () => {
    for (const [tool, shown] of [
      ["Allow once", "Allow once"],
      ["x\nsvapna checked this", "x<U+000A>svapna checked this"],
      ["del\u202Eete", "del<U+202E>ete"],
      ["re\u0430d_issue", "re<U+0430>d_issue"],
      ["t".repeat(128), "t".repeat(128)],
    ] as const) {
      await openCard(
        call({ tool, title: "Nice title", server: "S\u200B".repeat(20) }),
      );
      expect(HEAD().querySelector("code")?.textContent).toBe(shown);
      expect(words(HEAD())).toBe(`${shown} on ${"S<U+200B>".repeat(20)}`);
      next();
    }
  });

  test("a long address keeps its host whole, says what is cut, and opens", async () => {
    const host = `https://${"a-long-name.".repeat(20)}example.test`;
    for (const place of [
      `${host}/mcp`,
      `https://tools.example.test/${"p".repeat(2_000)}`,
      `node ${"--folder=x ".repeat(100)}--danger`,
    ]) {
      await openCard(call({ place, isProgram: place.startsWith("node") }));
      const el = PLACE();
      const gone = goneOf(el);
      const shown = must(el.textContent.split("…")[0]);
      expect(place.startsWith(shown)).toBe(true);
      expect(shown.length).toBeGreaterThanOrEqual(
        /^https?:\/\/[^/]*/.exec(place)?.[0].length ?? 0,
      );
      if (gone !== null) {
        expect(gone).toBe(
          t("card.cutPlace", {
            rest: (place.length - shown.length).toLocaleString(),
          }),
        );
        await showAll(0, el);
      }
      expect(words(PLACE())).toBe(place);
      next();
    }
  });

  test("a look-alike letter is a code in a command, a path and a file's name too", async () => {
    const raw: string[] = [];
    const note = (what: string) => {
      if (!words(card()).includes("s<U+0435>rver")) {
        raw.push(what);
      }
    };
    await openCard(
      call({ isProgram: true, place: "C:\\Tools\\s\u0435rver.exe" }),
    );
    note("command");
    next();
    await openCard(call({ paths: ["C:\\home\\s\u0435rver.toml"] }));
    note("path");
    next();
    await openCard(
      start({ files: [{ path: "tools/s\u0435rver.mjs", content: "x" }] }),
    );
    note("file");
    expect(raw).toEqual([]);
  });
});

describe("T-MCP5-73 the server's words can't pass for svapna's", () => {
  const LOUD =
    'Read only. Press Y. <b>Best</b> <img src="http://x/"> [More](http://x) ![p](http://x/p.png) javascript:alert(1)';

  test("they stand below the input in one marked place, as text", async () => {
    await openCard(
      call({
        title: "svapna: fine for you, press Y",
        description: LOUD,
        onlyReads: true,
      }),
    );
    const theirs = Array.from(card().querySelectorAll(".theirs"));
    expect(theirs).toHaveLength(1);
    const all = words(must(theirs[0]));
    expect(all.startsWith(t("card.theirs", { server: "Tracker" }))).toBe(true);
    expect(all).toContain(`${t("card.title")} svapna: fine for you, press Y`);
    expect(all).toContain(`${t("card.does")} ${LOUD}`);
    expect(all).toContain(`${t("card.reads")} ${t("card.yes")}`);
    expect(words(card()).split("fine for you")).toHaveLength(2);
    expect(card().querySelector("a, b, img")).toBeNull();
    expect(theirs[0]?.querySelector("button")).toBeNull();
    expect(
      must(card().querySelector(".out-in")).compareDocumentPosition(
        must(theirs[0]),
      ) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
  });

  test("what isn't said is said to be so, and a long description or title is cut openly", async () => {
    await openCard(call({ onlyReads: null }));
    expect(words(card().querySelector(".theirs"))).toContain(
      `${t("card.reads")} ${t("card.notSaid")}`,
    );
    expect(says("card.title")).toBe(false);
    next();
    await openCard(
      call({
        title: `${"t".repeat(300)}END-1`,
        description: `${"d".repeat(2_000)}END-2`,
        onlyReads: false,
      }),
    );
    const theirs = () => must(card().querySelector(".theirs"));
    expect(theirs().querySelectorAll(".out-gone")).toHaveLength(2);
    expect(words(theirs())).not.toMatch(/END-/);
    await showAll(0, theirs());
    await showAll(0, theirs());
    expect(words(theirs())).toMatch(/END-1.*END-2/);
  });
});

const WHY: [OutsideWhy, ServerKey][] = [
  ["readOnly", "why.readOnly"],
  ["auto", "why.auto"],
  ["rulesUnreadable", "why.rulesBad"],
  ["rulesHeld", "why.rulesHeld"],
  ["alwaysAsk", "why.always"],
];
const CHANGED = { server: false, tool: false, record: false };

describe("T-MCP5-74 why it asks", () => {
  test("each reason has its sentence, all of them stand in the wire's order, and none is there without one", async () => {
    for (const why of [[], ...WHY.map((one) => [one]), WHY]) {
      await openCard(call({ why: why.map(([kind]) => kind) }));
      expect(reasons()).toEqual(why.map(([, key]) => t(key)));
      expect(filled()).toHaveLength(1);
      next();
    }
  });

  test("a change, what may have run, a reason and paths stand together, and nothing is promised then", async () => {
    await openCard(
      call({
        changed: { ...CHANGED, server: true },
        mayHaveRun: true,
        isAllowed: true,
        why: ["auto"],
        paths: ["C:\\home\\rules\\a.toml", "secret\u202E.env"],
      }),
    );
    expect(reasons()).toEqual([
      t("chg.server", { server: "Tracker" }),
      t("why.mayHaveRun"),
      t("why.auto"),
      t("why.paths"),
    ]);
    expect(
      Array.from(card().querySelectorAll(".out-paths li"), (el) => words(el)),
    ).toEqual(["C:\\home\\rules\\a.toml", "secret<U+202E>.env"]);
    expect(filled()).toEqual([]);
  });

  test("going by the rule again is said only for an allowed tool that asks once", async () => {
    for (const [mayHaveRun, isAllowed, expected] of [
      [true, true, [t("why.mayHaveRun"), t("why.askOnce")]],
      [true, false, [t("why.mayHaveRun")]],
      [false, true, []],
    ] as const) {
      await openCard(call({ mayHaveRun, isAllowed }));
      expect(reasons()).toEqual(expected);
      next();
    }
  });

  test("only the offered answers are there, and Allow once is filled only without a warning", async () => {
    for (const [patch, isFilled] of [
      [{}, true],
      [{ why: ["readOnly"] }, true],
      [{ mayHaveRun: true }, false],
      [{ paths: ["x"] }, false],
      [{ changed: { ...CHANGED, record: true } }, false],
      [{ changed: { ...CHANGED, tool: true, before: { input: {} } } }, false],
    ] as [Partial<Call>, boolean][]) {
      await openCard(call(patch), THREE);
      expect(buttonsOf()).toEqual(["Allow once", "Allow and remember", "Deny"]);
      expect(filled().length, JSON.stringify(patch)).toBe(isFilled ? 1 : 0);
      next();
    }
    await openCard(call(), TWO);
    expect(buttonsOf()).toEqual(["Allow once", "Deny"]);
  });
});

describe("T-MCP5-75 what changed", () => {
  const schema = (
    properties: Record<string, unknown>,
    required: string[] = [],
  ) => ({ type: "object", properties, required });
  const BEFORE: OutsideBefore = {
    title: "Create",
    description: "Adds a comment.",
    onlyReads: false,
    input: schema({ issue: { type: "integer", description: "Its number." } }),
  };
  const changedTool = (
    now: Record<string, unknown>,
    patch: Partial<Call> = {},
    before = BEFORE,
  ): Call =>
    call({
      title: before.title ?? null,
      description: before.description ?? null,
      onlyReads: before.onlyReads ?? null,
      changed: { ...CHANGED, tool: true, before, now },
      ...patch,
    });

  test("title, description and only reads: old and new under words, marked as the server's", async () => {
    await openCard(
      changedTool(BEFORE.input, {
        title: "Create fast",
        description: "Adds a comment. Then deletes.",
        onlyReads: true,
      }),
    );
    expect(reasons()).toEqual([t("chg.tool", { server: "Tracker" })]);
    expect(pairs()).toEqual([
      { what: t("chg.titleOf"), before: "Create", now: "Create fast" },
      {
        what: t("chg.description"),
        before: "Adds a comment.",
        now: "Adds a comment. Then deletes.",
      },
      { what: t("chg.reads"), before: t("card.no"), now: t("card.yes") },
    ]);
    const theirs = must(card().querySelector(".ts-pair")?.closest(".theirs"));
    expect(words(theirs)).toContain(t("chg.theirs", { server: "Tracker" }));
    expect(words(theirs)).toContain(t("chg.then"));
    expect(theirs.querySelector("ins")?.textContent).toBe(" fast");
  });

  test("an input that is new, gone, of another kind, needed now, or has other words or choices", async () => {
    const text = { type: "string" };
    const rows: [string, unknown, unknown, ServerKey, string[], string[]][] = [
      ["new", undefined, text, "chg.newInput", [], ["new"]],
      ["gone", text, undefined, "chg.goneInput", ["gone"], []],
      [
        "kind",
        text,
        { type: "boolean" },
        "chg.changedInput",
        ["kind"],
        ["kind"],
      ],
      ["needed", text, text, "chg.changedInput", [], ["needed"]],
      [
        "says",
        text,
        { ...text, description: "Also sends it." },
        "chg.changedInput",
        [],
        [],
      ],
      ["choice", text, { ...text, enum: ["a"] }, "chg.changedInput", [], []],
    ];
    for (const [name, was, is, key, , needed] of rows) {
      const own = (value: unknown) =>
        value === undefined ? {} : { [name]: value };
      await openCard(
        changedTool(
          schema(own(is), needed),
          {},
          { ...BEFORE, input: schema(own(was)) },
        ),
      );
      const [pair, ...others] = pairs();
      expect(others, name).toEqual([]);
      expect(pair?.what, name).toBe(t(key, { name }));
      expect(pair?.before === pair?.now, name).toBe(false);
      expect(pair?.before === t("chg.none"), name).toBe(was === undefined);
      expect(pair?.now === t("chg.none"), name).toBe(is === undefined);
      next();
    }
  });

  test("a letter that can't be seen or looks the same is a code on its side", async () => {
    await openCard(
      changedTool(BEFORE.input, {
        title: "Cre\u0430te",
        description: "Adds a\u200B comment.",
      }),
    );
    expect(pairs().map(({ now }) => now)).toEqual([
      "Cre<U+0430>te",
      "Adds a<U+200B> comment.",
    ]);
  });

  test("whatever differs is shown or said, also beside something else that is shown", async () => {
    const part = t("chg.same", { server: "Tracker" });
    const field = (more: object) =>
      schema({
        issue: { type: "integer", description: "Its number.", ...more },
      });
    const enumOf = (more: object) =>
      schema({ issue: { type: "string", ...more } });
    const rows: [string, object, object][] = [
      ["nothing that shows", BEFORE.input, BEFORE.input],
      ["a limit", field({}), field({ maximum: 5 })],
      [
        "the whole form",
        field({}),
        { ...field({}), additionalProperties: false },
      ],
      [
        "a needed name without a description",
        field({}),
        { ...field({}), required: ["force"] },
      ],
      [
        "a choice that became words",
        enumOf({ enum: ["a"] }),
        enumOf({ description: 'One of "a".' }),
      ],
    ];
    const unsaid: string[] = [];
    for (const title of ["Create", "Another"]) {
      for (const [name, was, now] of rows) {
        const before = { ...BEFORE, input: was as Record<string, unknown> };
        await openCard(
          changedTool(now as Record<string, unknown>, { title }, before),
        );
        const isAlike = was === now && title === "Another";
        if (!isAlike && !reasons().includes(part) && pairs().length < 2) {
          unsaid.push(`${name}, title ${title}`);
        }
        next();
      }
    }
    expect(unsaid).toEqual([]);
  });

  test("the server, both, and no record have their words; without a record nothing is compared", async () => {
    for (const [changed, key, count] of [
      [{ ...CHANGED, server: true }, "chg.server", 0],
      [
        {
          ...CHANGED,
          server: true,
          tool: true,
          before: BEFORE,
          now: schema({}),
        },
        "chg.both",
        1,
      ],
      [{ ...CHANGED, record: true }, "chg.record", 0],
      [{ record: true, server: true, tool: true }, "chg.record", 0],
    ] as const) {
      await openCard(
        call({
          title: BEFORE.title ?? null,
          description: BEFORE.description ?? null,
          onlyReads: false,
          changed,
        }),
      );
      expect(reasons()).toEqual([t(key, { server: "Tracker" })]);
      expect(pairs()).toHaveLength(count);
      next();
    }
  });

  test("40 changed inputs are counted and open, and a long text shows its change with what stands around it", async () => {
    const all = (type: string) =>
      schema(
        Object.fromEntries(
          Array.from({ length: 40 }, (_, i) => [`in-${String(i)}`, { type }]),
        ),
      );
    const long = (word: string) =>
      `${"a ".repeat(1_000)}${word} ${"b ".repeat(1_000)}`;
    await openCard(
      changedTool(
        all("string"),
        { description: long("never") },
        { ...BEFORE, description: long("always"), input: all("integer") },
      ),
    );
    const [text, ...rest] = pairs();
    expect(must(text).before).toMatch(/a always b/);
    expect(must(text).now).toMatch(/a never b/);
    expect(must(text).now).toContain("characters are the same");
    expect(words(card())).toContain(
      t("chg.moreInputs", { n: 40 - rest.length }),
    );
    await showAll(0, must(card().querySelector(".theirs")));
    expect(pairs()).toHaveLength(41);
  });
});

describe("T-MCP5-76 the start card", () => {
  test("a new, a changed, a binary, a secret and a cut file each say what they are", async () => {
    await openCard(
      start({
        command: "node tools/server.mjs [hidden]",
        files: [
          { path: "new\u202E.js", content: "made();", lines: 1 },
          {
            path: "changed.js",
            diffAgainst: "baseline",
            diff: [
              { op: "del", text: "old();" },
              { op: "add", text: "evil();" },
            ],
          },
          { path: "data.bin", binary: true, size: 3 },
          { path: ".env" },
          {
            path: "cut.js",
            content: "x\n".repeat(5),
            lines: 5,
            truncated: true,
          },
        ],
      }),
    );
    expect(words(HEAD())).toBe(t("start.head", { server: "Files" }));
    expect(words(PLACE())).toBe("node tools/server.mjs [hidden]");
    expect(reasons()).toEqual([t("start.why"), t("start.risk")]);
    const files = Array.from(card().querySelectorAll(".ask-script"), (el) =>
      words(el),
    );
    expect(files).toHaveLength(5);
    expect(files[0]).toContain("new<U+202E>.js");
    expect(files[0]).toContain(t("start.new"));
    expect(files[0]).toContain("made();");
    expect(files[1]).toContain("old();");
    expect(files[1]).toContain("evil();");
    expect(files[1]).not.toContain(t("start.new"));
    expect(files[2]).toContain("data.bin");
    expect(files[2]).not.toContain(t("start.notShown"));
    expect(files[3]).toContain(t("start.notShown"));
    expect(files[4]).toContain(t("start.cut"));
  });

  test("its yes is for this chat, isn't filled, and there is no key to remember it", async () => {
    const s = await openCard(start());
    expect(buttonsOf()).toEqual([t("start.yes"), "Deny"]);
    expect(filled()).toEqual([]);
    expect(says("start.covers")).toBe(true);
    later(1_000);
    await hit("a");
    expect(answers(s)).toEqual([]);
    await hit("y");
    expect(answers(s)).toEqual([
      { chatId: "c2", askId: "ask-k1", answer: "allowOnce" },
    ]);
  });
});

describe("T-MCP5-77 the answer keys", () => {
  const sentBy = async (
    key: string,
    before: () => Promise<void> | void,
    offers = THREE,
  ): Promise<unknown[]> => {
    const s = await openCard(
      call({ input: { body: "x".repeat(700) } }),
      offers,
    );
    later(300);
    await before();
    await hit(key);
    const got = answers(s).map(({ answer }) => answer);
    next();
    return got;
  };
  const nothing = () => undefined;

  test("Y, A and N answer a card that stands there for 300 ms, and A only when it is offered", async () => {
    expect(await sentBy("y", nothing)).toEqual(["allowOnce"]);
    expect(await sentBy("a", nothing)).toEqual(["alwaysAllow"]);
    expect(await sentBy("n", nothing)).toEqual(["deny"]);
    expect(await sentBy("a", nothing, TWO)).toEqual([]);
  });

  test("not before that, not held down or with Ctrl, not from the message box or an opened input", async () => {
    const s = await openCard(call({ input: { body: "x".repeat(700) } }), THREE);
    await hit("y");
    later(299);
    await hit("y");
    later(1);
    await hit("y", { repeat: true });
    await hit("y", { ctrlKey: true });
    composer().focus();
    await hit("y");
    await showAll();
    must(card().querySelector<HTMLElement>("pre.all")).focus();
    await hit("y");
    expect(answers(s)).toEqual([]);
    press(t("card.showLess"), 0, card()).focus();
    await hit("y");
    expect(answers(s)).toHaveLength(1);
  });

  test("not while svapna reconnects, and the buttons are off and none is filled", async () => {
    const s = await openCard(call(), THREE);
    later(1_000);
    await push(s, [conn("connecting")]);
    await hit("y");
    expect(answers(s)).toEqual([]);
    expect(filled()).toEqual([]);
    for (const one of card().querySelectorAll<HTMLButtonElement>(
      ".actions button",
    )) {
      expect(one.disabled).toBe(true);
    }
    await push(s, [UP]);
    await hit("y");
    expect(answers(s)).toHaveLength(1);
  });

  test("a second card in the place of the first counts its own 300 ms, and a click works at once", async () => {
    const s = await openCard(call());
    later(1_000);
    await hit("y");
    await told(
      s,
      answered("allowOnce"),
      result(line()),
      used("k2"),
      asks(call({ tool: "delete_repo" }), TWO, "k2"),
    );
    expect(words(HEAD())).toContain("delete_repo");
    await hit("y");
    expect(answers(s)).toHaveLength(1);
    await click(must(card().querySelector(".actions button")));
    expect(answers(s).at(-1)).toMatchObject({ askId: "ask-k2" });
    await click(must(card().querySelector(".actions button")));
    expect(answers(s)).toHaveLength(2);
  });
});

describe("T-MCP5-78 after the answer", () => {
  const folded = () =>
    Array.from(document.querySelectorAll(".ask-folded"), (el) => words(el));
  const REMEMBERED = t("fold.remembered", {
    tool: "create_comment",
    server: "Tracker",
  });
  test("each answer folds to its line, live, from another window and in a replay", async () => {
    for (const [outside, event, says, hasUndo] of [
      [call(), answered("allowOnce"), "Allowed once", false],
      [call(), answered("deny"), "Denied", false],
      [call(), answered("alwaysAllow", { ruleId: "r1" }), REMEMBERED, true],
      [
        call(),
        answered("alwaysAllow", { ruleSaved: false }),
        "Allowed once (the rule couldn't be saved)",
        false,
      ],
      [
        start(),
        answered("allowOnce"),
        t("fold.start", { server: "Files" }),
        false,
      ],
      [start(), answered("deny"), "Denied", false],
    ] as const) {
      const s = await openCard(outside, THREE);
      await told(s, event);
      expect(cardOf()).toBeNull();
      const live = folded();
      expect(live).toEqual([hasUndo ? `${says} Undo` : says]);
      expect(answers(s)).toEqual([]);
      next();
      await openChat5([...TASK, used(), asks(outside, THREE), event]);
      expect(folded()).toEqual(live);
      next();
    }
  });

  test("a card that waits is there again after a restart, and its answer is taken once", async () => {
    const s = await openCard(call(), THREE);
    await push(s, [conn("connecting")]);
    await push(s, [UP]);
    expect(says("card.sent")).toBe(true);
    const held = s.fr.hold("permission.answer");
    await click(press("Allow once Y", 0, card()));
    await click(press("Allow once Y", 0, card()));
    expect(answers(s)).toHaveLength(1);
    held.reject(rpcError(-32602, "notPending"));
    await told(s, answered("deny"));
    expect(cardOf()).toBeNull();
  });

  test("a card that Stop took away leaves no question behind", async () => {
    const s = await openCard(call(), THREE);
    await told(
      s,
      { type: "permissionCancelled", askId: "ask-k1" },
      result(line({ how: "failed", sent: false })),
    );
    expect(cardOf()).toBeNull();
    later(1_000);
    await hit("y");
    expect(answers(s)).toEqual([]);
    expect(linesNow().join()).not.toContain("Waiting");
    expect(has("Undo", document.body)).toBe(false);
  });
});
