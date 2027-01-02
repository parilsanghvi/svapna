// @vitest-environment jsdom
// B2 PA9: the message box's slash commands (b2-finding-things-tests.md T-B2-17 to 19, 21, 22); /remember and /dream now are in d10b-commands.test.tsx (T-B2-23).
import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import { V, click, modes, must, notice, paa, useA4Env } from "./a4-fixtures";
import {
  TASK,
  after,
  button,
  chatOf,
  focusBox,
  named,
  out,
  pickMode,
  press,
  sentSince,
  useScrolls,
  withTask,
  win,
} from "./b2-fixtures";
import {
  type Setup,
  backspace,
  composer,
  conn,
  paste,
  queueChanged,
  select,
  sentMessage,
  spans,
  type,
} from "./harness";
import { said } from "./ui2-fixtures";

useA4Env();
useScrolls();

type Part = readonly ["T" | "P", string];
const LONG = Array.from({ length: 12 }, (_, i) => `line ${String(i)}`).join(
  "\n",
);

function write(...parts: Part[]): void {
  focusBox();
  for (const [how, words] of parts) {
    if (how === "T") {
      type(composer(), words);
    } else {
      paste(composer(), words);
    }
  }
}
async function command(words: string): Promise<void> {
  write(["T", words]);
  await press("Enter");
}
const list = (): string[] =>
  Array.from(document.querySelectorAll(".dream-command .mono")).map(
    (el) => el.textContent,
  );
async function pick(name: string): Promise<void> {
  write(["T", "/"]);
  for (let i = 0; i <= list().indexOf(name); i += 1) {
    await press("ArrowDown");
  }
  await press("Enter");
  expect(composer().value).toBe(name);
}
const line = (): string =>
  document.querySelector(".dream-boxerr")?.textContent ?? "";
const spoken = (): string =>
  Array.from(document.querySelectorAll("[aria-live]"))
    .map((el) => el.textContent)
    .join(" ");
const messages = (s: Setup): number =>
  s.fr.requests("chat.send").length + s.fr.requests("chat.queue").length;

describe("T-B2-17 commands that work (PA9, PA3)", () => {
  const two =
    (patch: Partial<ChatInfo> = {}) =>
    (): Promise<Setup> =>
      withTask(patch, [chatOf("c2", 3)]);
  const CASES: [string, () => Promise<Setup>, () => Promise<void>][] = [
    ["/new", two(), () => click(button(".new-chat"))],
    ["/done", two(), () => click(named("Mark done"))],
    ["/memory", two(), () => click(button(".memory-open"))],
    ["/settings", two(), () => click(button(".group-settings"))],
    ["/ask", two({ mode: "acceptEdits" }), () => pickMode("Ask")],
    ["/accept-edits", two(), () => pickMode("Accept edits")],
    ["/auto", two(), () => pickMode("Auto")],
    ["/auto", two({ autoNoticeVersion: V }), () => pickMode("Auto")],
  ];

  test.each(CASES)(
    "%s, typed and picked, is its button",
    async (name, make, byButton) => {
      const theirs = await after(make, byButton);
      expect(await after(make, () => command(name))).toEqual(theirs);
      const picked = await after(make, async () => {
        await pick(name);
        await press("Enter");
      });
      expect(picked).toEqual(theirs);
      expect(theirs.sent.map((c) => c.method)).not.toContain("chat.send");
    },
  );

  test("/log", async () => {
    const s = await withTask();
    await command("/log");
    expect(s.fr.commands("open_diagnostics_log")).toHaveLength(1);
    expect(composer().value).toBe("");
    expect(messages(s)).toBe(0);
  });

  test("picking keeps the letters pasted for all else", async () => {
    const s = await withTask();
    await pick("/done");
    expect(s.store.draft("c1").spans()).toEqual(
      spans(["/", "typed"], ["done", "pasted"]),
    );
  });

  test("Up brings back the last message, not the command", async () => {
    const s = await withTask();
    await command("/log");
    await press("ArrowUp");
    expect(composer().value).toBe("do it");
    expect(messages(s)).toBe(0);
  });

  test("Esc at Auto's notice leaves the mode, and the command is gone", async () => {
    const s = await withTask();
    await command("/auto");
    expect(notice()).not.toBeNull();
    await press("Escape");
    expect(modes(s.fr)).toEqual([]);
    expect(composer().value).toBe("");
  });
});

describe("T-B2-18 the list of commands (PA9, PA2)", () => {
  const sorted = (...names: string[]): string[] => names.sort();
  const EVERY = [
    "/remember",
    "/new",
    "/memory",
    "/settings",
    "/log",
    "/search",
  ];

  test.each<[string, () => Promise<Setup>, string[]]>([
    [
      "no task, in Ask",
      () => win({ chats: [chatOf("c1", 9)] }),
      ["/plan", "/accept-edits", "/auto"],
    ],
    [
      "Auto not on offer",
      () => win({ chats: [chatOf("c1", 9)], availability: "off" }),
      ["/plan", "/accept-edits"],
    ],
    [
      "an open task, in Accept edits",
      () => withTask({ mode: "acceptEdits" }),
      ["/done", "/plan", "/ask", "/auto"],
    ],
  ])("%s", async (_, make, more) => {
    await make();
    write(["T", "/"]);
    expect(sorted(...list())).toEqual(sorted(...EVERY, ...more));
    for (const row of document.querySelectorAll(
      ".dream-command .memory-note",
    )) {
      expect(row.textContent).toMatch(/\S/);
    }
  });

  test("letters narrow it, Enter fills, Esc closes only the list", async () => {
    const s = await withTask();
    write(["T", "/s"]);
    expect(list()).toEqual(["/settings", "/search"]);
    await press("Escape");
    expect(list()).toEqual([]);
    expect(composer().value).toBe("/s");
    await press("Enter");
    expect(sentMessage(s.fr)).toEqual(spans(["/s", "typed"]));
  });

  test("a pasted slash opens nothing", async () => {
    await withTask();
    write(["P", "/"]);
    expect(list()).toEqual([]);
  });
});

describe("T-B2-19 what is a command and what is text (PA9)", () => {
  test.each(["/done ", "/done   ", "/done\n", "/done \n "])(
    "%j is the command",
    async (words) => {
      const s = await withTask();
      await command(words);
      expect(s.fr.requests("task.markDone")).toHaveLength(1);
      expect(messages(s)).toBe(0);
    },
  );

  const TEXT: Part[][] = [
    [["T", "/done now"]],
    [["T", "please /done"]],
    [["T", "/Done"]],
    [["T", " /done"]],
    [["T", "\n/done"]],
    [["T", "/serach x"]],
    [["T", "/discard"]],
    [["T", "/auto/"]],
    [["P", "/done"]],
    [["P", "/auto"]],
    [["P", "/accept-edits"]],
    [["P", "/log"]],
    [
      ["T", "/do"],
      ["P", "ne"],
    ],
    [
      ["P", "/"],
      ["T", "done"],
    ],
    [
      ["T", "/auto"],
      ["P", " "],
    ],
    [
      ["T", "/done "],
      ["P", LONG],
    ],
  ];
  test.each(TEXT.map((parts) => [parts]))(
    "%j goes out as written",
    async (parts) => {
      const s = await withTask({ autoNoticeVersion: V });
      write(...parts);
      const from = out(s).length;
      const kept = s.store.draft("c1").spans();
      await press("Enter");
      expect(sentSince(s, from)).toEqual(["chat.send"]);
      expect(sentMessage(s.fr)).toEqual(kept);
      expect(kept.map((p) => p.text).join("")).toBe(
        parts.map(([, t]) => t).join(""),
      );
      expect(notice()).toBeNull();
    },
  );

  test.each(["typed", "pasted"] as const)(
    "a %s /auto that Up brought back",
    async (origin) => {
      const s = await win({
        chats: [chatOf("c1", 9)],
        events: [said("u0", "/auto", origin), ...TASK.slice(1)],
      });
      focusBox();
      await press("ArrowUp");
      expect(composer().value).toBe("/auto");
      await press("Enter");
      expect(notice() !== null).toBe(origin === "typed");
      expect(messages(s)).toBe(origin === "typed" ? 0 : 1);
    },
  );

  test("a command picked and carried out once: the same words pasted later are text", async () => {
    const s = await withTask({ autoNoticeVersion: V });
    await pick("/auto");
    await press("Enter");
    expect(modes(s.fr)).toEqual(["auto"]);
    write(["P", "/auto"]);
    await press("Enter");
    expect(modes(s.fr)).toEqual(["auto"]);
    expect(sentMessage(s.fr)).toEqual(spans(["/auto", "pasted"]));
  });

  test("a command picked, taken out and pasted is text", async () => {
    const s = await withTask();
    await pick("/done");
    select(composer(), 0, composer().value.length);
    paste(composer(), "/done");
    await press("Enter");
    expect(s.fr.requests("task.markDone")).toEqual([]);
    expect(sentMessage(s.fr)).toEqual(spans(["/done", "pasted"]));
  });
});

describe("T-B2-21 a command that can't be carried out now (PA9)", () => {
  test.each<[string, string, () => Promise<Setup>]>([
    ["/done", "no open task", () => win({ chats: [chatOf("c1", 9)] })],
    [
      "/auto",
      "not on offer",
      () => win({ chats: [chatOf("c1", 9)], availability: "off" }),
    ],
    ["/ask", "in Ask already", () => win({ chats: [chatOf("c1", 9)] })],
  ])("%s, %s: a line says why and the text stays", async (name, _, make) => {
    const s = await make();
    const from = out(s).length;
    await command(name);
    expect(sentSince(s, from)).toEqual([]);
    expect(line()).toContain(name);
    expect(spoken()).toContain(line());
    expect(composer().value).toBe(name);
    expect(composer().selectionStart).toBe(name.length);
    expect(s.store.draft("c1").spans()).toEqual(spans([name, "typed"]));
    await press("Enter");
    expect(document.querySelectorAll(".dream-boxerr")).toHaveLength(1);
    select(composer(), 0, name.length);
    backspace(composer());
    expect(composer().value).toBe("");
    await press("Shift");
    expect(line()).toBe("");
  });

  test("not connected: a line says so and the text stays", async () => {
    const s = await withTask();
    act(() => {
      s.fr.push([conn("reconnecting")]);
    });
    const from = out(s).length;
    await command("/done");
    expect(sentSince(s, from)).toEqual([]);
    expect(composer().value).toBe("/done");
    expect(line()).not.toBe("");
  });

  test("not connected: the log needs no daemon", async () => {
    const s = await withTask();
    act(() => {
      s.fr.push([conn("reconnecting")]);
    });
    await command("/log");
    expect(s.fr.commands("open_diagnostics_log")).toHaveLength(1);
  });
});

describe("T-B2-22 commands during a run (PA9, N1)", () => {
  const running = (): Promise<Setup> =>
    win({
      chats: [chatOf("c1", 9, { state: "running", openTask: true })],
      events: TASK.slice(0, 2),
    });

  test.each([
    ["/new", "pick_folder"],
    ["/accept-edits", "chat.setMode"],
    ["/log", "open_diagnostics_log"],
  ])("%s acts at once and is never queued", async (name, call) => {
    const s = await running();
    act(() => {
      s.fr.push([
        queueChanged(
          "c1",
          [{ queueId: "q1", spans: spans(["later", "typed"]) }],
          [],
        ),
      ]);
    });
    const from = out(s).length;
    await command(name);
    expect(sentSince(s, from)).toContain(call);
    expect(messages(s)).toBe(0);
    expect(document.querySelectorAll(".queued li").length).toBeLessThanOrEqual(
      1,
    );
  });

  test("/done while the task runs is refused, as it has no button then", async () => {
    const s = await running();
    await command("/done");
    expect(line()).toContain("/done");
    expect(s.fr.requests("task.markDone")).toEqual([]);
    expect(messages(s)).toBe(0);
  });

  test("a waiting card isn't answered", async () => {
    const s = await win({
      chats: [
        chatOf("c1", 9, { state: "running", pendingAsk: true, openTask: true }),
      ],
      events: paa(),
    });
    await command("/accept-edits");
    expect(modes(s.fr)).toEqual(["acceptEdits"]);
    expect(s.fr.requests("permission.answer")).toEqual([]);
    expect(must(document.querySelector("[data-ask-live]"))).toBeTruthy();
  });
});
