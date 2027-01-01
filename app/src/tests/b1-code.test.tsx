// @vitest-environment jsdom
// B1 HL: colours for finished code in answers (b1-quick-wins-tests.md T-B1-01 to T-B1-09, T-B1-11).
import { act, fireEvent } from "@testing-library/react";
import type * as Lowlight from "lowlight";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatState } from "../generated/ChatState";
import { must } from "./a4-fixtures";
import {
  type Setup,
  chatInfo,
  ev,
  openChat,
  push,
  settle,
  setup,
  stateChanged,
  useComponentEnv,
} from "./harness";
import { ASK, CALL, answer, said } from "./ui2-fixtures";

const highlighted = vi.hoisted(() => ({ count: 0 }));
vi.mock("lowlight", async (load) => {
  const real = await load<typeof Lowlight>();
  return {
    ...real,
    createLowlight: (...args: Parameters<typeof real.createLowlight>) => {
      const made = real.createLowlight(...args);
      return {
        ...made,
        highlight: (...of: Parameters<typeof made.highlight>) => {
          highlighted.count += 1;
          return made.highlight(...of);
        },
      };
    },
  };
});

useComponentEnv();

let writes: string[] = [];

beforeEach(() => {
  writes = [];
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: {
      writeText: (t: string) => {
        writes.push(t);
        return Promise.resolve();
      },
    },
  });
});

const FENCE = "```";
const fenced = (lang: string, code: string, fence = FENCE): string =>
  `${fence}${lang}\n${code}\n${fence}`;

async function open(state: ChatState = "idle"): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = [chatInfo("c1", state)];
  });
  await openChat(s, "c1");
  return s;
}

const seqOf = (s: Setup): number =>
  must(s.store.getSnapshot().views.c1).lastSeq;

async function tell(s: Setup, ...events: ChatEvent[]): Promise<void> {
  const from = seqOf(s) + 1;
  await push(
    s,
    events.map((e, i) => ev("c1", from + i, e)),
  );
}

const delta = (text: string): ChatEvent => ({
  type: "textDelta",
  messageId: "m1",
  partIndex: 0,
  text,
});
const RUNNING: ChatEvent[] = [
  said("u1"),
  { type: "taskState", taskId: "t1", state: "running" },
  { type: "messageStarted", messageId: "m1", role: "model" },
];
const PART_END: ChatEvent = { type: "partEnd", messageId: "m1", partIndex: 0 };
const ended = (finishReason: string): ChatEvent => ({
  type: "messageEnded",
  messageId: "m1",
  finishReason,
});

// A chat whose one answer is `markdown`, still being written.
async function writing(markdown: string): Promise<Setup> {
  const s = await open("running");
  await tell(s, ...RUNNING, delta(markdown));
  return s;
}

async function answered(markdown: string): Promise<Setup> {
  const s = await open();
  await tell(s, said("u1"), ...answer("m1", markdown));
  return s;
}

const blocks = (): HTMLElement[] =>
  Array.from(document.querySelectorAll<HTMLElement>(".md pre > code"));
const block = (at = 0): HTMLElement => must(blocks()[at]);
const isPlain = (el: HTMLElement): boolean => el.children.length === 0;
const marks = (el: Element): string[] =>
  Array.from(el.querySelectorAll("span")).flatMap((e) =>
    Array.from(e.classList).filter((c) => c.startsWith("hljs-")),
  );
const looks = (): string[] =>
  blocks().map((b) =>
    isPlain(b) ? "plain" : marks(b).length > 0 ? "coloured" : "broken",
  );

const JS = 'const a = 42; // why\nreturn "x";';

describe("T-B1-01 known languages (HL1, HL3)", () => {
  const SOURCES: [string, string][] = [
    ["javascript", JS],
    ["typescript", "type A = string;\nconst a: A = 'x';"],
    ["python", "def f(a):\n    return 'x'  # why"],
    ["rust", 'fn main() {\n    println!("x");\n}'],
    ["json", '{ "a": 1, "b": true }'],
    ["css", ".a {\n  color: red;\n}"],
    ["html", '<a href="x">b</a>'],
    ["bash", "if true; then echo 'x'; fi"],
    ["sql", "SELECT a FROM b WHERE c = 1;"],
    ["yaml", "a: 1\nb: text"],
    ["diff", "- old\n+ new"],
    ["powershell", 'Get-ChildItem -Path "C:\\x" | Where-Object { $_.Length }'],
    ["dockerfile", "FROM node:24\nRUN npm ci"],
  ];

  test("each is coloured and its text is unchanged", async () => {
    await answered(
      SOURCES.map(
        ([lang, code]) => `About ${lang}:\n\n${fenced(lang, code)}`,
      ).join("\n\n"),
    );
    expect(blocks()).toHaveLength(SOURCES.length);
    SOURCES.forEach(([lang, code], i) => {
      expect(marks(block(i)).length, lang).toBeGreaterThan(0);
      expect(block(i).textContent, lang).toBe(`${code}\n`);
    });
    for (const p of document.querySelectorAll(".md > p")) {
      expect(p.innerHTML).toMatch(/^About \w+:$/);
    }
  });

  test("a keyword, a string, a number and a comment differ", async () => {
    await answered(fenced("javascript", JS));
    const found = marks(block());
    expect(found).toEqual(
      expect.arrayContaining([
        "hljs-keyword",
        "hljs-string",
        "hljs-number",
        "hljs-comment",
      ]),
    );
  });
});

describe("T-B1-02 how a language is named (HL1)", () => {
  test.each([
    ["js", JS],
    ["ts", JS],
    ["py", "def f(): return 1"],
    ["rs", "fn main() {}"],
    ["sh", "if true; then echo 'x'; fi"],
    ["yml", "a: 1"],
    ["ps1", "Get-Item 'x'"],
    ["Python", "def f(): return 1"],
    ["JSON", '{ "a": 1 }'],
    ['js title="a.js"', JS],
    ["rust,ignore", "fn main() {}"],
    ["PowerShell", "Get-Item 'x'"],
  ])("%s", async (name, code) => {
    await answered(fenced(name, code));
    expect(looks()).toEqual(["coloured"]);
    expect(block().textContent).toBe(`${code}\n`);
  });
});

describe("T-B1-03 no guessing (HL1)", () => {
  test.each([
    ["no language", fenced("", JS)],
    ["an unknown one", fenced("foo", JS)],
    ["constructor", fenced("constructor", JS)],
    ["__proto__", fenced("__proto__", JS)],
    ["a comma first", fenced(",js", JS)],
    ["indented code", `Text\n\n    ${JS.replace("\n", "\n    ")}`],
  ])("%s", async (_, markdown) => {
    const errors = vi.spyOn(console, "error");
    await answered(markdown);
    expect(looks()).toEqual(["plain"]);
    expect(block().textContent).toBe(`${JS}\n`);
    expect(errors).not.toHaveBeenCalled();
  });

  test("plain text and inline code", async () => {
    await answered(`${fenced("text", JS)}\n\nRun \`const a = 42\` now.`);
    expect(marks(document.body)).toEqual([]);
    expect(block().textContent).toBe(`${JS}\n`);
  });
});

describe("T-B1-04 a block that is still arriving (HL2)", () => {
  test("plain until its closing fence is there, whatever follows", async () => {
    const s = await writing("First:\n\n");
    for (const piece of [
      "```js",
      "\nconst a = 1;",
      "\nconst b = 2;\n",
      "const c = 3;\n",
      "`",
    ]) {
      await tell(s, delta(piece));
      expect(looks(), piece).not.toContain("coloured");
    }
    await tell(s, delta("``"), delta("\n"));
    expect(looks()).toEqual(["coloured"]);
    const before = block().innerHTML;
    await tell(s, delta("\nAnd more prose."));
    expect(block().innerHTML).toBe(before);
    expect(block().textContent).toBe(
      "const a = 1;\nconst b = 2;\nconst c = 3;\n",
    );
  });

  test("two closed blocks before an open one", async () => {
    await writing(
      `${fenced("js", JS)}\n\n${fenced("json", '{ "a": 1 }')}\n\n${FENCE}js\n${JS}`,
    );
    expect(looks()).toEqual(["coloured", "coloured", "plain"]);
  });
});

describe("T-B1-05 which fence closes a block (HL2)", () => {
  const INNER = `# Title\n\n${fenced("js", "let a = 1;")}`;
  const ROWS: [string, string, string[], string[], string | null][] = [
    [
      "a longer fence",
      `\`\`\`\`markdown\n${INNER}`,
      ["plain"],
      ["coloured"],
      INNER,
    ],
    [
      "a longer fence, closed",
      `\`\`\`\`markdown\n${INNER}\n\`\`\`\``,
      ["coloured"],
      ["coloured"],
      INNER,
    ],
    [
      "backticks in tildes",
      `~~~python\na = 'x'\n${FENCE}`,
      ["plain"],
      ["coloured"],
      `a = 'x'\n${FENCE}`,
    ],
    [
      "tildes",
      "~~~python\na = 'x'\n~~~",
      ["coloured"],
      ["coloured"],
      "a = 'x'",
    ],
    [
      "words after the fence",
      `${FENCE}js\nlet a = 1;\n${FENCE} more`,
      ["plain"],
      ["coloured"],
      `let a = 1;\n${FENCE} more`,
    ],
    [
      "a list and a quote",
      `- One:\n\n  ${FENCE}js\n  let a = 1;\n  ${FENCE}\n\n> ${FENCE}js\n> let a = 1;\n> ${FENCE}\n\nEnd`,
      ["coloured", "coloured"],
      ["coloured", "coloured"],
      "let a = 1;",
    ],
    [
      "a quote that ends first",
      `> ${FENCE}js\n> let a = 1;\n\nEnd`,
      ["plain"],
      ["coloured"],
      "let a = 1;",
    ],
    [
      "a fence too far in",
      `${FENCE}js\nlet a = 1;\n    ${FENCE}`,
      ["plain"],
      ["coloured"],
      `let a = 1;\n    ${FENCE}`,
    ],
    [
      "a quoted fence in the code",
      `${FENCE}markdown\n# Title\n> ${FENCE}`,
      ["plain"],
      ["coloured"],
      `# Title\n> ${FENCE}`,
    ],
    [
      "a longer closing fence, indented",
      `  ${FENCE}js\n  let a = 1;\n  ${FENCE}\`  \n\nEnd`,
      ["coloured"],
      ["coloured"],
      "let a = 1;",
    ],
  ];

  test.each(ROWS)("%s", async (_, markdown, running, after, code) => {
    const s = await writing(markdown);
    expect(looks()).toEqual(running);
    expect(block().textContent).toBe(`${String(code)}\n`);
    await tell(s, PART_END);
    expect(looks()).toEqual(after);
    expect(block().textContent).toBe(`${String(code)}\n`);
  });
});

describe("T-B1-06 an answer that ends inside a block (HL2)", () => {
  const OPEN = `${FENCE}js\n${JS}`;
  const stopped = (reason: "userStopped" | "transient"): ChatEvent => ({
    type: "taskState",
    taskId: "t1",
    state: "stopped",
    reason,
  });
  const ENDS: [string, ChatEvent[]][] = [
    ["a normal end", [PART_END, ended("STOP")]],
    [
      "Stop",
      [
        { type: "cancelRequested", taskId: "t1" },
        PART_END,
        ended("interruptedByUser"),
        stopped("userStopped"),
      ],
    ],
    [
      "an error",
      [
        PART_END,
        ended("error"),
        { type: "error", kind: "transient", message: "It broke." },
        stopped("transient"),
      ],
    ],
    ["the message's end alone", [ended("interruptedByRestart")]],
  ];

  test.each(ENDS)("%s", async (_, events) => {
    const s = await writing(OPEN);
    expect(looks()).toEqual(["plain"]);
    await tell(s, ...events);
    await push(s, [stateChanged("c1", "stopped", seqOf(s))]);
    expect(looks()).toEqual(["coloured"]);
    expect(block().textContent).toBe(`${JS}\n`);
  });

  test("a chat opened again", async () => {
    const all = [...RUNNING, delta(OPEN), ...must(ENDS[1])[1]];
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1", "stopped", all.length)];
      fr.on("chat.subscribe", () => {
        queueMicrotask(() => {
          fr.push(all.map((e, i) => ev("c1", i + 1, e)));
        });
        return { lastSeq: all.length };
      });
    });
    await openChat(s, "c1");
    expect(looks()).toEqual(["coloured"]);
  });
});

describe("T-B1-07 the size limits (HL4)", () => {
  // Numbers of exactly `n` characters, in lines of 1,000.
  const sized = (n: number): string =>
    `${"1".repeat(998)},\n`.repeat(60).slice(0, n);

  test.each([
    [49_999, "coloured"],
    [50_000, "coloured"],
    [50_001, "plain"],
  ])("a block of %i characters", async (n, look) => {
    await answered(
      `${fenced("json", sized(n))}\n\n${fenced("json", sized(9))}`,
    );
    expect(sized(n)).toHaveLength(n);
    expect(looks()).toEqual([look, "coloured"]);
    expect(block().textContent).toBe(`${sized(n)}\n`);
  });

  test.each([
    [2_000, "coloured"],
    [2_001, "plain"],
  ])("a line of %i characters", async (n, look) => {
    const code = `let a = 1;\n// ${"b".repeat(n - 3)}\nlet c = 2;`;
    await answered(`${fenced("js", code)}\n\n${fenced("js", JS)}`);
    expect(looks()).toEqual([look, "coloured"]);
    expect(block().textContent).toBe(`${code}\n`);
  });

  test("the first 200,000 characters of an answer, and each answer on its own", async () => {
    const five = Array.from({ length: 5 }, () => fenced("json", sized(49_000)));
    const s = await answered(five.join("\n\n"));
    expect(looks()).toEqual([
      "coloured",
      "coloured",
      "coloured",
      "coloured",
      "plain",
    ]);
    expect(block(4).textContent).toBe(`${sized(49_000)}\n`);
    await tell(s, ...answer("m2", fenced("js", JS)));
    expect(looks().at(-1)).toBe("coloured");
  });

  test("a finished block is coloured once, whatever arrives after it", async () => {
    const s = await writing(`${fenced("js", JS)}\n\nThen`);
    const first = block().innerHTML;
    const before = highlighted.count;
    expect(before).toBeGreaterThan(0);
    for (const piece of [" more", " prose.\n\n", "```js\nlet z", " = 1;"]) {
      await tell(s, delta(piece));
    }
    expect(highlighted.count).toBe(before);
    expect(block().innerHTML).toBe(first);
    await tell(s, delta(`\n${FENCE}`), PART_END);
    expect(highlighted.count).toBe(before + 1);
  });
});

describe("T-B1-08 hostile and broken code (HL3, HL1)", () => {
  test.each([
    [
      "html",
      "<img src=x onerror=alert(1)>\n</code></pre><script>alert(1)</script>\n&lt;b&gt; &amp;",
    ],
    ["js", 'const a = "cut'],
    ["js", `const a = "${"b".repeat(1_900)}";`],
    ["markdown", "[a](javascript:alert(1)) <b>x</b>"],
  ])("%s %#", async (lang, code) => {
    const errors = vi.spyOn(console, "error");
    await answered(fenced(lang, code));
    expect(block().textContent).toBe(`${code}\n`);
    expect(marks(block()).length).toBeGreaterThan(0);
    expect(
      document.querySelectorAll(".md :is(img, script, a, b)"),
    ).toHaveLength(0);
    expect(errors).not.toHaveBeenCalled();
  });

  test.each([
    ["an empty block", `${FENCE}js\n${FENCE}`, ""],
    ["blank lines", `${FENCE}js\n\n\n${FENCE}`, "\n\n"],
  ])("%s", async (_, markdown, text) => {
    const errors = vi.spyOn(console, "error");
    await answered(markdown);
    expect(block().textContent).toBe(text);
    expect(errors).not.toHaveBeenCalled();
  });
});

describe("T-B1-09 copy (HL6)", () => {
  const CODE = `def f():\n\treturn 'é \u{1F600}'  \n# &lt; ${"x".repeat(1_900)}\n\n`;
  const copies = (): HTMLButtonElement[] =>
    Array.from(document.querySelectorAll<HTMLButtonElement>(".answer .copy"));
  const press = async (b: HTMLButtonElement): Promise<void> => {
    act(() => {
      fireEvent.click(b);
    });
    await settle();
  };

  test.each([
    ["coloured", "python", CODE],
    ["no language", "", CODE],
    ["over the limit", "python", CODE + "y".repeat(50_000)],
    ["an endless line", "python", CODE + "y".repeat(2_001)],
  ])("%s", async (_, lang, code) => {
    const markdown = `Before\n\n${fenced(lang, code)}\n\nAfter`;
    await answered(markdown);
    const [ofBlock, ofAnswer] = copies();
    await press(must(ofBlock));
    await press(must(ofAnswer));
    expect(writes).toEqual([code, markdown]);
  });

  test("the same before and after the colours come", async () => {
    const s = await writing(`${FENCE}python\n${CODE}`);
    await press(must(copies()[0]));
    await tell(s, delta(`\n${FENCE}\n`));
    expect(looks()).toEqual(["coloured"]);
    await press(must(copies()[0]));
    expect(writes[1]).toBe(CODE);
    expect(CODE.startsWith(must(writes[0]))).toBe(true);
    expect(must(writes[0]).trimEnd()).toBe(CODE.trimEnd());
  });
});

test("T-B1-11 only answers (HL7)", async () => {
  const code = fenced("js", JS);
  const s = await open("running");
  await tell(
    s,
    said("u1", code),
    { type: "taskState", taskId: "t1", state: "running" },
    { type: "messageStarted", messageId: "m1", role: "model" },
    {
      type: "toolCall",
      messageId: "m1",
      partIndex: 0,
      callId: "k0",
      name: "run_shell",
      args: { command: `echo '${code}'` },
    },
    {
      type: "toolResult",
      callId: "k0",
      name: "run_shell",
      outcome: "ok",
      display: code,
    },
    { type: "harnessNote", taskId: "t1", text: code },
    CALL,
    { ...ASK, summary: code } as ChatEvent,
  );
  for (const b of document.querySelectorAll<HTMLButtonElement>(
    '.rows [aria-expanded="false"]',
  )) {
    act(() => {
      fireEvent.click(b);
    });
    await settle();
  }
  expect(document.body.textContent).toContain("const a = 42; // why");
  expect(document.querySelector(".bubble")?.textContent).toBe(code);
  expect(marks(document.body)).toEqual([]);
  expect(document.querySelectorAll('[class*="hljs"]')).toHaveLength(0);
});
