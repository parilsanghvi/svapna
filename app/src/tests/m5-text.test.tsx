// @vitest-environment jsdom
// Text from memory on screen (m5-memory-view-tests.md T-M5-76 to 86, 88 to 92).
import { cleanup, fireEvent, render } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { MemoryItem } from "../generated/MemoryItem";
import { BodySection, FormattedBody } from "../ui/memory/Body";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  ASSERT,
  HB,
  HELD,
  HL,
  HS,
  NFULL,
  OCH,
  OFILE,
  P1,
  P2,
  P4,
  POLITE,
  PROB,
  REF,
  type S5,
  U1,
  UNAV,
  beside,
  btn,
  card,
  commit,
  conflicts,
  dlg,
  esc,
  esc1,
  file,
  failing,
  fileAt,
  files,
  foldOf,
  forget,
  graph,
  h1,
  hides,
  item,
  links,
  marksAt,
  memory,
  must,
  named,
  node,
  off,
  open,
  open5,
  openP,
  openRow,
  openUser,
  refuse,
  row,
  rowTitles,
  rows,
  section,
  shows,
  stat,
  tap,
  text,
  titleAt,
  titleOf,
  toggle,
  useM5Env,
  write,
} from "./m5-fixtures";
import { o9Info, randomStrings } from "./o9-fixtures";

useM5Env();

const nd1 = (at: number) => c("ND-1", {}, at);
const deletedList = () => tap(btn(c("TR-14", {}, 3)));
const filterBox = () =>
  must(memory().querySelector<HTMLElement>('[data-focus="memory-filter"]'));
const written = () => memory().querySelector("pre.memory-written");
const formatted = () => btn(c("ND-2"));
const oneSpace = (t: string) => t.replace(/\s+/g, " ");
const quoted = (t: string) => `"${t}"`;

// p1's list with one memory of this title at the top, leading to A2, which may conflict with it.
function titled(s: S5, title: string, patch: Partial<MemoryItem> = {}): void {
  s.setGraph(
    graph(P1, open(A1), [
      item(A1, title, { links: open(A2), ...patch }),
      item(A2, "The other one", { links: conflicts(A1) }),
    ]),
  );
}
const withTitle = async (title: string, patch: Partial<MemoryItem> = {}) => {
  const s = await open5();
  titled(s, title, patch);
  await openP();
  return s;
};
async function withBody(body: string, patch: object = {}): Promise<S5> {
  const s = await open5();
  s.w.nodes.set(U1, node(U1, { body, ...patch }));
  await openUser();
  await openRow(titleOf(U1));
  return s;
}

describe("T-M5-76, 78 every surface is escaped, and one line stays one line (ES1, ES2)", () => {
  const T = `${HL}\r\nend`;

  test("a title in the list, the filter, the heading, the links, the versions and the deleted list", async () => {
    const s = await open5();
    titled(s, T);
    s.w.version = node(A1, { title: T });
    s.w.deleted = [
      { id: "3f5g7h9j", title: T, deleted: "2026-12-03T10:00:00Z" },
    ];
    await openP();
    expect(titleAt(must(rows()[0])).textContent).toBe(esc1(T));
    await write(filterBox(), "second");
    expect(titleAt(must(rows()[0])).textContent).toBe(esc1(T));
    await write(filterBox(), "");
    await toggle(esc1(T));
    await openRow("The other one");
    expect(must(links(1)[0]).textContent).toBe(esc1(T));
    expect(must(links(2)[0]).textContent).toContain(esc1(T));
    await tap(must(must(links(1)[0]).querySelector("button")));
    expect(h1().textContent).toBe(esc1(T));
    await tap(must(section(nd1(7)).querySelectorAll("button")[1]));
    expect(h1().textContent).toBe(esc1(T));
    await openP();
    await deletedList();
    expect(memory().textContent).toContain(esc1(T));
  });

  test("what was typed in the filter", async () => {
    await withTitle("Anything");
    await write(filterBox(), HS);
    shows(memory(), c("TR-10", { text: esc1(HS) }));
    await write(filterBox(), "");
  });

  test("the summary, the hint, the references, the evidence and the details", async () => {
    const s = await open5();
    const ref = { path: HS, symbol: HS, branch: HS, commit: commit("9d") };
    s.w.nodes.set(U1, {
      ...NFULL,
      id: U1,
      scope: P1,
      summary: HL,
      openWhen: HL,
      model: HS,
      dreamLogic: HS,
      codeRefs: [ref],
      evidence: [{ ...must(NFULL.evidence[0]), snippet: HB }],
    });
    s.w.refs = [
      REF(U1, 0, {
        stale: true,
        symbol: "missing",
        tip: { ref: `refs/heads/${HS}`, commit: commit("7a") } as never,
      }),
    ];
    s.w.tips = [{ ref: `refs/heads/${HS}`, commit: commit("7a") }];
    s.setGraph(graph(P1, open(U1), [item(U1, "Full", { codeRefCount: 1 })]));
    await openP();
    await openRow("Full");
    expect(section(nd1(0)).querySelector("p")?.textContent).toBe(esc1(HL));
    expect(section(nd1(1)).querySelector("p")?.textContent).toBe(esc1(HL));
    const refs = section(nd1(4));
    const codes = Array.from(refs.querySelectorAll("code")).map(
      (e) => e.textContent,
    );
    expect(codes.filter((t) => t === esc1(HS)).length).toBeGreaterThanOrEqual(
      3,
    );
    expect(section(nd1(6)).textContent).toContain(esc(HB));
    await tap(btn(nd1(8)));
    const whole = must(memory().textContent);
    expect(whole.split(esc1(HS)).length).toBeGreaterThanOrEqual(6);
  });

  test("a hostile folder: the sidebar, the page, the marks and the notice", async () => {
    const folder = "al\u202Eph\u200Ba";
    const path = `C:\\work\\${folder}`;
    await open5({
      chats: [o9Info("c1", { projectPath: path, folder: path }), o9Info("c3")],
    });
    await openP(esc1(folder));
    shows(h1(), c("PG-4", { name: esc1(folder) }));
    shows(memory(), esc1(path));
  });

  test("projects with no chats, and a memory linked from one", async () => {
    const s = await open5();
    const path = "C:\\work\\no\u202Eone";
    s.w.scopes = [{ scope: P4, projectPath: path, memories: 1, deleted: 0 }];
    s.w.linkedFrom.set(U1, [
      {
        from: { scope: P4, id: A1, title: HL, projectPath: path },
        rel: "open",
      } as never,
    ]);
    await openUser();
    shows(memory(), c("PG-8"), esc1("no\u202Eone"));
    await openRow(titleOf(U1));
    shows(links(2)[0] ?? null, esc1(HL), esc1("no\u202Eone"));
  });

  test("the card: titles, paths, files that don't belong, diff lines and problems", async () => {
    await open5({
      status: HELD,
      world: {
        change: OCH([
          file("changed", P1, A1, HL),
          file("added", P1, A2, null, { path: `projects/p1/nodes/${HS}.md` }),
        ]),
        diff: () =>
          OFILE([
            { op: "same", text: `s\t${HS}` },
            { op: "del", text: `d\t${HS}` },
            { op: "add", text: `a\t${HS}` },
          ]),
        problems: [
          PROB("notCanonical", { title: HL }),
          PROB("notCanonical", { path: HL }),
        ],
      },
    });
    await openUser();
    const all = must(card().textContent);
    expect(foldOf(fileAt(0)).textContent).toContain(esc1(HL));
    expect(fileAt(1).textContent).toContain(esc1(HS));
    for (const sign of ["s", "d", "a"]) {
      expect(all).toContain(`${sign}\t${esc(HS)}`);
    }
    expect(all).toContain(quoted(esc1(HL)));
    expect(beside()).toContain(quoted(oneSpace(esc1(HL))));
  });

  test("a file that doesn't belong", async () => {
    await open5({
      status: HELD,
      world: {
        change: OCH(files(1), { unexpected: [{ path: HL, cut: false }] }),
      },
    });
    await openUser();
    expect(card().textContent).toContain(esc1(HL));
  });

  test.each(["outsideUnreadable", "outsideNewer"])(
    "a part refused as %s",
    async (reason) => {
      const s = await open5({ status: HELD });
      failing(s, "memory.checkOutside", refuse(reason, { path: HL }));
      await openUser();
      expect(card().textContent).toContain(esc1(HL));
      expect(beside()).toContain(oneSpace(esc1(HL)));
    },
  );

  test("why it isn't working, and where a fresh start puts it", async () => {
    const s = await open5({ status: UNAV("newerFormat", { path: HL }) });
    await openUser();
    expect(memory().textContent).toContain(esc1(HL));
    await stat(s, UNAV("corruptObject", {}, { dataFolder: HL }));
    await tap(btn(c("UN-13", {}, 1)));
    expect(must(dlg()).textContent).toContain(esc1(HL));
    await stat(
      s,
      UNAV("startCheckFailed", {
        problems: [PROB("notCanonical", { path: HL })],
      }),
    );
    expect(memory().textContent).toContain(esc1(HL));
  });
});

describe("T-M5-77 names, tooltips and announcements (ES1)", () => {
  test("a row, a folder's button and the heading that is said", async () => {
    await withTitle(HL);
    expect(must(rows()[0]).getAttribute("aria-label")).toContain(esc1(HL));
    forget();
    await openRow(oneSpace(esc1(HL)));
    expect(POLITE()).toEqual([esc1(HL)]);
    expect(ASSERT()).toEqual([]);
  });
});

describe("T-M5-79 long values (ES3)", () => {
  const long = (n: number) => `x/${"p".repeat(n - 2)}`;

  test.each([
    [200, false],
    [201, true],
  ])("a path of %i in the card", async (n, cut) => {
    await open5({
      status: HELD,
      world: { change: OCH([file("added", P1, A1, null, { path: long(n) })]) },
    });
    await openUser();
    const shown = must(foldOf(fileAt(0)).textContent);
    expect(shown.includes(long(n))).toBe(!cut);
    expect(shown.includes("…")).toBe(cut);
    shows(fileAt(0), long(n));
  });

  test("a reference's path is whole on the memory's page", async () => {
    const path = long(300);
    const s = await open5();
    s.w.nodes.set(A1, node(A1, { codeRefs: [{ path, commit: commit("9d") }] }));
    await openP();
    await openRow(titleOf(A1));
    shows(section(nd1(4)), path);
  });

  test("a project's path of 1,000 characters is cut in a list", async () => {
    const s = await open5();
    const name = "n".repeat(1000);
    s.w.scopes = [
      { scope: P4, projectPath: `C:\\${name}`, memories: 1, deleted: 0 },
    ];
    await openUser();
    hides(memory(), name);
    shows(memory(), "…");
  });

  test("the cut counts characters, not marks, and splits neither", async () => {
    const title = `${"\u200B".repeat(150)}${"😀".repeat(100)}`;
    await withTitle(title);
    expect(titleAt(must(rows()[0])).textContent).toBe(
      `${"<U+200B>".repeat(150)}${"😀".repeat(49)}…`,
    );
    const whole = `${"\u200B".repeat(150)}${"😀".repeat(50)}`;
    cleanup();
    await withTitle(whole);
    expect(titleAt(must(rows()[0])).textContent).toBe(esc1(whole));
  });
});

const MD = "**bold** # h [x](https://example.invalid) <b>y</b>";

test("T-M5-80 only the body is ever formatted (ES4)", async () => {
  const s = await open5();
  titled(s, MD);
  s.w.nodes.set(
    A1,
    node(A1, {
      title: MD,
      summary: MD,
      openWhen: MD,
      codeRefs: [{ path: MD, symbol: MD, commit: commit("9d") }],
      evidence: [{ ...must(NFULL.evidence[0]), snippet: MD }],
    }),
  );
  await openP();
  expect(rowTitles()).toEqual([MD]);
  expect(memory().querySelector("strong, b, a")).toBeNull();
  await openRow(MD);
  expect(text(h1())).toBe(MD);
  for (const at of [0, 1, 4, 6]) {
    shows(section(nd1(at)), MD);
  }
  expect(memory().querySelector("strong, b, a")).toBeNull();
  cleanup();
  await open5({
    status: HELD,
    world: {
      change: OCH([file("added", P1, A1, MD)]),
      diff: () => OFILE([{ op: "add", text: MD }]),
      problems: [PROB("notCanonical", { title: MD })],
    },
  });
  await openUser();
  shows(foldOf(fileAt(0)), MD);
  shows(fileAt(0), `+ ${MD}`);
  shows(card(), quoted(MD));
  expect(card().querySelector("a, b:not(strong)")).toBeNull();
});

const FENCE = "```";

describe("T-M5-81, 82 a body that formatting would hide opens as written (ES5)", () => {
  test.each([
    "[t](https://example.invalid)",
    '[t](https://example.invalid "hidden")',
    "[t][r]\n\n[r]: https://example.invalid",
    "<https://example.invalid>",
    "![alt](https://example.invalid/i.png)",
    "<b>x</b>",
    "<script>x</script>",
    "<!-- hidden -->",
    "&#8238;",
    "&amp;",
    "[unused]: https://example.invalid",
    "x[^1]\n\n[^1]: the note",
    `${FENCE}js title="hidden"\ncode\n${FENCE}`,
    "| a | b |\n| --- | --- |\n| 1 | 2 | HIDDEN |",
    "| a | b |\n| --- | --- |\n| 1 |",
    "~~HIDDEN~~",
    "- [x] HIDDEN",
    "\\*HIDDEN\\*",
  ])("%s", async (hides1) => {
    const body = `Plain words.\n\n${hides1}\n`;
    await withBody(body);
    expect(must(written()).textContent).toBe(body);
    expect(off(formatted())).toBe(true);
    shows(section(nd1(2)), c("ND-4"));
    expect(memory().querySelector("a, img, script")).toBeNull();
  });

  test.each([
    ["a leading U+FEFF", "\uFEFFHIDDEN\n", "<U+FEFF>"],
    ["U+0000", "HID\0DEN\n", "<U+0000>"],
    ["a lone CR", "HID\rDEN\n", "<U+000D>"],
  ])("%s", async (_, body, mark) => {
    await withBody(body);
    shows(written(), mark);
    expect(off(formatted())).toBe(true);
    shows(section(nd1(2)), c("ND-4"));
  });

  test("a bare address is whole and no link", async () => {
    await withBody("See https://example.invalid/a?b=c for more.\n");
    shows(section(nd1(2)), "https://example.invalid/a?b=c");
    expect(memory().querySelector("a")).toBeNull();
  });

  const ALLOWED = [
    "One paragraph.\n\nAnother.",
    "*emphasis* and **strong**",
    "`inline code`",
    `${FENCE}\nin a fence\n${FENCE}`,
    "# One\n\n## Two",
    "- a\n- b\n\n1. c\n2. d",
    "> quoted",
    "one  \ntwo",
    "above\n\n---\n\nbelow",
    "| a | b |\n| --- | --- |\n| 1 | 2 |",
  ];
  test.each([...ALLOWED, ALLOWED.join("\n\n")])(
    "formatted: %s",
    async (body) => {
      await withBody(body);
      expect(written()).toBeNull();
      expect(formatted().getAttribute("aria-pressed")).toBe("true");
      hides(memory(), c("ND-4"));
    },
  );
});

describe("T-M5-83 the formatted view has no way out (ES5)", () => {
  const DRIVEN = [
    "[words](https://example.invalid/link)",
    "<https://example.invalid/auto>",
    "![pic](https://example.invalid/i.png)",
    "[x](javascript:alert(1))",
    "[x](data:text/html,y)",
    "[ref][r]\n\n[r]: https://example.invalid/def",
    '<b onclick="alert(1)">raw</b>',
    "&#8238;",
  ].join("\n\n");

  test("everything in it is text, and a click sends nothing", () => {
    const { container } = render(<FormattedBody text={DRIVEN} />);
    expect(
      container.querySelector("a, img, iframe, script, style, svg, form"),
    ).toBeNull();
    for (const el of container.querySelectorAll("*")) {
      for (const { name } of Array.from(el.attributes)) {
        expect(name).not.toMatch(/^(href|src|on.*)$/);
      }
      fireEvent.click(el);
    }
    const all = text(container);
    for (const part of [
      "words",
      "https://example.invalid/link",
      "https://example.invalid/auto",
      "pic",
      "https://example.invalid/i.png",
      "javascript:alert(1)",
      "data:text/html,y",
      "ref",
      "https://example.invalid/def",
      "onclick",
      "raw",
      "<U+202E>",
    ]) {
      expect(all).toContain(part);
    }
    expect(container.textContent).not.toContain("\u202E");
  });
});

describe("T-M5-84 a real mark and a typed one look different (ES5, ES6)", () => {
  const BOTH = "typed <U+202E> real \u202E";
  const marks = (root: Element) =>
    Array.from(root.querySelectorAll(".esc")).map((e) => e.textContent);

  test("in a title and a body as written", async () => {
    await withTitle(BOTH);
    expect(marks(titleAt(must(rows()[0])))).toEqual(["<U+202E>"]);
    cleanup();
    await withBody(BOTH);
    await tap(btn(c("ND-2", {}, 1)));
    expect(marks(must(written()))).toEqual(["<U+202E>"]);
    shows(written(), "typed <U+202E> real <U+202E>");
  });

  test("in the formatted view", () => {
    const { container } = render(
      <FormattedBody text={"`<U+202E>` real \u202E"} />,
    );
    expect(marks(container)).toEqual(["<U+202E>"]);
    expect(text(container)).toBe("<U+202E> real <U+202E>");
  });
});

test("T-M5-85 the body can't join the page (ES5)", async () => {
  await withBody("# History\n\n## Delete\n\nwords\n");
  const all = Array.from(
    memory().querySelectorAll("h1, h2, h3, h4, h5, h6, [role=heading]"),
  );
  const text1 = section(nd1(2));
  expect(all.filter((h) => text(h) === "Delete")).toEqual([]);
  expect(all.filter((h) => text(h) === "History")).toHaveLength(1);
  const block = must(text1.querySelector(".memory-body"));
  shows(block, "History", "Delete", "words");
  expect(text1.querySelectorAll(".memory-body")).toHaveLength(1);
  expect(block.querySelector("h1, h2, h3, h4, h5, h6")).toBeNull();
});

test("T-M5-86 as written (ES6)", async () => {
  await withBody(HB);
  if (written() === null) {
    await tap(btn(c("ND-2", {}, 1)));
  }
  expect(must(written()).textContent).toBe(esc(HB));
  expect(must(written()).querySelectorAll(".esc")).toHaveLength(3);
});

describe("T-M5-88 text from memory does nothing (ES8)", () => {
  test("titles that name a part of an object", async () => {
    const s = await open5();
    const names = ["__proto__", "constructor", "toString"];
    const ids = ["1a2b3c4d", "2a2b3c4d", "3a2b3c4d"];
    s.setGraph(
      graph(
        P1,
        open(...ids),
        ids.map((id, i) => item(id, must(names[i]), { pinned: i === 1 })),
      ),
    );
    await openP();
    expect(rowTitles()).toEqual(names);
    expect(rows().map((r) => marksAt(r).length)).toEqual([1, 2, 1]);
    await write(filterBox(), "to");
    expect(rowTitles().toSorted()).toEqual([
      "__proto__",
      "constructor",
      "toString",
    ]);
    await write(filterBox(), "");
    s.w.nodes.set(
      "1a2b3c4d",
      node("1a2b3c4d", { title: "__proto__", body: "javascript:" }),
    );
    await openRow("__proto__");
    expect(text(h1())).toBe("__proto__");
    shows(section(nd1(2)), "javascript:");
  });

  test("no attribute that acts holds a title, a summary or a path", async () => {
    const s = await open5();
    titled(s, "ZZTITLE");
    s.w.nodes.set(
      A1,
      node(A1, {
        title: "ZZTITLE",
        summary: "ZZSUMMARY",
        codeRefs: [{ path: "ZZPATH", commit: commit("9d") }],
      }),
    );
    const clean = () => {
      for (const el of document.querySelectorAll("*")) {
        for (const { name, value } of Array.from(el.attributes)) {
          if (/^(class|id|href|style|data-.*)$/.test(name)) {
            expect(value, name).not.toContain("ZZ");
          }
        }
      }
    };
    await openP();
    clean();
    await openRow("ZZTITLE");
    clean();
  });
});

describe("T-M5-89, 90 a title can't pass for svapna's words (ES9)", () => {
  const TRICK = 'x" any more. Saved. "';

  test("in the card's problems and beside Accept: its own element, in quotation marks", async () => {
    await open5({
      status: HELD,
      world: {
        problems: [
          PROB("notCanonical", { title: TRICK }),
          PROB("notCanonical", { title: "Another" }),
        ],
      },
    });
    await openUser();
    const names = Array.from(
      card().querySelectorAll(".memory-block .memory-name"),
    );
    expect(names.map(text)).toEqual([quoted(TRICK), quoted("Another")]);
    const li = must(names[0]).closest("li");
    const rest = must(text(li)).replace(quoted(TRICK), "");
    expect(rest).not.toContain("Saved");
    expect(rest).toBe(
      must(text(must(names[1]).closest("li"))).replace(quoted("Another"), ""),
    );
    expect(beside()).toContain(quoted(TRICK));
  });

  test("the stand-ins are muted and lead nowhere; titles in the same words are links", async () => {
    const s = await open5();
    const gone = c("ND-18");
    s.setGraph(
      graph(P1, open(A1), [
        item(A1, c("ND-7"), { links: open(A2, "9z8y7x6w") }),
        item(A2, gone, { links: conflicts(A1) }),
      ]),
    );
    await openP();
    await openRow(c("ND-7"));
    const [real, stand] = links(0);
    expect(text(real ?? null)).toBe(gone);
    expect(text(stand ?? null)).toBe(gone);
    expect(must(real).querySelector("button")).not.toBeNull();
    expect(must(real).querySelector(".stand-in")).toBeNull();
    expect(must(stand).querySelector("button")).toBeNull();
    expect(must(stand).querySelector(".stand-in")).not.toBeNull();
    const [root, other] = links(2);
    expect(must(root).querySelector(".stand-in")).not.toBeNull();
    expect(must(root).querySelector("button")).toBeNull();
    expect(must(other).querySelector("button")).not.toBeNull();
  });

  test.each(["Pinned Protected", "Out of date, opened 9"])(
    "a title of marks says nothing of the memory: %s",
    async (title) => {
      await withTitle(title);
      const r = row(title);
      expect(marksAt(r)).toHaveLength(1);
      expect(r.getAttribute("aria-label")).toBe(
        `${must(marksAt(r)[0])}, ${title}`,
      );
    },
  );

  test.each(["SN-3", "HC-15", "UN-16"] as const)(
    "a title in %s's words is only a title",
    async (id) => {
      await withTitle(c(id));
      expect(text(memory()).split(c(id))).toHaveLength(2);
      expect(text(titleAt(must(rows()[0])))).toBe(c(id));
    },
  );
});

describe("T-M5-91 an id is a link only in its closed form (ES9)", () => {
  const list = async (projectId: string) => {
    const s = await open5();
    s.w.scopes = [
      { scope: { kind: "project", projectId }, memories: 1, deleted: 0 },
    ];
    await openUser();
    shows(memory(), c("PG-8"), c("PG-9"), esc1(projectId));
    return s;
  };

  test("a project's id that is one", async () => {
    if (P4.kind === "project") {
      await list(P4.projectId);
      const [b] = named(memory(), P4.projectId);
      await tap(must(b));
      expect(text(h1())).toBe(c("PG-11"));
    }
  });

  test.each(["root", "../../x", HS, "0193F2C1-7A10-7C3E-9D52-0C6B1F2A9E44"])(
    "%s",
    async (id) => {
      const s = await list(id);
      const at = must(
        Array.from(memory().querySelectorAll("li")).find((l) =>
          text(l).includes(c("PG-9")),
        ),
      );
      expect(at.querySelector("button, a")).toBeNull();
      s.fr.calls.length = 0;
      await tap(at);
      expect(s.fr.calls).toHaveLength(0);
    },
  );
});

describe("T-M5-92 escaping, by generator (ES1, ES2, ES5)", () => {
  const ATOMS: [string, string][] = [
    ..."abz09 .*_`~#>[]()<!|-+=&\\\"'/:"
      .split("")
      .map((x): [string, string] => [x, x]),
    ["😀", "😀"],
    ["\n", "\n"],
    ["\t", "\t"],
    ...[
      0x0d, 0x00, 0x200b, 0x202e, 0x2066, 0xa0, 0xad, 0xfeff, 0x2028, 0xe0041,
    ].map((code): [string, string] => [
      String.fromCodePoint(code),
      `<U+${code.toString(16).toUpperCase().padStart(4, "0")}>`,
    ]),
    ["\uD800", "<U+D800>"],
  ];
  const cases = randomStrings(500).map((s) =>
    Array.from(s).map((ch) =>
      must(ATOMS[(ch.codePointAt(0) ?? 0) % ATOMS.length]),
    ),
  );
  const one = (shown: string) =>
    shown === "\n" ? "<U+000A>" : shown === "\t" ? "<U+0009>" : shown;

  test("as a title: every mark, on one line", async () => {
    const s = await open5();
    const some = cases.map((atoms, i) => ({
      id: `${String(i).padStart(4, "0")}aaaa`,
      raw: `t${atoms.map(([raw]) => raw).join("")}`,
      shown: `t${atoms.map(([, shown]) => one(shown)).join("")}`,
    }));
    s.setGraph(
      graph(
        P2,
        open(...some.map((x) => x.id)),
        some.map((x) => item(x.id, x.raw, { scope: P2 })),
      ),
    );
    await openP("beta");
    expect(rows().map((r) => titleAt(r).textContent)).toEqual(
      some.map((x) => x.shown),
    );
  });

  test("as a body: nothing raw, no way out, and every letter in order", () => {
    for (const atoms of cases) {
      const body = atoms.map(([raw]) => raw).join("");
      const { container, unmount } = render(
        <BodySection text={body} outside={false} />,
      );
      const at = container.querySelector(".memory-body, .memory-written");
      expect(container.querySelector("a, img")).toBeNull();
      if (at === null) {
        expect(body.trim()).toBe("");
      } else {
        const shown = must(at.textContent);
        expect(shown).not.toMatch(
          /[\0\r\u200B\u202E\u2066\u00A0\u00AD\uFEFF\u2028]|\u{E0041}|\p{Cs}/u,
        );
        const letters = Array.from(body.matchAll(/[a-z09]/g)).map(([x]) => x);
        const marks = /<U\+[0-9A-F]+>/g;
        expect(
          Array.from(shown.replace(marks, "").matchAll(/[a-z09]/g)).map(
            ([x]) => x,
          ),
        ).toEqual(letters);
      }
      unmount();
    }
  });
});
