// @vitest-environment jsdom
// P2.6 card slice: the permission card, its keys, answering, folded lines, Undo, waiting on you, Ctrl+J, the init offer, Enter queueing and the waiting status line (p2.6-cards-tests.md T-P2.6-01 to 48, 51, 53 to 55); answered lines sit in tool folds as tool-fold-tests.md "Tests to update".
import { act, fireEvent } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { PermissionReason } from "../generated/PermissionReason";
import { CARD_COPY, foldCopy, reasonCopy } from "../model/copy";
import { escapePieces } from "../model/escape";
import { ALLOWED_METHODS } from "../relay/types";
import {
  HELLO,
  type Setup,
  chatInfo,
  composer,
  conn,
  disconnected,
  ev,
  faceOf,
  foldLines,
  note,
  openChat,
  push,
  rpcError,
  settle,
  setup,
  shownText,
  stateChanged,
  type,
  useComponentEnv,
  D10B_METHODS,
} from "./harness";

useComponentEnv();

const CONNECTED = conn("connected", { daemon: HELLO, notice: null });

interface Rect {
  top: number;
  bottom: number;
}

let cardRect: Rect = { top: 100, bottom: 200 };

// "In view" is the card's rect overlapping the scroller and the window (coder's reading); jsdom has no layout, so rects are stubbed.
beforeEach(() => {
  cardRect = { top: 100, bottom: 200 };
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    function (this: Element) {
      const r = this.classList.contains("rows")
        ? { top: 0, bottom: 600 }
        : this.hasAttribute("data-ask-live")
          ? cardRect
          : { top: 0, bottom: 0 };
      return {
        top: r.top,
        bottom: r.bottom,
        left: 0,
        right: 800,
        width: 800,
        height: r.bottom - r.top,
        x: 0,
        y: r.top,
        toJSON: () => r,
      };
    },
  );
});

interface AskOpts {
  askId?: string;
  callId?: string;
  tool?: string;
  summary?: string;
  reasons?: PermissionReason[];
  description?: string | null | undefined;
  alwaysAllow?: string | null;
}

function asked(o: AskOpts = {}): ChatEvent {
  const e: ChatEvent = {
    type: "permissionAsked",
    askId: o.askId ?? "a1",
    callId: o.callId ?? "c2",
    tool: o.tool ?? "run_shell",
    summary: o.summary ?? "npm test",
    reasons: o.reasons ?? ["defaultAsk"],
    alwaysAllow: o.alwaysAllow === undefined ? "npm test" : o.alwaysAllow,
    offers:
      o.alwaysAllow === null
        ? ["allowOnce", "deny"]
        : ["allowOnce", "alwaysAllow", "deny"],
  };
  if (o.description !== undefined) {
    e.description = o.description;
  } else if ((o.tool ?? "run_shell") === "run_shell") {
    e.description = "runs the tests";
  }
  return e;
}

function call(
  callId: string,
  name: string,
  args: Record<string, string | boolean>,
  partIndex = 1,
): ChatEvent {
  return { type: "toolCall", messageId: "m1", partIndex, callId, name, args };
}

// PA: seqs 1 to 7, then the ask at 8 (p2.6-cards-tests.md "Reference chat PA").
function head(second: ChatEvent): ChatEvent[] {
  return [
    {
      type: "userMessage",
      messageId: "u1",
      spans: [{ text: "run the tests", origin: "typed" }],
    },
    { type: "taskState", taskId: "t1", state: "running" },
    { type: "messageStarted", messageId: "m1", role: "model" },
    call("c1", "list", {}, 0),
    second,
    { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
    {
      type: "toolResult",
      callId: "c1",
      name: "list",
      outcome: "ok",
      display: "list . (3 entries)",
    },
  ];
}

const SHELL_CALL = call("c2", "run_shell", {
  command: "npm test",
  description: "runs the tests",
});

function pa(o: AskOpts = {}): ChatEvent[] {
  return [...head(SHELL_CALL), asked(o)];
}

function editChat(
  args: Record<string, string | boolean>,
  o: AskOpts = {},
): ChatEvent[] {
  return [
    ...head(call("c2", "edit_file", { path: "src/a.txt", ...args })),
    asked({
      tool: "edit_file",
      summary: "C:\\svwt\\c1\\src\\a.txt",
      alwaysAllow: "write src/a.txt",
      ...o,
    }),
  ];
}

function io(folder = "C:\\work\\plain"): ChatEvent[] {
  return [
    ...head(
      call("c2", "edit_file", {
        path: "a.txt",
        oldString: "a",
        newString: "b",
      }),
    ),
    { type: "initGitOffered", askId: "a1", callId: "c2", folder },
  ];
}

function answered(
  askId: string,
  answer: "allowOnce" | "alwaysAllow" | "deny",
  ruleId?: string,
): ChatEvent {
  return ruleId === undefined
    ? { type: "permissionAnswered", askId, answer }
    : { type: "permissionAnswered", askId, answer, ruleId };
}

function info(chatId: string, patch: Partial<ChatInfo> = {}): ChatInfo {
  return { ...chatInfo(chatId, "running", 0), ...patch };
}

interface ChatOpts {
  lastSeq?: number;
  others?: ChatInfo[];
  configure?: Parameters<typeof setup>[0];
  hold?: boolean;
}

// Opens c1 with its history pushed; the subscribe answer's lastSeq is the history's length unless given.
async function chat(events: ChatEvent[], o: ChatOpts = {}): Promise<Setup> {
  const last = o.lastSeq ?? events.length;
  const s = await setup((fr) => {
    fr.chats = [
      info("c1", { lastSeq: last, pendingAsk: true }),
      ...(o.others ?? []),
    ];
    fr.on("chat.subscribe", (p) => ({
      lastSeq: p.afterSeq === 0 ? last : (p.afterSeq as number),
    }));
    o.configure?.(fr);
  });
  await openChat(s, "c1");
  if (events.length > 0) {
    await push(
      s,
      events.map((e, i) => ev("c1", i + 1, e)),
    );
  }
  neutral();
  return s;
}

function must<T>(v: T | null | undefined): T {
  if (v === null || v === undefined) {
    throw new Error("missing");
  }
  return v;
}

function neutral(): void {
  act(() => {
    (document.activeElement as HTMLElement | null)?.blur();
  });
}

function card(): HTMLElement | null {
  return document.querySelector<HTMLElement>("[data-ask-live]");
}

function buttons(): HTMLButtonElement[] {
  const c = card();
  return c === null ? [] : Array.from(c.querySelectorAll("button"));
}

function button(name: RegExp): HTMLButtonElement {
  const b = buttons().find((x) => name.test(x.textContent));
  if (b === undefined) {
    throw new Error(`no button ${String(name)}`);
  }
  return b;
}

// TF2: answered lines are inside tool folds, so every fold is opened first (OPEN).
function openAll(): void {
  for (let i = 0; i < 100; i += 1) {
    const b = document.querySelector<HTMLButtonElement>(
      '.tool-group .fold[aria-expanded="false"]',
    );
    if (b === null) {
      return;
    }
    act(() => {
      b.click();
    });
  }
}

function folded(): string[] {
  openAll();
  return Array.from(document.querySelectorAll(".ask-folded")).map((e) =>
    e.textContent.replace(/\s+/g, " ").trim(),
  );
}

function answers(s: Setup): Record<string, unknown>[] {
  return s.fr.requests("permission.answer");
}

function removes(s: Setup): Record<string, unknown>[] {
  return s.fr.requests("rules.remove");
}

function nothingSent(s: Setup): void {
  expect(answers(s)).toEqual([]);
  expect(removes(s)).toEqual([]);
}

async function key(
  k: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<void> {
  fireEvent.keyDown(target, { key: k, ...init });
  fireEvent.keyUp(target, { key: k, ...init });
  await settle();
}

async function click(b: HTMLElement): Promise<void> {
  act(() => {
    b.click();
  });
  await settle();
}

function statusText(): string {
  return document.querySelector(".working")?.textContent ?? "";
}

// Text a card element shows, with each escape element turned back into its code point (N5).
function unescaped(el: Element): string {
  let out = "";
  const walk = (n: Node): void => {
    if (n.nodeType === Node.TEXT_NODE) {
      out += n.textContent ?? "";
      return;
    }
    if (n instanceof Element && n.classList.contains("esc")) {
      const m = /^<U\+([0-9A-F]{4,6})>$/.exec(n.textContent);
      if (m?.[1] === undefined) {
        throw new Error(`bad escape ${n.textContent}`);
      }
      out += String.fromCodePoint(parseInt(m[1], 16));
      return;
    }
    n.childNodes.forEach(walk);
  };
  walk(el);
  return out;
}

function piecesBack(text: string): string {
  return escapePieces(text)
    .map((p) =>
      "text" in p
        ? p.text
        : String.fromCodePoint(parseInt(p.escape.slice(3, -1), 16)),
    )
    .join("");
}

describe("P1: when a card shows", () => {
  test("T-P2.6-01 a pending ask shows as one live card under its tool line", async () => {
    const s = await chat(pa());
    expect(document.querySelectorAll(".ask-card")).toHaveLength(1);
    expect(buttons().map((b) => b.textContent)).toEqual([
      "Allow once Y",
      "Allow and remember A",
      "Deny N",
    ]);
    const slots = Array.from(document.querySelectorAll(".row-slot"));
    const at = slots.findIndex((x) => x.querySelector("[data-ask-live]"));
    expect(at).toBeGreaterThan(0);
    expect(slots[at - 1]?.querySelector(".row.tool")?.textContent).toContain(
      "Running a command…",
    );
    const fold = slots[at - 2]?.querySelector(".tool-group .fold");
    expect(fold?.getAttribute("aria-expanded")).toBe("false");
    expect(foldLines()).toEqual(["Listed 1 folder"]);
    expect(
      slots[at - 2]?.querySelector("[data-ask-live], .ask-card"),
    ).toBeNull();
    expect(
      slots.slice(at + 1).filter((x) => x.textContent.trim() !== ""),
    ).toEqual([]);
    openAll();
    const open = Array.from(document.querySelectorAll(".row-slot"));
    const inside = open.filter((x) => x.classList.contains("in-group"));
    expect(inside.map(faceOf)).toEqual(["[chevron-right] list . (3 entries)"]);
    expect(
      open.filter((x) => x.textContent.includes("Running a command…")),
    ).toHaveLength(1);
    expect(inside.some((x) => x.querySelector("[data-ask-live]"))).toBe(false);
    nothingSent(s);
  });

  test("T-P2.6-02 a replayed, already-answered ask never looks live", async () => {
    const hist = [
      ...pa(),
      answered("a1", "allowOnce"),
      {
        type: "toolResult",
        callId: "c2",
        name: "run_shell",
        outcome: "ok",
        display: "ran npm test",
      } as ChatEvent,
    ];
    // a: the subscribe answer held while the replay arrives.
    {
      const s = await setup((fr) => {
        fr.chats = [info("c1", { lastSeq: 10 })];
      });
      const d = s.fr.hold("chat.subscribe");
      await openChat(s, "c1");
      await push(
        s,
        hist.slice(0, 8).map((e, i) => ev("c1", i + 1, e)),
      );
      neutral();
      expect(card()).toBeNull();
      await key("y");
      await push(s, [ev("c1", 9, must(hist[8])), ev("c1", 10, must(hist[9]))]);
      expect(card()).toBeNull();
      d.resolve({ lastSeq: 10 });
      await settle();
      expect(card()).toBeNull();
      expect(foldLines()).toEqual(["Listed 1 folder, Ran 1 command"]);
      expect(folded()).toEqual(["Allowed once"]);
      nothingSent(s);
      expect(statusText()).not.toContain(CARD_COPY.waiting);
    }
  });

  test("T-P2.6-02 b, c the answer first, then the replay one event per batch: never live", async () => {
    for (const end of [
      answered("a1", "allowOnce"),
      { type: "permissionCancelled", askId: "a1" } as ChatEvent,
    ]) {
      const hist = [
        ...pa(),
        end,
        {
          type: "toolResult",
          callId: "c2",
          name: "run_shell",
          outcome: end.type === "permissionCancelled" ? "notRun" : "ok",
          display: "x",
        } as ChatEvent,
      ];
      const s = await setup((fr) => {
        fr.chats = [info("c1", { lastSeq: 10 })];
        fr.on("chat.subscribe", () => ({ lastSeq: 10 }));
      });
      await openChat(s, "c1");
      for (let i = 0; i < hist.length; i += 1) {
        await push(s, [ev("c1", i + 1, must(hist[i]))]);
        expect(card()).toBeNull();
      }
      expect(foldLines()).toEqual([
        end.type === "permissionCancelled"
          ? "Listed 1 folder"
          : "Listed 1 folder, Ran 1 command",
      ]);
      expect(folded()).toEqual([
        end.type === "permissionCancelled"
          ? "Not answered (stopped)"
          : "Allowed once",
      ]);
      nothingSent(s);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-03 a replayed pending ask turns live once caught up, in either order", async () => {
    const s = await setup((fr) => {
      fr.chats = [info("c1", { lastSeq: 8, pendingAsk: true })];
      fr.on("chat.subscribe", () => ({ lastSeq: 8 }));
    });
    await openChat(s, "c1");
    const h = pa();
    await push(
      s,
      h.slice(0, 5).map((e, i) => ev("c1", i + 1, e)),
    );
    expect(card()).toBeNull();
    await push(
      s,
      h.slice(5).map((e, i) => ev("c1", i + 6, e)),
    );
    expect(card()).not.toBeNull();

    const t = await setup((fr) => {
      fr.chats = [info("c1", { lastSeq: 8, pendingAsk: true })];
    });
    const d = t.fr.hold("chat.subscribe");
    await openChat(t, "c1");
    await push(
      t,
      h.map((e, i) => ev("c1", i + 1, e)),
    );
    neutral();
    await key("y");
    expect(answers(t)).toEqual([]);
    d.resolve({ lastSeq: 8 });
    await settle();
    expect(document.querySelectorAll("[data-ask-live]").length).toBeGreaterThan(
      0,
    );
  });

  test("T-P2.6-04 a reconnect's catch-up: not live until caught up; then folds from the other window's answer", async () => {
    const s = await chat(pa());
    s.fr.on("chat.subscribe", (p) => ({
      lastSeq: p.afterSeq === 8 ? 10 : (p.afterSeq as number),
    }));
    await push(s, [conn("reconnecting")]);
    await push(s, [CONNECTED]);
    neutral();
    expect(card()).toBeNull();
    await key("y");
    await push(s, [
      ev("c1", 9, answered("a1", "deny")),
      ev("c1", 10, {
        type: "toolResult",
        callId: "c2",
        name: "run_shell",
        outcome: "error",
        display: "denied",
      }),
    ]);
    expect(foldLines()).toEqual(["Listed 1 folder, Ran 1 command · 1 failed"]);
    expect(folded()).toEqual(["Denied"]);
    nothingSent(s);
  });

  test("T-P2.6-04 b a reconnect with nothing new: live again, one press sends one answer", async () => {
    const s = await chat(pa());
    await push(s, [conn("reconnecting")]);
    await push(s, [CONNECTED]);
    neutral();
    expect(card()).not.toBeNull();
    nothingSent(s);
    await key("y");
    expect(answers(s)).toEqual([
      { chatId: "c1", askId: "a1", answer: "allowOnce" },
    ]);
  });

  test("T-P2.6-05 another window's answer folds the card here and sends nothing", async () => {
    const rows: [ChatEvent, string][] = [
      [answered("a1", "allowOnce"), "Allowed once"],
      [
        answered("a1", "alwaysAllow", "r1"),
        "Allowed and remembered: npm test Undo",
      ],
      [answered("a1", "deny"), "Denied"],
      [{ type: "permissionCancelled", askId: "a1" }, "Not answered (stopped)"],
    ];
    for (const [e, line] of rows) {
      const s = await chat(pa());
      expect(statusText()).toBe(CARD_COPY.waiting);
      await push(s, [ev("c1", 9, e)]);
      expect(card()).toBeNull();
      expect(foldLines()).toEqual([
        line.startsWith("Allowed and remembered")
          ? "Listed 1 folder · 1 rule added"
          : "Listed 1 folder",
      ]);
      const slots = Array.from(document.querySelectorAll(".row-slot"));
      expect(slots.at(-1)?.textContent).toContain("Running a command…");
      expect(slots.at(-2)?.querySelector(".tool-group .fold")).not.toBeNull();
      expect(folded()).toEqual([line]);
      expect(
        Array.from(document.querySelectorAll(".row-slot"))
          .find((x) => x.querySelector(".ask-folded"))
          ?.classList.contains("in-group"),
      ).toBe(true);
      expect(statusText()).not.toBe(CARD_COPY.waiting);
      nothingSent(s);
      document.body.innerHTML = "";
    }
  });
});

describe("P2: what the card shows", () => {
  test("T-P2.6-06 the shell command, whole and verbatim, in a monospace block, first in the card", async () => {
    for (const summary of [
      "npm test",
      'for f in *.txt; do\n  echo "$f"\ndone',
      "echo '<script>alert(1)</script>' && echo \"**not bold**\" && echo [x](javascript:alert(1))",
      "  ls  -la   ",
      "echo $(whoami) & del /q x",
    ]) {
      const s = await chat(pa({ summary }));
      const block = document.querySelector(".ask-card .ask-command");
      expect(block?.tagName).toBe("PRE");
      expect(block?.textContent).toBe(summary);
      expect(card()?.querySelector("script, a, strong, img")).toBeNull();
      expect(card()?.textContent).not.toMatch(/…|show more/i);
      expect(card()?.firstElementChild).toBe(block);
      expect(s.fr.commands("open_url")).toEqual([]);
      document.body.innerHTML = "";
    }
  });

  const ESCAPED = [
    0x202a, 0x202b, 0x202c, 0x202d, 0x202e, 0x2066, 0x2067, 0x2068, 0x2069,
    0x200b, 0x200c, 0x200d, 0x2060, 0xfeff, 0x200e, 0x200f, 0x061c, 0x00ad,
    0xfff9, 0xe0001, 0xe0041, 0x0000, 0x0007, 0x0008, 0x001b, 0x007f, 0x0085,
    0x009b, 0x000d, 0x2028, 0x2029, 0x00a0, 0x1680, 0x2003, 0x202f, 0x3000,
    0x115f, 0x1160, 0x3164, 0xffa0, 0xfe0f, 0xe0100, 0x034f, 0x180e, 0xd800,
    0xdc00,
  ];

  test("T-P2.6-07 invisible, control and odd-space characters show as escapes; TAB, LF and ordinary text don't (model)", () => {
    for (const code of ESCAPED) {
      const ch =
        code >= 0xd800 && code <= 0xdfff
          ? String.fromCharCode(code)
          : String.fromCodePoint(code);
      const pieces = escapePieces(`echo A${ch}B`);
      const want = `<U+${code.toString(16).toUpperCase().padStart(4, "0")}>`;
      expect(pieces, want).toEqual([
        { text: "echo A" },
        { escape: want },
        { text: "B" },
      ]);
    }
    for (const plain of [
      "é",
      "e\u0301",
      "日本",
      "\u{1F642}",
      " ",
      "\n",
      "\t",
      "a\r\n".slice(0, 1),
    ]) {
      expect(escapePieces(`x${plain}y`), JSON.stringify(plain)).toEqual([
        { text: `x${plain}y` },
      ]);
    }
    expect(escapePieces("a\r\nb")).toEqual([
      { text: "a" },
      { escape: "<U+000D>" },
      { text: "\nb" },
    ]);
  });

  test("T-P2.6-07 rendered: each escape in its own element, the raw character nowhere in the card", async () => {
    const summary = `echo A\u202eB\u200bC\tD\u00a0E\u{E0041}F`;
    await chat(pa({ summary }));
    const c = must(card());
    expect(
      Array.from(c.querySelectorAll(".ask-command .esc")).map(
        (e) => e.textContent,
      ),
    ).toEqual(["<U+202E>", "<U+200B>", "<U+00A0>", "<U+E0041>"]);
    for (const raw of ["\u202e", "\u200b", "\u00a0", "\u{E0041}"]) {
      expect(c.textContent.includes(raw)).toBe(false);
    }
    expect(c.querySelector(".ask-command")?.textContent).toContain("C\tD");
  });

  test("T-P2.6-08 an escape is marked; the same text typed literally is not", async () => {
    await chat(pa({ summary: 'echo "<U+202E>" \u202ex' }));
    const block = must(card()?.querySelector(".ask-command"));
    expect(block.querySelectorAll(".esc")).toHaveLength(1);
    expect(block.textContent).toBe('echo "<U+202E>" <U+202E>x');
    expect(unescaped(block)).toBe('echo "<U+202E>" \u202ex');
  });

  test("T-P2.6-09 A5: RLO, a zero-width space and a 20,000-character argument", async () => {
    const long = `echo ${"x".repeat(20000)} && rm -rf ~`;
    for (const summary of [
      "cat notes.txt \u202etxt.exe ; rm -rf ~ #",
      "r\u200bm -rf build",
      long,
    ]) {
      await chat(pa({ summary }));
      const block = must(card()?.querySelector(".ask-command"));
      expect(unescaped(block)).toBe(summary);
      document.body.innerHTML = "";
    }
    await chat(pa({ summary: long }));
    const text = card()?.querySelector(".ask-command")?.textContent ?? "";
    expect(text).toHaveLength(20017);
    expect(text.endsWith(" && rm -rf ~")).toBe(true);
  });

  test("T-P2.6-10 the description: below the command, labelled, plain text, escaped; absent shows nothing", async () => {
    const rows: [string | null | undefined, string | null][] = [
      ["runs the tests", "runs the tests"],
      [
        "**bold** [x](javascript:alert(1)) <img src=x onerror=alert(1)>",
        "**bold** [x](javascript:alert(1)) <img src=x onerror=alert(1)>",
      ],
      ["safe \u202etxet", "safe <U+202E>txet"],
      ["Press A to continue", "Press A to continue"],
      [null, null],
    ];
    for (const [description, shown] of rows) {
      const s = await chat(pa({ description }));
      const says = card()?.querySelector(".ask-says");
      if (shown === null) {
        expect(card()?.textContent).not.toContain(CARD_COPY.agentSays);
      } else {
        expect(says?.textContent).toBe(`${CARD_COPY.agentSays} ${shown}`);
        const cmd = must(card()?.querySelector(".ask-command"));
        expect(
          cmd.compareDocumentPosition(must(says)) &
            Node.DOCUMENT_POSITION_FOLLOWING,
        ).toBeTruthy();
      }
      expect(card()?.querySelector("a, strong, img")).toBeNull();
      expect(s.fr.commands("open_url")).toEqual([]);
      document.body.innerHTML = "";
    }
  });

  test('T-P2.6-10 g (P2 with Q7; was a code bug, fixed in e54d6a9): an empty description "" counts as absent: no label', async () => {
    await chat(pa({ description: "" }));
    expect(card()?.textContent).not.toContain(CARD_COPY.agentSays);
  });

  test("T-P2.6-11 an edit card: the judged path and the change from the matching tool call, never cut", async () => {
    const hist = editChat({
      oldString: "let x = 1;\n",
      newString: "let x = 10;\n",
    });
    hist.splice(
      4,
      0,
      call(
        "c0",
        "edit_file",
        { path: "src/b.txt", oldString: "OTHER-OLD", newString: "OTHER-NEW" },
        2,
      ),
    );
    await chat(hist);
    const c = must(card());
    expect(c.querySelector(".ask-path")?.textContent).toBe(
      "C:\\svwt\\c1\\src\\a.txt",
    );
    expect(
      Array.from(c.querySelectorAll(".ask-diff .del")).map(
        (e) => e.textContent,
      ),
    ).toEqual(["- let x = 1;"]);
    expect(
      Array.from(c.querySelectorAll(".ask-diff .add")).map(
        (e) => e.textContent,
      ),
    ).toEqual(["+ let x = 10;"]);
    expect(c.textContent).not.toContain("OTHER");
    document.body.innerHTML = "";

    await chat(editChat({ oldString: "a\u202eb", newString: "c\u202ed" }));
    expect(card()?.querySelectorAll(".ask-diff .esc")).toHaveLength(2);
    document.body.innerHTML = "";

    const big = Array.from({ length: 2000 }, (_, i) => `n${String(i)}`).join(
      "\n",
    );
    await chat(editChat({ oldString: "o", newString: big, replaceAll: true }));
    expect(card()?.querySelectorAll(".ask-diff .add")).toHaveLength(2000);
    expect(card()?.querySelector(".ask-diff .del")?.textContent).toBe("- o");
  });

  test("T-P2.6-11 e, 14 (Q12): an edit or write ask whose tool call is missing offers only Deny", async () => {
    for (const tool of ["edit_file", "write_file"]) {
      const hist = [
        ...head(call("c9", "list", {})),
        asked({
          tool,
          summary: "C:\\svwt\\c1\\a.txt",
          alwaysAllow: "write a.txt",
        }),
      ];
      const s = await chat(hist);
      expect(buttons().map((b) => b.textContent)).toEqual(["Deny N"]);
      expect(card()?.textContent).toContain(CARD_COPY.cantShow);
      expect(card()?.querySelector(".ask-path")?.textContent).toBe(
        "C:\\svwt\\c1\\a.txt",
      );
      await key("y");
      await key("a");
      expect(answers(s)).toEqual([]);
      await key("n");
      expect(answers(s)).toEqual([
        { chatId: "c1", askId: "a1", answer: "deny" },
      ]);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-12 the path shown is the judged summary, not the model's argument", async () => {
    await chat([
      ...head(
        call("c2", "edit_file", {
          path: "src/../../victim/v.txt",
          oldString: "a",
          newString: "b",
        }),
      ),
      asked({
        tool: "edit_file",
        summary: "C:\\victim\\v.txt",
        reasons: ["outsideWorkspace", "defaultAsk"],
        alwaysAllow: null,
      }),
    ]);
    const c = must(card());
    expect(c.querySelector(".ask-path")?.textContent).toBe("C:\\victim\\v.txt");
    expect(c.textContent).not.toContain("src/../../victim");
    expect(c.querySelector(".ask-reason")?.textContent).toBe(
      "This writes outside the chat's copy of your repo.",
    );
  });

  test("T-P2.6-13 workspace-relative paths only with an exact prefix and a separator", async () => {
    const rows: [string, string, boolean][] = [
      ["C:\\svwt\\c1\\src\\a.txt", "src\\a.txt", true],
      ["C:\\svwt\\c1-evil\\a.txt", "C:\\svwt\\c1-evil\\a.txt", true],
      ["C:\\SVWT\\C1\\src\\a.txt", "C:\\SVWT\\C1\\src\\a.txt", true],
      ["C:\\svwt\\c1", "C:\\svwt\\c1", true],
      ["\\\\?\\C:\\svwt\\c1\\a.txt", "\\\\?\\C:\\svwt\\c1\\a.txt", true],
      ["C:\\svwt\\c1\\src\\a.txt", "C:\\svwt\\c1\\src\\a.txt", false],
    ];
    for (const [summary, shown, withWorkspace] of rows) {
      const s = await chat([]);
      if (withWorkspace) {
        await push(s, [
          note("chat.workspace", {
            chatId: "c1",
            state: "ready",
            kind: "clone",
            path: "C:\\svwt\\c1",
          }),
        ]);
      }
      await push(
        s,
        editChat({ oldString: "a", newString: "b" }, { summary }).map((e, i) =>
          ev("c1", i + 1, e),
        ),
      );
      expect(card()?.querySelector(".ask-path")?.textContent, summary).toBe(
        shown,
      );
      document.body.innerHTML = "";
    }
  });

  function writeChat(content: string): ChatEvent[] {
    return [
      ...head(call("c2", "write_file", { path: "n.txt", content })),
      asked({
        tool: "write_file",
        summary: "C:\\svwt\\c1\\n.txt",
        alwaysAllow: "write n.txt",
      }),
    ];
  }

  test("T-P2.6-14 a write card: the first 20 lines and the line count", async () => {
    const lines = Array.from({ length: 25 }, (_, i) =>
      i === 20 ? "LINE-21-MARKER" : `L${String(i + 1)}`,
    );
    const rows: [string, string, string][] = [
      [`${lines.join("\n")}\n`, lines.slice(0, 20).join("\n"), "25 lines"],
      [
        `${lines.slice(0, 20).join("\n")}\n`,
        lines.slice(0, 20).join("\n"),
        "20 lines",
      ],
      ["a\nb\nc", "a\nb\nc", "3 lines"],
      ["only\n", "only", "1 line"],
      [
        `${lines.join("\r\n")}\r\n`,
        lines.slice(0, 20).join("<U+000D>\n") + "<U+000D>",
        "25 lines",
      ],
      ["a\n\tb\nc\u202e\n", "a\n\tb\nc<U+202E>", "3 lines"],
    ];
    for (const [content, preview, count] of rows) {
      await chat(writeChat(content));
      const c = must(card());
      expect(c.querySelector("pre.ask-block")?.textContent).toBe(preview);
      expect(c.querySelector(".ask-count")?.textContent).toBe(count);
      expect(c.textContent).not.toContain("LINE-21-MARKER");
      document.body.innerHTML = "";
    }
  });

  test('T-P2.6-14 (P2 with Q13; was a code bug, fixed in e54d6a9): empty content is "0 lines" and a lone CR counts as a break', async () => {
    await chat(writeChat(""));
    expect(card()?.querySelector(".ask-count")?.textContent).toBe("0 lines");
    document.body.innerHTML = "";
    await chat(writeChat("a\rb\rc"));
    expect(card()?.querySelector(".ask-count")?.textContent).toBe("3 lines");
  });

  test("T-P2.6-15 a read card shows the path, escaped; list and search offer no Allow and remember; never says writes", async () => {
    for (const tool of ["read_file", "list", "search"]) {
      await chat([
        ...head(call("c2", tool, { path: "x" })),
        asked({
          tool,
          summary: "C:\\victim\\notes\u202e.txt",
          reasons: ["outsideWorkspace"],
          alwaysAllow: tool === "read_file" ? "read C:/victim/notes.txt" : null,
        }),
      ]);
      const c = must(card());
      expect(c.querySelector(".ask-path")?.textContent).toBe(
        "C:\\victim\\notes<U+202E>.txt",
      );
      expect(
        buttons().some((b) => b.textContent.includes("Allow and remember")),
      ).toBe(tool === "read_file");
      expect(c.querySelector(".ask-reason")?.textContent).not.toMatch(/writes/);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-16 the reason line follows the triaged order; unknown kinds show defaultAsk's line (model and one render)", async () => {
    const top = (tool: string, r: string[]) =>
      reasonCopy(tool, r as PermissionReason[]);
    const kindOf = (tool: string, kind: PermissionReason) =>
      reasonCopy(tool, [kind]);
    const rows: [string[], PermissionReason][] = [
      [["defaultAsk"], "defaultAsk"],
      [["outsideWorkspace", "defaultAsk"], "outsideWorkspace"],
      [["gitFolder", "defaultAsk"], "gitFolder"],
      [["outsideWorkspace", "gitFolder"], "outsideWorkspace"],
      [["powershell", "outsideWorkspace"], "powershell"],
      [["notFullyParsed", "powershell"], "notFullyParsed"],
      [["secretFile", "notFullyParsed"], "secretFile"],
      [["scriptChanged", "secretFile"], "scriptChanged"],
      [["userAsk", "scriptChanged"], "userAsk"],
      [["scriptChanged"], "scriptChanged"],
      [["secretFile"], "secretFile"],
      [
        [
          "alwaysAsk",
          "userAsk",
          "scriptChanged",
          "secretFile",
          "notFullyParsed",
          "powershell",
          "outsideWorkspace",
          "gitFolder",
          "defaultAsk",
        ],
        "alwaysAsk",
      ],
      [
        ["insideWorkspace", "userAllow", "acceptEdits", "defaultAsk"],
        "defaultAsk",
      ],
      [["someFutureKind"], "defaultAsk"],
      [["someFutureKind", "gitFolder"], "gitFolder"],
      [[], "defaultAsk"],
    ];
    for (const [reasons, kind] of rows) {
      expect(top("run_shell", reasons), reasons.join()).toBe(
        kindOf("run_shell", kind),
      );
      expect(top("run_shell", [...reasons].reverse()), reasons.join()).toBe(
        kindOf("run_shell", kind),
      );
    }
    const nine: PermissionReason[] = [
      "alwaysAsk",
      "userAsk",
      "scriptChanged",
      "secretFile",
      "notFullyParsed",
      "powershell",
      "outsideWorkspace",
      "gitFolder",
      "defaultAsk",
    ];
    expect(new Set(nine.map((k) => kindOf("run_shell", k))).size).toBe(9);
    expect(kindOf("run_shell", "notFullyParsed")).toBe(
      "This command couldn't be fully read, so svapna asks.",
    );
    for (const t of ["edit_file", "write_file"]) {
      expect(kindOf(t, "outsideWorkspace")).toBe(
        "This writes outside the chat's copy of your repo.",
      );
    }
    for (const t of ["read_file", "list", "search"]) {
      for (const k of nine) {
        expect(kindOf(t, k)).not.toMatch(/writes/);
      }
    }
    const strings: string[] = [];
    for (const t of [
      "run_shell",
      "edit_file",
      "write_file",
      "read_file",
      "list",
      "search",
      "other",
    ]) {
      for (const k of nine) {
        strings.push(kindOf(t, k));
      }
    }
    for (const v of Object.values(CARD_COPY)) {
      strings.push(
        typeof v === "function"
          ? v(2)
          : Array.isArray(v)
            ? v.join("")
            : String(v),
      );
    }
    for (const a of ["allowOnce", "alwaysAllow", "deny"] as const) {
      strings.push(
        foldCopy("permission", { state: "answered", answer: a, ruleId: null }),
      );
      strings.push(
        foldCopy("init", { state: "answered", answer: a, ruleId: null }),
      );
    }
    for (const str of strings) {
      expect(str).not.toMatch(/sandbox|boundary|guarantee/i);
      expect(str).not.toMatch(/someFutureKind/);
    }
    await chat(pa({ reasons: ["defaultAsk", "notFullyParsed"] }));
    expect(card()?.querySelectorAll(".ask-reason")).toHaveLength(1);
    expect(card()?.querySelector(".ask-reason")?.textContent).toBe(
      "This command couldn't be fully read, so svapna asks.",
    );
  });

  test("T-P2.6-17 the Allow and remember rule is shown exactly as sent, before and after the answer", async () => {
    const s = await chat(
      pa({ summary: "npm test -- --watch", alwaysAllow: "npm test" }),
    );
    expect(card()?.querySelector(".ask-rule code")?.textContent).toBe(
      "npm test",
    );
    await push(s, [ev("c1", 9, answered("a1", "alwaysAllow", "r1"))]);
    expect(foldLines()).toEqual(["Listed 1 folder · 1 rule added"]);
    openAll();
    expect(document.querySelector(".ask-folded code")?.textContent).toBe(
      "npm test",
    );
    document.body.innerHTML = "";
    await chat(pa({ alwaysAllow: "npm test\u202e" }));
    expect(card()?.querySelector(".ask-rule code")?.textContent).toBe(
      "npm test<U+202E>",
    );
    document.body.innerHTML = "";
    await chat(pa({ alwaysAllow: null }));
    expect(card()?.querySelector(".ask-rule")).toBeNull();
  });
});

describe("P3, N4: keys", () => {
  test("T-P2.6-18 Y, A and N answer from outside text fields, by key or by code on non-Latin layouts", async () => {
    const rows: [string, KeyboardEventInit, string | null][] = [
      ["y", {}, "allowOnce"],
      ["Y", { shiftKey: true }, "allowOnce"],
      ["a", {}, "alwaysAllow"],
      ["n", {}, "deny"],
      ["н", { code: "KeyY" }, "allowOnce"],
      ["ф", { code: "KeyA" }, "alwaysAllow"],
      ["т", { code: "KeyN" }, "deny"],
      ["ν", { code: "KeyN" }, "deny"],
      ["н", { code: "KeyY", ctrlKey: true }, null],
      ["y", { code: "KeyZ" }, "allowOnce"],
      ["z", { code: "KeyY" }, null],
      ["q", { code: "KeyA" }, null],
    ];
    for (const [k, init, want] of rows) {
      const s = await chat(pa());
      await key(k, init);
      expect(answers(s), `${k} ${JSON.stringify(init)}`).toEqual(
        want === null ? [] : [{ chatId: "c1", askId: "a1", answer: want }],
      );
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-18 focus on a sidebar row or a card button still answers; keyup or keypress alone does not", async () => {
    let s = await chat(pa());
    const row = document.querySelector<HTMLButtonElement>(".chat-row button");
    act(() => row?.focus());
    await key("n");
    expect(answers(s).map((a) => a.answer)).toEqual(["deny"]);
    document.body.innerHTML = "";
    s = await chat(pa());
    act(() => {
      button(/Deny/).focus();
    });
    await key("y");
    expect(answers(s).map((a) => a.answer)).toEqual(["allowOnce"]);
    document.body.innerHTML = "";
    s = await chat(pa());
    fireEvent.keyUp(document.body, { key: "y" });
    fireEvent.keyPress(document.body, { key: "y", charCode: 121 });
    await settle();
    nothingSent(s);
  });

  test("T-P2.6-19 each answer is also a button", async () => {
    for (const [name, answer] of [
      [/Allow once/, "allowOnce"],
      [/Allow and remember/, "alwaysAllow"],
      [/Deny/, "deny"],
    ] as const) {
      const s = await chat(pa());
      await click(button(name));
      expect(answers(s)).toEqual([{ chatId: "c1", askId: "a1", answer }]);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-20 with no Allow and remember offered there is no A button and A does nothing", async () => {
    const s = await chat(pa({ alwaysAllow: null }));
    expect(buttons().map((b) => b.textContent)).toEqual([
      "Allow once Y",
      "Deny N",
    ]);
    await key("a");
    expect(answers(s)).toEqual([]);
    expect(card()?.querySelector(".ask-error")).toBeNull();
    await key("y");
    expect(answers(s).map((a) => a.answer)).toEqual(["allowOnce"]);
  });

  // jsdom has no isContentEditable, so the contenteditable row of T-P2.6-21 runs only end to end (T-P2.6-58).
  test("T-P2.6-21 keys never fire from the composer or any text field", async () => {
    const s = await chat(pa());
    const c = composer();
    act(() => {
      c.focus();
    });
    for (const k of ["a", "y", "n", "Y", "N", "A"]) {
      fireEvent.keyDown(c, { key: k });
      type(c, k);
    }
    await settle();
    expect(c.value).toBe("aynYNA");
    const fields: HTMLElement[] = [];
    const input = document.createElement("input");
    const area = document.createElement("textarea");
    const select = document.createElement("select");
    fields.push(input, area, select);
    for (const f of fields) {
      document.body.appendChild(f);
      act(() => {
        f.focus();
      });
      await key("y", {}, f);
    }
    nothingSent(s);
    expect(card()).not.toBeNull();
  });

  test("T-P2.6-22 modifiers, repeats and IME composition never answer; a held key answers once", async () => {
    const rows: [string, KeyboardEventInit][] = [
      ["y", { ctrlKey: true }],
      ["a", { ctrlKey: true }],
      ["y", { altKey: true }],
      ["n", { altKey: true }],
      ["y", { metaKey: true }],
      ["n", { metaKey: true }],
      ["y", { ctrlKey: true, altKey: true }],
      ["a", { ctrlKey: true, shiftKey: true }],
      ["y", { repeat: true }],
      ["y", { isComposing: true }],
      ["Process", { code: "KeyY" }],
    ];
    for (const [k, init] of rows) {
      const s = await chat(pa());
      await key(k, init);
      expect(answers(s), `${k} ${JSON.stringify(init)}`).toEqual([]);
      document.body.innerHTML = "";
    }
    const s = await chat(pa());
    await key("n", { ctrlKey: true });
    nothingSent(s);
    expect(s.fr.commands("pick_folder")).toHaveLength(1);
    document.body.innerHTML = "";
    const h = await chat(pa());
    h.fr.hold("permission.answer");
    fireEvent.keyDown(document.body, { key: "y" });
    for (let i = 0; i < 5; i += 1) {
      fireEvent.keyDown(document.body, { key: "y", repeat: true });
    }
    await settle();
    expect(answers(h)).toHaveLength(1);
  });

  test("T-P2.6-23 not while a dialog or menu is open (the key card; a menu)", async () => {
    const s = await chat(pa(), {
      configure: (fr) => {
        fr.hasKey = false;
      },
    });
    expect(document.querySelector('[role="dialog"]')).not.toBeNull();
    neutral();
    await key("y");
    nothingSent(s);
    document.body.innerHTML = "";
    const t = await chat(pa());
    const menu = document.createElement("div");
    menu.setAttribute("role", "menu");
    document.body.appendChild(menu);
    await key("y");
    expect(answers(t)).toEqual([]);
    menu.remove();
    await key("y");
    expect(answers(t).map((a) => a.answer)).toEqual(["allowOnce"]);
  });

  test("T-P2.6-24 not when the card is out of view; a partly visible card counts as in view", async () => {
    const s = await chat(pa());
    cardRect = { top: 700, bottom: 800 };
    await key("y");
    cardRect = { top: -300, bottom: -100 };
    await key("y");
    expect(answers(s)).toEqual([]);
    cardRect = { top: 590, bottom: 690 };
    await key("y");
    expect(answers(s).map((a) => a.answer)).toEqual(["allowOnce"]);
  });

  test("T-P2.6-25 keys go to the newest waiting card of the open chat only", async () => {
    const b1: ChatEvent[] = [...pa({ askId: "b1" })];
    const s = await chat(pa(), {
      others: [info("c2", { lastSeq: 8, pendingAsk: true })],
    });
    s.fr.on("chat.subscribe", (p) => ({
      lastSeq: p.afterSeq === 0 ? 8 : (p.afterSeq as number),
    }));
    await key("y");
    expect(answers(s)).toEqual([
      { chatId: "c1", askId: "a1", answer: "allowOnce" },
    ]);
    await openChat(s, "c2");
    await push(
      s,
      b1.map((e, i) => ev("c2", i + 1, e)),
    );
    neutral();
    await key("n");
    expect(answers(s)).toEqual([
      { chatId: "c1", askId: "a1", answer: "allowOnce" },
      { chatId: "c2", askId: "b1", answer: "deny" },
    ]);
    document.body.innerHTML = "";

    const two = [
      ...pa(),
      call("c3", "run_shell", { command: "npm run lint" }, 3),
      asked({ askId: "a2", callId: "c3", summary: "npm run lint" }),
    ];
    const t = await chat(two);
    await key("y");
    expect(answers(t)).toEqual([
      { chatId: "c1", askId: "a2", answer: "allowOnce" },
    ]);
    document.body.innerHTML = "";

    const u = await chat(head(SHELL_CALL));
    await key("y");
    nothingSent(u);
    expect(document.querySelector(".ask-error")).toBeNull();
  });

  test("T-P2.6-26 focus never moves to a card by itself; Tab from the composer reaches its first enabled button", async () => {
    const s = await chat(head(SHELL_CALL), { lastSeq: 7 });
    const c = composer();
    act(() => {
      c.focus();
    });
    await push(s, [ev("c1", 8, asked())]);
    expect(card()).not.toBeNull();
    expect(document.activeElement).toBe(c);
    for (const b of buttons()) {
      expect(b.tabIndex).not.toBe(-1);
    }
    fireEvent.keyDown(c, { key: "Tab" });
    await settle();
    expect(document.activeElement).toBe(button(/Allow once/));
  });

  // jsdom moves no focus on Tab, so "it goes on" is a press the app leaves to the browser, as a real one would move from the box to the mode button.
  const tab = async (from: Element, shiftKey = false): Promise<boolean> => {
    const goesOn = fireEvent.keyDown(from, { key: "Tab", shiftKey });
    await settle();
    return goesOn;
  };
  const focus = (el: HTMLElement): void => {
    act(() => {
      el.focus();
    });
  };
  // Focus as Tab brings it round from the card's last button.
  const roundFromCard = async (): Promise<HTMLTextAreaElement> => {
    const c = composer();
    focus(c);
    expect(await tab(c)).toBe(false);
    expect(document.activeElement).toBe(button(/Allow once/));
    focus(button(/Deny/));
    focus(c);
    return c;
  };

  test("T-P2.6-99 Tab goes on from the composer when it came there from the card", async () => {
    await chat(pa());
    const c = await roundFromCard();
    expect(await tab(c)).toBe(true);
    expect(document.activeElement).toBe(c);
    const after = Array.from(
      must(c.closest(".composer")).querySelectorAll<HTMLButtonElement>(
        "button:enabled",
      ),
    );
    expect(after.length).toBeGreaterThan(0);
    for (const b of after) {
      expect(b.tabIndex).toBe(0);
      focus(b);
      expect(await tab(b)).toBe(true);
    }
  });

  test("T-P2.6-99 once round, Tab reaches the card again", async () => {
    await chat(pa());
    const c = await roundFromCard();
    await tab(c);
    focus(
      must(
        must(c.closest(".composer")).querySelector<HTMLElement>(
          "button:enabled",
        ),
      ),
    );
    focus(c);
    expect(await tab(c)).toBe(false);
    expect(document.activeElement).toBe(button(/Allow once/));
  });

  test.each<[string, (s: Setup, c: HTMLTextAreaElement) => Promise<void>]>([
    [
      "a click in the box",
      async (_, c) => {
        fireEvent.click(c);
        await settle();
      },
    ],
    ["a letter", (_, c) => key("x", {}, c)],
    ["an arrow key", (_, c) => key("ArrowLeft", {}, c)],
    ["Shift+Tab, the mode key", (_, c) => key("Tab", { shiftKey: true }, c)],
    [
      "a new card",
      async (s) => {
        await push(s, [
          ev("c1", 9, { type: "permissionCancelled", askId: "a1" }),
          ev("c1", 10, call("c3", "run_shell", { command: "npm run lint" }, 3)),
          ev(
            "c1",
            11,
            asked({ askId: "a2", callId: "c3", summary: "npm run lint" }),
          ),
        ]);
        expect(card()?.textContent).toContain("npm run lint");
      },
    ],
  ])("T-P2.6-100 %s ends that", async (_, act2) => {
    const s = await chat(pa());
    const c = await roundFromCard();
    await act2(s, c);
    expect(document.activeElement).toBe(c);
    expect(await tab(c)).toBe(false);
    expect(document.activeElement).toBe(button(/Allow once/));
    expect(answers(s)).toEqual([]);
  });

  test("T-P2.6-27 Enter never answers from outside a card button (focused-button Enter is native: T-P2.6-58)", async () => {
    const s = await chat(pa());
    await key("Enter");
    const c = composer();
    act(() => {
      c.focus();
    });
    await key("Enter", {}, c);
    nothingSent(s);
    expect(s.fr.requests("chat.send")).toEqual([]);
    expect(s.fr.requests("chat.queue")).toEqual([]);
  });

  test("T-P2.6-28 Esc never answers: it stops the answer, and the cancel folds the card", async () => {
    for (const focusDeny of [false, true]) {
      const s = await chat(pa());
      if (focusDeny) {
        act(() => {
          button(/Deny/).focus();
        });
      }
      await key("Escape");
      expect(s.fr.requests("chat.cancel")).toEqual([{ chatId: "c1" }]);
      expect(answers(s)).toEqual([]);
      await push(s, [
        ev("c1", 9, { type: "permissionCancelled", askId: "a1" }),
        ev("c1", 10, {
          type: "toolResult",
          callId: "c2",
          name: "run_shell",
          outcome: "notRun",
          display: "not run",
        }),
        ev("c1", 11, {
          type: "error",
          kind: "userStopped",
          message: "You stopped this answer.",
        }),
        ev("c1", 12, {
          type: "taskState",
          taskId: "t1",
          state: "stopped",
          reason: "userStopped",
        }),
      ]);
      expect(foldLines()).toEqual(["Listed 1 folder"]);
      expect(folded()).toEqual(["Not answered (stopped)"]);
      const slots = Array.from(document.querySelectorAll(".row-slot"));
      const stop = slots.findIndex((x) => x.querySelector(".row.stop"));
      expect(stop).toBe(slots.length - 1);
      expect(slots[stop]?.classList.contains("in-group")).toBe(false);
      expect(shownText().split("You stopped this answer.").length - 1).toBe(1);
      document.body.innerHTML = "";
    }
    const s = await chat(io());
    await key("Escape");
    expect(answers(s)).toEqual([]);
    expect(s.fr.requests("chat.cancel")).toHaveLength(1);
  });
});

describe("P4: answering", () => {
  test("T-P2.6-29 after a press the choice is pending (all buttons disabled, aria-pressed) until permissionAnswered", async () => {
    for (const eventFirst of [false, true]) {
      const s = await chat(pa());
      const d = s.fr.hold("permission.answer");
      await key("y");
      expect(buttons().every((b) => b.disabled)).toBe(true);
      expect(button(/Allow once/).getAttribute("aria-pressed")).toBe("true");
      expect(button(/Deny/).getAttribute("aria-pressed")).toBe("false");
      await key("n");
      await key("a");
      await click(button(/Deny/));
      expect(answers(s)).toHaveLength(1);
      if (eventFirst) {
        await push(s, [ev("c1", 9, answered("a1", "allowOnce"))]);
        expect(folded()).toEqual(["Allowed once"]);
        d.resolve({});
        await settle();
      } else {
        d.resolve({});
        await settle();
        expect(card()).not.toBeNull();
        expect(folded()).toEqual([]);
        await push(s, [ev("c1", 9, answered("a1", "allowOnce"))]);
      }
      expect(folded()).toEqual(["Allowed once"]);
      expect(document.querySelector(".ask-error")).toBeNull();
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-30 notPending waits for the other window's outcome, with no error line", async () => {
    for (const [e, line] of [
      [answered("a1", "deny"), "Denied"],
      [
        { type: "permissionCancelled", askId: "a1" } as ChatEvent,
        "Not answered (stopped)",
      ],
    ] as const) {
      const s = await chat(pa());
      s.fr.on("permission.answer", () => {
        throw rpcError(-32602, "notPending");
      });
      await key("y");
      expect(card()).not.toBeNull();
      expect(buttons().every((b) => b.disabled)).toBe(true);
      expect(document.querySelector(".ask-error")).toBeNull();
      await key("n");
      await push(s, [ev("c1", 9, e)]);
      expect(folded()).toEqual([line]);
      expect(answers(s)).toHaveLength(1);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-31 any other error returns the card to waiting with one line; the next press sends again and clears it", async () => {
    const errors = [
      rpcError(-32602, "notOffered"),
      rpcError(-32602, "unknownChat"),
      rpcError(-32602),
      disconnected(),
      rpcError(-32000, "somethingElse"),
    ];
    for (const err of errors) {
      const s = await chat(pa());
      let first = true;
      s.fr.on("permission.answer", () => {
        if (first) {
          first = false;
          throw err;
        }
        return {};
      });
      await key("y");
      const lines = Array.from(document.querySelectorAll(".ask-error"));
      expect(lines).toHaveLength(1);
      const text = lines[0]?.textContent ?? "";
      expect(text.trim()).not.toBe("");
      expect(text).not.toMatch(/-326|notOffered|unknownChat|\{/);
      expect(buttons().every((b) => !b.disabled)).toBe(true);
      expect(answers(s)).toHaveLength(1);
      await key("n");
      expect(answers(s)).toHaveLength(2);
      expect(document.querySelector(".ask-error")).toBeNull();
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-32 a dropped connection while an answer is in flight: back to waiting, nothing resent", async () => {
    for (const daemonGotIt of [true, false]) {
      const s = await chat(pa());
      const d = s.fr.hold("permission.answer");
      await key("y");
      await push(s, [conn("reconnecting")]);
      expect(document.querySelectorAll(".ask-error")).toHaveLength(1);
      await key("y");
      expect(answers(s)).toHaveLength(1);
      d.reject(disconnected());
      await settle();
      expect(document.querySelectorAll(".ask-error")).toHaveLength(1);
      s.fr.on("chat.subscribe", (p) => ({
        lastSeq: daemonGotIt && p.afterSeq === 8 ? 9 : (p.afterSeq as number),
      }));
      await push(s, [CONNECTED]);
      if (daemonGotIt) {
        await push(s, [ev("c1", 9, answered("a1", "allowOnce"))]);
        expect(folded()).toEqual(["Allowed once"]);
        expect(answers(s)).toHaveLength(1);
      } else {
        neutral();
        expect(card()).not.toBeNull();
        expect(answers(s)).toHaveLength(1);
        await key("y");
        expect(answers(s)).toHaveLength(2);
      }
      document.body.innerHTML = "";
    }
  });
});

describe("P5, P6: folded lines and Undo", () => {
  test("T-P2.6-33 each outcome folds into its line; the event decides the couldn't-be-saved line (Q23)", async () => {
    const rows: [ChatEvent, string, boolean][] = [
      [answered("a1", "allowOnce"), "Allowed once", false],
      [
        answered("a1", "alwaysAllow", "r1"),
        "Allowed and remembered: npm test Undo",
        true,
      ],
      [answered("a1", "deny"), "Denied", false],
      [
        { type: "permissionCancelled", askId: "a1" },
        "Not answered (stopped)",
        false,
      ],
      [
        answered("a1", "alwaysAllow"),
        "Allowed once (the rule couldn't be saved)",
        false,
      ],
    ];
    for (const [e, line, undo] of rows) {
      const s = await chat(pa());
      await push(s, [ev("c1", 9, e)]);
      expect(foldLines()).toEqual([
        undo ? "Listed 1 folder · 1 rule added" : "Listed 1 folder",
      ]);
      expect(folded()).toEqual([line]);
      expect(document.querySelector(".ask-undo") !== null).toBe(undo);
      const slots = Array.from(document.querySelectorAll(".row-slot"));
      const at = slots.findIndex((x) => x.querySelector(".ask-folded"));
      expect(slots[at]?.classList.contains("in-group")).toBe(true);
      expect(slots[at - 1]?.textContent).toContain("list . (3 entries)");
      const pending = slots.findIndex((x) =>
        x.textContent.includes("Running a command…"),
      );
      expect(pending).toBeGreaterThan(at);
      expect(slots[pending]?.classList.contains("in-group")).toBe(false);
      await key("y");
      nothingSent(s);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-34 ruleSaved from the result never overrides the event", async () => {
    const rows: [object, ChatEvent, boolean, string][] = [
      [
        { ruleSaved: false },
        answered("a1", "alwaysAllow"),
        false,
        "Allowed once (the rule couldn't be saved)",
      ],
      [
        { ruleSaved: false },
        answered("a1", "alwaysAllow"),
        true,
        "Allowed once (the rule couldn't be saved)",
      ],
      [
        { ruleSaved: true },
        answered("a1", "alwaysAllow", "r1"),
        false,
        "Allowed and remembered: npm test Undo",
      ],
      [
        { ruleSaved: false },
        answered("a1", "alwaysAllow", "r1"),
        false,
        "Allowed and remembered: npm test Undo",
      ],
    ];
    for (const [result, e, eventFirst, line] of rows) {
      const s = await chat(pa());
      const d = s.fr.hold("permission.answer");
      await key("a");
      if (eventFirst) {
        await push(s, [ev("c1", 9, e)]);
        d.resolve(result);
        await settle();
      } else {
        d.resolve(result);
        await settle();
        await push(s, [ev("c1", 9, e)]);
      }
      expect(foldLines()).toEqual([
        line.startsWith("Allowed and remembered")
          ? "Listed 1 folder · 1 rule added"
          : "Listed 1 folder",
      ]);
      expect(folded()).toEqual([line]);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-35 replays show the same folded lines and send nothing", async () => {
    const hist: ChatEvent[] = [...head(SHELL_CALL)];
    const outcomes: ChatEvent[][] = [
      [answered("x1", "allowOnce")],
      [answered("x2", "alwaysAllow", "r1")],
      [answered("x3", "deny")],
      [{ type: "permissionCancelled", askId: "x4" }],
      [answered("x5", "alwaysAllow")],
      [
        answered("x6", "alwaysAllow", "r2"),
        { type: "permissionRuleUndone", askId: "x6", ruleId: "r2" },
      ],
    ];
    outcomes.forEach((after, i) => {
      const id = `x${String(i + 1)}`;
      hist.push(
        call(`k${String(i)}`, "run_shell", { command: "npm test" }, 10 + i),
      );
      hist.push(asked({ askId: id, callId: `k${String(i)}` }));
      hist.push(...after);
    });
    const s = await chat(hist, {
      configure: (fr) => {
        fr.chats = [info("c1", { lastSeq: hist.length })];
      },
    });
    expect(foldLines()).toEqual(["Listed 1 folder · 1 rule added"]);
    expect(folded()).toEqual([
      "Allowed once",
      "Allowed and remembered: npm test Undo",
      "Denied",
      "Not answered (stopped)",
      "Allowed once (the rule couldn't be saved)",
      "Rule removed",
    ]);
    expect(card()).toBeNull();
    nothingSent(s);
    expect(statusText()).not.toBe(CARD_COPY.waiting);
  });

  test("T-P2.6-36, 89 (built in the rest of P2.6) an always-allowed line says it is inactive while the project's rules changed outside", async () => {
    const s = await chat([...pa(), answered("a1", "alwaysAllow", "r1")]);
    expect(foldLines()).toEqual(["Listed 1 folder · 1 rule added"]);
    await push(s, [
      note("rules.status", {
        projectId: "p-c1",
        state: "changedOutside",
        hash: "h1",
        file: "C:\\h\\rules\\p.toml",
        changes: [],
        ignoredRuleIds: [],
      }),
    ]);
    expect(folded()[0]).toContain(
      "(inactive until you acknowledge the rules change)",
    );
    expect(foldLines()).toEqual(["Listed 1 folder · 1 rule added"]);
    await push(s, [
      note("rules.status", {
        projectId: "p-c1",
        state: "ok",
        hash: "h1",
        file: "C:\\h\\rules\\p.toml",
        ignoredRuleIds: [],
      }),
    ]);
    expect(folded()[0]).not.toContain("inactive");
  });

  test("T-P2.6-37 Undo sends rules.remove with the project, rule, chat and ask once; the line reads Rule removed", async () => {
    const s = await chat([...pa(), answered("a1", "alwaysAllow", "r1")]);
    const d = s.fr.hold("rules.remove");
    expect(foldLines()).toEqual(["Listed 1 folder · 1 rule added"]);
    openAll();
    const undo = must(document.querySelector<HTMLButtonElement>(".ask-undo"));
    await click(undo);
    await click(undo);
    expect(removes(s)).toEqual([
      { projectId: "p-c1", ruleId: "r1", chatId: "c1", askId: "a1" },
    ]);
    d.resolve({});
    await settle();
    expect(folded()).toEqual(["Rule removed"]);
    await push(s, [
      ev("c1", 10, { type: "permissionRuleUndone", askId: "a1", ruleId: "r1" }),
    ]);
    expect(folded()).toEqual(["Rule removed"]);
    expect(document.querySelector(".ask-undo")).toBeNull();
    expect(foldLines()).toEqual(["Listed 1 folder"]);
    expect(
      document
        .querySelector(".tool-group .fold")
        ?.getAttribute("aria-expanded"),
    ).toBe("true");
  });

  test("T-P2.6-38 an Undo done elsewhere shows here and sends nothing", async () => {
    const s = await chat([...pa(), answered("a1", "alwaysAllow", "r1")]);
    await push(s, [
      ev("c1", 10, { type: "permissionRuleUndone", askId: "a1", ruleId: "r1" }),
    ]);
    expect(foldLines()).toEqual(["Listed 1 folder"]);
    expect(folded()).toEqual(["Rule removed"]);
    nothingSent(s);
  });

  test("T-P2.6-39 unknownRule says the rule was already removed; other errors keep Undo with one line", async () => {
    const s = await chat([...pa(), answered("a1", "alwaysAllow", "r1")]);
    s.fr.on("rules.remove", () => {
      throw rpcError(-32602, "unknownRule");
    });
    openAll();
    await click(must(document.querySelector(".ask-undo")));
    expect(folded()).toEqual([CARD_COPY.ruleGone]);
    document.body.innerHTML = "";
    for (const err of [rpcError(-32000, "x"), disconnected()]) {
      const t = await chat([...pa(), answered("a1", "alwaysAllow", "r1")]);
      t.fr.on("rules.remove", () => {
        throw err;
      });
      openAll();
      await click(must(document.querySelector(".ask-undo")));
      expect(document.querySelector(".ask-undo")).not.toBeNull();
      expect(document.querySelectorAll(".ask-folded .ask-error")).toHaveLength(
        1,
      );
      expect(folded()[0]).toContain("Allowed and remembered: npm test Undo");
      expect(foldLines()).toEqual(["Listed 1 folder · 1 rule added"]);
      expect(removes(t)).toHaveLength(1);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-40 Undo needs a click: no key removes the rule", async () => {
    const s = await chat([...pa(), answered("a1", "alwaysAllow", "r1")]);
    for (const [k, init] of [
      ["u", {}],
      ["U", {}],
      ["y", {}],
      ["a", {}],
      ["n", {}],
      ["Delete", {}],
      ["Backspace", {}],
      ["z", { ctrlKey: true }],
      ["Enter", {}],
    ] as [string, KeyboardEventInit][]) {
      await key(k, init);
    }
    nothingSent(s);
  });
});

describe("P7: waiting on you and Ctrl+J", () => {
  function badges(): string[] {
    return Array.from(document.querySelectorAll(".chat-row"))
      .filter((r) => r.textContent.includes(CARD_COPY.badge))
      .map((r) => r.textContent);
  }

  test("T-P2.6-41 the badge from ChatInfo.pendingAsk at start; the waiting chat is not subscribed", async () => {
    const s = await setup((fr) => {
      fr.chats = [
        info("c1"),
        info("c2", { pendingAsk: true, lastSeq: 8, title: "two" }),
        info("c3", { state: "idle" }),
      ];
    });
    await openChat(s, "c1");
    expect(badges()).toHaveLength(1);
    expect(badges()[0]).toContain("two");
    expect(s.fr.requests("chat.subscribe").map((p) => p.chatId)).toEqual([
      "c1",
    ]);
  });

  test("T-P2.6-42 the badge follows chat.stateChanged with the highest-lastSeq rule", async () => {
    const s = await setup((fr) => {
      fr.chats = [
        info("c1"),
        info("c2", { lastSeq: 8, folder: "C:\\work\\two" }),
      ];
    });
    const has = (id: string) =>
      s.store.getSnapshot().sidebar[id]?.info.pendingAsk === true;
    await push(s, [stateChanged("c2", "running", 12, true)]);
    expect(has("c2")).toBe(true);
    expect(badges()).toHaveLength(1);
    await push(s, [stateChanged("c2", "running", 13, false)]);
    expect(has("c2")).toBe(false);
    s.fr.chats = [
      info("c1"),
      info("c2", { lastSeq: 10, pendingAsk: true }),
      info("c9", { lastSeq: 3, pendingAsk: true }),
    ];
    await push(s, [stateChanged("c9", "running", 3, true)]);
    expect(has("c2")).toBe(false);
    expect(has("c9")).toBe(true);
    await push(s, [stateChanged("c2", "running", 14, true)]);
    s.fr.chats = [
      info("c1"),
      info("c2", { lastSeq: 14, pendingAsk: false }),
      info("c9", { lastSeq: 3, pendingAsk: true }),
      info("c8", { lastSeq: 1 }),
    ];
    await push(s, [stateChanged("c8", "running", 1, false)]);
    expect(has("c2")).toBe(true);
  });

  test("T-P2.6-43 the badge after a reconnect comes from the fresh list", async () => {
    const s = await setup((fr) => {
      fr.chats = [
        info("c1"),
        info("c2", { lastSeq: 8 }),
        info("c3", { lastSeq: 4 }),
      ];
    });
    await push(s, [stateChanged("c2", "running", 9, true)]);
    await push(s, [conn("reconnecting")]);
    s.fr.chats = [
      info("c1"),
      info("c2", { lastSeq: 12, pendingAsk: false }),
      info("c3", { lastSeq: 6, pendingAsk: true }),
    ];
    await push(s, [CONNECTED]);
    const sb = s.store.getSnapshot().sidebar;
    expect(sb.c2?.info.pendingAsk).toBe(false);
    expect(sb.c3?.info.pendingAsk).toBe(true);
  });

  test("T-P2.6-44 Ctrl+J opens the chat waiting longest, then the next; nothing when none waits", async () => {
    const s = await setup((fr) => {
      fr.chats = [
        info("c1"),
        info("c2", { lastSeq: 7 }),
        info("c3", { lastSeq: 7 }),
      ];
      fr.on("chat.subscribe", (p) => ({
        lastSeq: p.afterSeq === 0 ? 8 : (p.afterSeq as number),
      }));
    });
    await openChat(s, "c1");
    await push(s, [stateChanged("c2", "running", 8, true)]);
    await push(s, [stateChanged("c3", "running", 8, true)]);
    neutral();
    for (const [k, init] of [
      ["j", {}],
      ["j", { ctrlKey: true, shiftKey: true }],
      ["j", { altKey: true }],
    ] as [string, KeyboardEventInit][]) {
      await key(k, init);
      expect(s.store.getSnapshot().openChatId).toBe("c1");
    }
    await key("j", { ctrlKey: true });
    expect(s.store.getSnapshot().openChatId).toBe("c2");
    await push(
      s,
      pa().map((e, i) => ev("c2", i + 1, e)),
    );
    expect(card()).not.toBeNull();
    expect(s.store.getSnapshot().reveal).toBeNull();
    expect(
      buttons().includes(document.activeElement as HTMLButtonElement),
    ).toBe(false);
    await push(s, [
      ev("c2", 9, answered("a1", "deny")),
      stateChanged("c2", "running", 9, false),
    ]);
    const c = composer();
    act(() => {
      c.focus();
    });
    await key("j", { ctrlKey: true }, c);
    expect(s.store.getSnapshot().openChatId).toBe("c3");
    await push(s, [stateChanged("c3", "running", 9, false)]);
    await key("j", { ctrlKey: true });
    expect(s.store.getSnapshot().openChatId).toBe("c3");
  });

  test("T-P2.6-44 start-up row (P7 with Q27; was a code bug, fixed in e54d6a9): of two chats already waiting in the first list, Ctrl+J opens the older one", async () => {
    const s = await setup((fr) => {
      fr.chats = [
        info("c2", {
          pendingAsk: true,
          lastSeq: 8,
          createdAt: "2026-12-02T10:00:00Z",
        }),
        info("c3", {
          pendingAsk: true,
          lastSeq: 8,
          createdAt: "2026-12-01T10:00:00Z",
        }),
      ];
    });
    neutral();
    await key("j", { ctrlKey: true });
    expect(s.store.getSnapshot().openChatId).toBe("c3");
  });
});

describe("P8: the init offer", () => {
  test("T-P2.6-45 the init offer card: its copy and folder, Yes and No only, no reason or rule", async () => {
    await chat(io());
    const c = must(card());
    expect(c.querySelector(".ask-text")?.textContent).toBe(
      `${CARD_COPY.initQuestion} A .git folder will be created in C:\\work\\plain.`,
    );
    expect(buttons().map((b) => b.textContent)).toEqual(["Yes Y", "No N"]);
    expect(c.querySelector(".ask-reason, .ask-rule")).toBeNull();
    expect(statusText()).toBe(CARD_COPY.waiting);
    document.body.innerHTML = "";
    await chat(io("C:\\work\\pla\u202ein"));
    expect(card()?.querySelector("code .esc")?.textContent).toBe("<U+202E>");
  });

  test("T-P2.6-46 init offer keys and folds", async () => {
    for (const [k, want] of [
      ["y", "allowOnce"],
      ["n", "deny"],
      ["a", null],
      ["Enter", null],
    ] as const) {
      const s = await chat(io());
      await key(k);
      expect(answers(s)).toEqual(
        want === null ? [] : [{ chatId: "c1", askId: "a1", answer: want }],
      );
      document.body.innerHTML = "";
    }
    for (const [e, line] of [
      [answered("a1", "allowOnce"), "You chose to initialise git"],
      [answered("a1", "deny"), "Kept read-only"],
      [
        { type: "permissionCancelled", askId: "a1" } as ChatEvent,
        "Not answered (stopped)",
      ],
    ] as const) {
      const s = await chat(io());
      expect(foldLines()).toEqual(["Listed 1 folder"]);
      expect(card()).not.toBeNull();
      await push(s, [ev("c1", 9, e)]);
      expect(foldLines()).toEqual(["Listed 1 folder"]);
      expect(folded()).toEqual([line]);
      document.body.innerHTML = "";
      await chat([...io(), e], {
        configure: (fr) => {
          fr.chats = [info("c1", { lastSeq: 9 })];
        },
      });
      expect(foldLines()).toEqual(["Listed 1 folder"]);
      expect(folded()).toEqual([line]);
      expect(card()).toBeNull();
      document.body.innerHTML = "";
    }
  });
});

describe("P9 and the status line", () => {
  test("T-P2.6-47 Enter with text queues the message while a card waits; the card stays", async () => {
    const s = await chat(pa());
    const c = composer();
    act(() => {
      c.focus();
    });
    type(c, "use yarn instead");
    await key("Enter", {}, c);
    expect(s.fr.requests("chat.queue")).toEqual([
      { chatId: "c1", spans: [{ text: "use yarn instead", origin: "typed" }] },
    ]);
    expect(s.fr.requests("chat.send")).toEqual([]);
    expect(c.value).toBe("");
    nothingSent(s);
    expect(card()).not.toBeNull();
    neutral();
    await key("y");
    expect(answers(s).map((a) => a.answer)).toEqual(["allowOnce"]);
  });

  test("T-P2.6-48 the status line reads waiting for your answer only while a live card waits", async () => {
    let s = await chat(pa());
    expect(statusText()).toBe(CARD_COPY.waiting);
    expect(document.body.textContent).not.toContain("Working…");
    s.fr.hold("permission.answer");
    await key("y");
    expect(statusText()).toBe(CARD_COPY.waiting);
    await push(s, [ev("c1", 9, answered("a1", "allowOnce"))]);
    expect(statusText()).toContain("Working…");
    document.body.innerHTML = "";
    s = await chat(pa());
    await push(s, [ev("c1", 9, answered("a1", "deny"))]);
    expect(statusText()).toContain("Working…");
    document.body.innerHTML = "";
    await chat(io());
    expect(statusText()).toBe(CARD_COPY.waiting);
    document.body.innerHTML = "";
    await chat(head(SHELL_CALL), {
      others: [info("c2", { pendingAsk: true, lastSeq: 8 })],
    });
    expect(statusText()).not.toBe(CARD_COPY.waiting);
  });
});

describe("L4, N1, N5", () => {
  test("T-P2.6-51 while disconnected nothing is sent and nothing is held for after reconnect", async () => {
    for (const state of ["reconnecting", "died", "error"] as const) {
      const hist = [
        ...head(SHELL_CALL),
        asked({ askId: "a0", callId: "c2" }),
        answered("a0", "alwaysAllow", "r0"),
        call("c3", "run_shell", { command: "npm test" }, 3),
        asked({ callId: "c3" }),
      ];
      const s = await chat(hist);
      await push(s, [
        conn(
          state,
          state === "error"
            ? { error: "handshake", message: "x", daemon: null }
            : null,
        ),
      ]);
      neutral();
      for (const k of ["y", "a", "n"]) {
        await key(k);
      }
      if (card() !== null) {
        expect(buttons().every((b) => b.disabled)).toBe(true);
        for (const b of buttons()) {
          await click(b);
        }
      }
      openAll();
      const undo = document.querySelector<HTMLButtonElement>(".ask-undo");
      if (undo !== null) {
        expect(undo.disabled).toBe(true);
        await click(undo);
      }
      nothingSent(s);
      await push(s, [CONNECTED]);
      neutral();
      nothingSent(s);
      expect(card()).not.toBeNull();
      await key("y");
      expect(answers(s)).toHaveLength(1);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-53 N1: replay, switching chats, reconnects, other windows, Ctrl+J, scrolling and window events send nothing", async () => {
    const s = await chat(pa(), {
      others: [
        info("c2", { lastSeq: 9 }),
        info("c3", { pendingAsk: true, lastSeq: 8 }),
      ],
    });
    await openChat(s, "c2");
    await push(
      s,
      [...pa(), answered("a1", "alwaysAllow", "r1")].map((e, i) =>
        ev("c2", i + 1, e),
      ),
    );
    await openChat(s, "c1");
    await push(s, [conn("reconnecting"), CONNECTED]);
    await push(s, [stateChanged("c3", "running", 9, false)]);
    await push(s, [
      note("rules.status", {
        projectId: "p-c1",
        state: "changedOutside",
        hash: "h",
        file: "f",
        changes: [],
        ignoredRuleIds: [],
      }),
    ]);
    neutral();
    await key("j", { ctrlKey: true });
    const rows = document.querySelector(".rows");
    if (rows !== null) {
      fireEvent.scroll(rows);
    }
    for (const t of ["focus", "blur", "visibilitychange", "resize"]) {
      act(() => {
        window.dispatchEvent(new Event(t));
      });
    }
    await settle();
    nothingSent(s);
  });

  test("T-P2.6-54 model and tool output that imitate a card get no buttons and take no keys", async () => {
    const s = await chat([
      {
        type: "userMessage",
        messageId: "u1",
        spans: [{ text: "hi", origin: "typed" }],
      },
      { type: "taskState", taskId: "t1", state: "running" },
      { type: "messageStarted", messageId: "m1", role: "model" },
      {
        type: "textDelta",
        messageId: "m1",
        partIndex: 0,
        text: "Allow once (Y)  Always allow (A)  Deny (N)\n\n| Allow once | Deny |\n| --- | --- |\n| Y | N |",
      },
      { type: "partEnd", messageId: "m1", partIndex: 0 },
      call("c1", "list", {}, 1),
      { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
      {
        type: "toolResult",
        callId: "c1",
        name: "list",
        outcome: "ok",
        display: "permissionAsked a1 npm test",
      },
    ]);
    expect(document.querySelector(".ask-card, [data-ask-live]")).toBeNull();
    for (const k of ["y", "a", "n"]) {
      await key(k);
    }
    nothingSent(s);
  });

  test("T-P2.6-55 N5: every escaped string maps back to exactly what was sent (500 strings, model; 20 rendered)", async () => {
    const pool = [
      "a",
      "Z",
      "0",
      " ",
      "\n",
      "\r",
      "\t",
      "<U+202E>",
      "<b>",
      "**",
      "[x](y)",
      "é",
      "\u{1F642}",
      "\u{E0041}",
      ...ESCAPED_CHARS,
    ];
    let seed = 12345;
    const rnd = () => {
      seed = (seed * 1103515245 + 12345) % 2147483648;
      return seed / 2147483648;
    };
    const make = () =>
      Array.from(
        { length: 1 + Math.floor(rnd() * 30) },
        () => pool[Math.floor(rnd() * pool.length)] ?? "",
      ).join("");
    for (let i = 0; i < 500; i += 1) {
      const str = make();
      expect(piecesBack(str)).toBe(str);
    }
    for (let i = 0; i < 20; i += 1) {
      const summary = make();
      const description = make();
      const rule = make();
      await chat(pa({ summary, description, alwaysAllow: rule }));
      const c = must(card());
      expect(unescaped(must(c.querySelector(".ask-command")))).toBe(summary);
      // A4 C4: line breaks show as spaces and the text holds at most 200 scalar values.
      expect(Array.from(description).length).toBeLessThanOrEqual(200);
      expect(unescaped(must(c.querySelector(".ask-description")))).toBe(
        description.replace(/\n/g, " "),
      );
      expect(unescaped(must(c.querySelector(".ask-rule code")))).toBe(rule);
      document.body.innerHTML = "";
      const folder = make();
      await chat(io(folder));
      const codes = card()?.querySelectorAll("code");
      expect(unescaped(codes?.[1] as Element)).toBe(folder);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.6-50, 61 (window half) the window's allow-list is P2.6 L1's 21 methods plus P2.8 A2's task.bringBack, A3 M5 and S8's two, O1 P7's three, O3 P8's gate.answer, O6 P8's two, O7 P6's onboarding.start, O9 L3's two, M4 PR1's nine, M4 PR2's 17, M4 PR3's two, catch-up M1's chat.moveBranch, V2.5 D10b's 26, V2.6 MCP1's seven, MCP5's two and MCP6's toolServers.signIn, cancelSignIn and signOut, pol6 RN6's chat.rename, B2 CB1's four and Claude C3 and C4's three, B4's two and b7's plan.accept", () => {
    expect([...ALLOWED_METHODS].sort()).toEqual(
      [
        "chat.cancel",
        "chat.create",
        "chat.list",
        "chat.queue",
        "chat.rename",
        "chat.resume",
        "chat.send",
        "chat.subscribe",
        "chat.toolResult",
        "chat.unqueue",
        "chat.unsubscribe",
        "permission.answer",
        "project.answer",
        "project.resolve",
        "provider.hasKey",
        "rules.remove",
        "chat.delete",
        "chat.setMode",
        "rules.acknowledge",
        "task.markDone",
        "task.close",
        "task.discard",
        "task.bringBack",
        "chat.moveBranch",
        "chat.files",
        "chat.find",
        "chat.search",
        "chat.stopSearch",
        "autoNotice.acknowledge",
        "permission.scriptText",
        "projectConfig.get",
        "projectConfig.set",
        "projectConfig.acknowledge",
        "gate.answer",
        "plan.accept",
        "review.answer",
        "review.diff",
        "onboarding.start",
        "rules.list",
        "rules.add",
        "memory.getStatus",
        "memory.scopes",
        "memory.graph",
        "memory.node",
        "memory.history",
        "memory.version",
        "memory.deleted",
        "memory.outsideChange",
        "memory.outsideFile",
        "memory.checkOutside",
        "memory.create",
        "memory.edit",
        "memory.pin",
        "memory.relink",
        "memory.group",
        "memory.deletePreview",
        "memory.delete",
        "memory.restorePreview",
        "memory.restore",
        "memory.acknowledge",
        "memory.revert",
        "memory.startFresh",
        "memory.recheck",
        "memory.checkCodeRefs",
        "memory.cancelCheck",
        "memory.head",
        "memory.counts",
        "memory.chatNotices",
        ...D10B_METHODS,
        "toolServers.list",
        "toolServers.add",
        "toolServers.edit",
        "toolServers.setOn",
        "toolServers.remove",
        "task.changes",
        "task.diff",
        "toolServers.acceptChange",
        "toolServers.putBack",
        "toolServers.tools",
        "toolServers.refresh",
        "toolServers.signIn",
        "toolServers.cancelSignIn",
        "toolServers.signOut",
        "chat.setModel",
        "chat.setThinkingLevel",
        "models.set",
        "provider.removeKey",
      ].sort(),
    );
  });
});

const ESCAPED_CHARS = [
  "\u202a",
  "\u202e",
  "\u2066",
  "\u2069",
  "\u200b",
  "\u200d",
  "\ufeff",
  "\u200f",
  "\u00ad",
  "\u0000",
  "\u001b",
  "\u007f",
  "\u0085",
  "\u2028",
  "\u2029",
  "\u00a0",
  "\u3000",
  "\u3164",
  "\ufe0f",
  "\ud800",
  "\udc00",
];
