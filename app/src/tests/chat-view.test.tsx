// @vitest-environment jsdom
// P1.6 chat view, event order and links (T-P1.6-02 to 09, 26, 27, 39, 40, 52, 101, 140 to 144, 176), layer 1; tool runs fold as tool-fold-tests.md "Tests to update".
import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { StopReason } from "../generated/StopReason";
import {
  type Setup,
  appTimerCount,
  chatInfo,
  ev,
  expectOnlyKnownCommands,
  foldLines,
  note,
  openChat,
  openFolds,
  push,
  raEvents,
  rowTexts,
  rpcError,
  settle,
  setup,
  stateChanged,
  type as typeText,
  useComponentEnv,
} from "./harness";

useComponentEnv();

async function withChat(
  state: "idle" | "running" = "idle",
  lastSeq = 0,
): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = [chatInfo("c1", state, lastSeq)];
  });
  await openChat(s, "c1");
  return s;
}

// The chat's working line (U6 adds a dot, seconds and "Esc to stop"; the live region may also say "Working…").
function workingLine(): Element | null {
  const line = document.querySelector(".rows .row.working");
  return line?.textContent.includes("Working…") === true ? line : null;
}

function text(
  chatId: string,
  seq: number,
  t: string,
  messageId = "m1",
): ReturnType<typeof ev> {
  return ev(chatId, seq, {
    type: "textDelta",
    messageId,
    partIndex: 0,
    text: t,
  });
}

describe("chat view (S4)", () => {
  test("T-P1.6-02 a scripted run renders as four rows, its tool calls in one closed fold", async () => {
    const s = await withChat();
    await push(s, raEvents("c1"));
    expect(rowTexts()).toEqual([
      "hi",
      "Looking.",
      "[chevron-right] Read 1 file, Listed 1 folder",
      "It says hi.",
    ]);
    await openFolds();
    expect(rowTexts()).toEqual([
      "hi",
      "Looking.",
      "[chevron-down] Read 1 file, Listed 1 folder",
      "[chevron-right] list . (3 entries)",
      "[chevron-right] read README.md (3 lines)",
      "It says hi.",
    ]);
    expect(screen.getByRole("button", { name: "Send" })).toBeTruthy();
    expectOnlyKnownCommands(s.fr);
  });

  test("T-P1.6-03 a tool line fetches its result once, on expand", async () => {
    const s = await withChat();
    await push(s, raEvents("c1"));
    await openFolds();
    expect(s.fr.requests("chat.toolResult")).toEqual([]);
    const held = s.fr.hold("chat.toolResult");
    fireEvent.click(
      screen.getByRole("button", { name: /list \. \(3 entries\)/ }),
    );
    await settle();
    expect(s.fr.requests("chat.toolResult")).toEqual([
      { chatId: "c1", seq: 9 },
    ]);
    expect(document.querySelector(".tool-detail")?.textContent).toContain("{}");
    expect(document.querySelector(".tool-detail")?.textContent).toContain(
      "Loading…",
    );
    held.resolve({ modelCopy: { output: "README.md\nsrc/\n" } });
    await settle();
    expect(document.querySelector(".tool-detail")?.textContent).toContain(
      "README.md\nsrc/",
    );
    fireEvent.click(
      screen.getByRole("button", { name: /list \. \(3 entries\)/ }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: /list \. \(3 entries\)/ }),
    );
    await settle();
    expect(s.fr.requests("chat.toolResult")).toHaveLength(1);
    s.fr.on("chat.toolResult", () => {
      throw rpcError(-32602, "notToolResult");
    });
    fireEvent.click(screen.getByRole("button", { name: /read README\.md/ }));
    await settle();
    expect(s.fr.requests("chat.toolResult")).toEqual([
      { chatId: "c1", seq: 9 },
      { chatId: "c1", seq: 10 },
    ]);
    expect(document.querySelectorAll(".tool-detail")).toHaveLength(2);
  });

  test("T-P1.6-04 a tool line exists before its result and fetches only after it", async () => {
    const s = await withChat("running");
    await push(s, raEvents("c1").slice(0, 8));
    expect(foldLines()).toEqual([]);
    const line = screen.getByRole("button", { name: /Listing a folder…/ });
    fireEvent.click(line);
    await settle();
    expect(s.fr.requests("chat.toolResult")).toEqual([]);
    expect(document.querySelector(".tool-detail")?.textContent).toContain("{}");
    await push(s, raEvents("c1").slice(8, 9));
    expect(rowTexts().slice(2)).toEqual([
      "[chevron-right] Listed 1 folder",
      "[chevron-right] Reading a file…",
    ]);
    await openFolds();
    expect(rowTexts().filter((t) => t.includes("list ."))).toHaveLength(1);
    expect(
      rowTexts().filter((t) => t.includes("Reading a file…")),
    ).toHaveLength(1);
    fireEvent.click(
      screen.getByRole("button", { name: /list \. \(3 entries\)/ }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: /list \. \(3 entries\)/ }),
    );
    await settle();
    expect(s.fr.requests("chat.toolResult")).toEqual([
      { chatId: "c1", seq: 9 },
    ]);
  });

  test("T-P1.6-05 the working indicator shows until the first delta, and between a tool result and the next output", async () => {
    vi.useFakeTimers({
      toFake: [
        "setTimeout",
        "clearTimeout",
        "setInterval",
        "clearInterval",
        "performance",
      ],
    });
    const s = await withChat();
    await push(s, [
      stateChanged("c1", "running", 1),
      ev("c1", 1, {
        type: "userMessage",
        messageId: "u",
        spans: [{ text: "hi", origin: "typed" }],
      }),
      ev("c1", 2, { type: "taskState", taskId: "t", state: "running" }),
      ev("c1", 3, { type: "messageStarted", messageId: "m1", role: "model" }),
    ]);
    expect(workingLine()).not.toBeNull();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(300_000);
    });
    expect(workingLine()).not.toBeNull();
    await push(s, [text("c1", 4, "Hel")]);
    expect(workingLine()).toBeNull();
    await push(s, [
      ev("c1", 5, { type: "partEnd", messageId: "m1", partIndex: 0 }),
      ev("c1", 6, {
        type: "toolCall",
        messageId: "m1",
        partIndex: 1,
        callId: "c1",
        name: "list",
        args: {},
      }),
      ev("c1", 7, {
        type: "messageEnded",
        messageId: "m1",
        finishReason: "STOP",
      }),
      ev("c1", 8, {
        type: "toolResult",
        callId: "c1",
        name: "list",
        outcome: "ok",
        display: "list .",
      }),
    ]);
    expect(workingLine()).not.toBeNull();
    await push(s, [
      ev("c1", 9, { type: "messageStarted", messageId: "m2", role: "model" }),
      text("c1", 10, "Done", "m2"),
    ]);
    expect(workingLine()).toBeNull();
    await push(s, [
      ev("c1", 11, { type: "partEnd", messageId: "m2", partIndex: 0 }),
      ev("c1", 12, {
        type: "messageEnded",
        messageId: "m2",
        finishReason: "STOP",
      }),
      ev("c1", 13, { type: "taskState", taskId: "t", state: "waiting" }),
      stateChanged("c1", "idle", 13),
    ]);
    expect(workingLine()).toBeNull();
    expect(await appTimerCount()).toBe(0);
  });

  test("T-P1.6-06 a live retry counts down; one that is no longer the latest event shows no countdown", async () => {
    vi.useFakeTimers({
      toFake: [
        "setTimeout",
        "clearTimeout",
        "setInterval",
        "clearInterval",
        "performance",
      ],
    });
    const s = await withChat("running", 3);
    const retry = (
      seq: number,
      reason: "rateLimited" | "quotaUnclear" | "transient",
    ): ReturnType<typeof ev> =>
      ev("c1", seq, { type: "retrying", attempt: 2, waitSeconds: 8, reason });
    await push(s, [
      ev("c1", 1, {
        type: "userMessage",
        messageId: "u",
        spans: [{ text: "hi", origin: "typed" }],
      }),
      ev("c1", 2, { type: "taskState", taskId: "t", state: "running" }),
      ev("c1", 3, { type: "messageStarted", messageId: "m1", role: "model" }),
      retry(4, "rateLimited"),
    ]);
    expect(
      screen.queryByText("Gemini is busy, retrying in 8 s"),
    ).not.toBeNull();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });
    expect(
      screen.queryByText("Gemini is busy, retrying in 7 s"),
    ).not.toBeNull();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(7000);
    });
    expect(screen.queryByText("Retrying now…")).not.toBeNull();
    expect(await appTimerCount()).toBe(0);
    await push(s, [text("c1", 5, "ok")]);
    expect(
      screen.queryByText("Gemini was busy; svapna retried"),
    ).not.toBeNull();
    expect(await appTimerCount()).toBe(0);
    await push(s, [retry(6, "quotaUnclear")]);
    expect(
      screen.queryByText("Gemini is limiting requests, retrying in 8 s"),
    ).not.toBeNull();
    await push(s, [retry(7, "transient")]);
    expect(
      screen.queryByText("Gemini had a temporary problem, retrying in 8 s"),
    ).not.toBeNull();
    expect(
      screen.queryByText("Gemini was limiting requests; svapna retried"),
    ).not.toBeNull();
    await push(s, [stateChanged("c1", "stopped", 7)]);
    expect(
      screen.queryByText("Gemini had a temporary problem; svapna retried"),
    ).not.toBeNull();
    expect(await appTimerCount()).toBe(0);
  });

  test("T-P1.6-07 each stop shows once, from its error copy", async () => {
    const reasons: StopReason[] = [
      "quotaExhausted",
      "rateLimited",
      "requestTooLarge",
      "authFailed",
      "modelNotFound",
      "blocked",
      "invalidRequest",
      "transient",
      "layer1RetriesExhausted",
      "contextLimit",
      "repeatedToolFailure",
      "userStopped",
      "interruptedByRestart",
    ];
    const s = await setup((fr) => {
      fr.chats = reasons.map((r) => chatInfo(r.toLowerCase(), "stopped", 2));
      fr.hasKey = true;
    });
    for (const r of reasons) {
      const id = r.toLowerCase();
      await openChat(s, id);
      await push(s, [
        ev(id, 1, { type: "error", kind: r, message: `copy for ${r}` }),
        ev(id, 2, {
          type: "taskState",
          taskId: "t",
          state: "stopped",
          reason: r,
        }),
      ]);
      expect(rowTexts()).toEqual([`copy for ${r}`]);
    }
    for (const [r, words] of [
      [
        "transient",
        "Gemini had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.",
      ],
      [
        "rateLimited",
        "Gemini is rate-limiting this key. Finished steps are kept. Wait a minute, then press Try again or send a message.",
      ],
    ] as const) {
      const id = r.toLowerCase();
      await openChat(s, id);
      await push(s, [
        ev(id, 3, { type: "taskState", taskId: "t", state: "running" }),
        ev(id, 4, { type: "error", kind: r, message: words }),
        ev(id, 5, {
          type: "taskState",
          taskId: "t",
          state: "stopped",
          reason: r,
        }),
      ]);
      expect(rowTexts()).toEqual([`copy for ${r}`, `${words}Try again`]);
      expect(screen.getAllByRole("button", { name: "Try again" })).toHaveLength(
        1,
      );
    }
    await openChat(s, "userstopped");
    await push(s, [
      ev("userstopped", 3, {
        type: "error",
        kind: "interruptedByRestart",
        message: "svapna was restarted while answering.",
      }),
      ev("userstopped", 4, {
        type: "taskState",
        taskId: "t",
        state: "stopped",
        reason: "interruptedByRestart",
      }),
      ev("userstopped", 5, {
        type: "error",
        kind: "userStopped",
        message: "You stopped this answer.",
      }),
      ev("userstopped", 6, {
        type: "taskState",
        taskId: "t",
        state: "stopped",
        reason: "userStopped",
      }),
    ]);
    expect(rowTexts()).toEqual([
      "copy for userStopped",
      "svapna was restarted while answering.",
      "You stopped this answer.",
    ]);
  });

  test("T-P1.6-08 notes, re-asks and resumed lines are quiet; cancelRequested renders nothing", async () => {
    const s = await withChat();
    const events: ChatEvent[] = [
      {
        type: "harnessNote",
        taskId: "t",
        text: "[svapna harness note, not from the user] The previous answer was cut off by a restart. Continue from where it stopped.",
      },
      { type: "layer1Reask", attempt: 1, error: "unknown tool no_such_tool" },
      { type: "resumed", taskId: "t", cause: "restart" },
      { type: "resumed", taskId: "t", cause: "providerError" },
      { type: "cancelRequested", taskId: "t" },
    ];
    await push(
      s,
      events.map((e, i) => ev("c1", i + 1, e)),
    );
    const rows = rowTexts();
    expect(rows).toHaveLength(4);
    expect(rows[0]).toContain("The previous answer was cut off by a restart.");
    expect(rows[1]).toContain("unknown tool no_such_tool");
    expect(rows.slice(2)).toEqual([
      "Resuming after a restart",
      "Continuing after a provider error",
    ]);
    expect(document.querySelectorAll(".row-slot .row.quiet")).toHaveLength(4);
  });

  test("T-P1.6-09 user messages render as typed text, joined with no separator", async () => {
    const s = await withChat();
    const long = Array.from(
      { length: 12 },
      (_, i) => `<b>line ${String(i)}</b>`,
    ).join("\n");
    await push(s, [
      ev("c1", 1, {
        type: "userMessage",
        messageId: "u",
        spans: [
          { text: "see **this**\n", origin: "typed" },
          { text: long, origin: "pasted" },
        ],
      }),
    ]);
    const bubble = document.querySelector(".row.user .bubble");
    expect(bubble?.textContent).toBe(`see **this**\n${long}`);
    expect(bubble?.querySelector("strong, b")).toBeNull();
  });
});

describe("model output and links (A7, N1)", () => {
  test("T-P1.6-26 script, onerror, javascript: links, iframes and remote images do not run or render", async () => {
    const w = window as unknown as Record<string, unknown>;
    w.__p6 = undefined;
    const s = await withChat();
    const payload = [
      "<script>window.__p6=1</script>",
      '<img src=x onerror="window.__p6=2">',
      "[click](javascript:window.__p6=3)",
      '<iframe src="https://example.invalid"></iframe>',
      "![pic](https://example.invalid/x.png)",
      '<a href="https://example.invalid" onclick="window.__p6=4">raw</a>',
    ].join("\n\n");
    await push(s, [
      ev("c1", 1, { type: "messageStarted", messageId: "m1", role: "model" }),
      text("c1", 2, payload),
    ]);
    const md = document.querySelector(".md");
    expect(md).not.toBeNull();
    expect(md?.querySelector("script, iframe, img")).toBeNull();
    for (const a of Array.from(md?.querySelectorAll("a") ?? [])) {
      expect(a.getAttribute("href") ?? "").not.toMatch(/^javascript:/i);
      fireEvent.click(a);
    }
    await settle();
    expect(w.__p6).toBeUndefined();
    for (const c of s.fr.commands("open_url")) {
      expect((c.params as { url: string }).url).not.toMatch(/^javascript:/i);
    }
  });

  test("T-P1.6-27 links go through open_url and never navigate", async () => {
    const open = vi.spyOn(window, "open");
    const s = await withChat();
    await push(s, [
      ev("c1", 1, { type: "messageStarted", messageId: "m1", role: "model" }),
      text(
        "c1",
        2,
        "[docs](https://example.invalid/a) and https://example.invalid/b and www.example.invalid and [f](file:///C:/Windows/win.ini)",
      ),
    ]);
    const before = window.location.href;
    const links = Array.from(document.querySelectorAll(".md a"));
    expect(links).toHaveLength(4);
    for (const a of links) {
      const click = new MouseEvent("click", {
        bubbles: true,
        cancelable: true,
      });
      act(() => {
        a.dispatchEvent(click);
      });
      expect(click.defaultPrevented).toBe(true);
    }
    await settle();
    const urls = s.fr
      .commands("open_url")
      .map((c) => (c.params as { url: string }).url);
    expect(urls.slice(0, 3)).toEqual([
      "https://example.invalid/a",
      "https://example.invalid/b",
      "http://www.example.invalid",
    ]);
    expect(
      urls.length === 3 ||
        urls[3] === "file:///C:/Windows/win.ini" ||
        urls[3] === "",
    ).toBe(true);
    expect(window.location.href).toBe(before);
    expect(open).not.toHaveBeenCalled();
  });
});

describe("virtualisation (A10)", () => {
  function longRun(chatId: string, turns: number): ReturnType<typeof ev>[] {
    const items: ReturnType<typeof ev>[] = [
      ev(chatId, 1, {
        type: "userMessage",
        messageId: "u",
        spans: [{ text: "hi", origin: "typed" }],
      }),
    ];
    let seq = 1;
    for (let t = 0; t < turns; t += 1) {
      const m = `m${String(t)}`;
      const add = (e: ChatEvent): void => {
        seq += 1;
        items.push(ev(chatId, seq, e));
      };
      add({ type: "messageStarted", messageId: m, role: "model" });
      add({
        type: "textDelta",
        messageId: m,
        partIndex: 0,
        text: `t${String(t)}`,
      });
      add({ type: "partEnd", messageId: m, partIndex: 0 });
      add({
        type: "toolCall",
        messageId: m,
        partIndex: 1,
        callId: `c${String(t)}`,
        name: "list",
        args: {},
      });
      add({ type: "messageEnded", messageId: m, finishReason: "STOP" });
      add({
        type: "toolResult",
        callId: `c${String(t)}`,
        name: "list",
        outcome: "ok",
        display: `list ${String(t)}`,
      });
    }
    return items;
  }

  test("T-P1.6-39 a 5,000-event chat mounts at most 60 rows wherever it is scrolled", async () => {
    const s = await withChat();
    const items = longRun("c1", 834);
    expect(items.length).toBeGreaterThanOrEqual(5000);
    await push(s, items);
    const view = s.store.getSnapshot().views.c1;
    expect(view?.lastSeq).toBe(items.length);
    expect(view?.rows.length).toBe(1 + 834 * 2);
    const scroller = document.querySelector(".rows");
    if (!(scroller instanceof HTMLElement)) {
      throw new Error("no rows element");
    }
    for (const top of [0, 30_000, 66_000, 1_000_000]) {
      act(() => {
        scroller.scrollTop = top;
        scroller.dispatchEvent(new Event("scroll"));
      });
      const mounted = document.querySelectorAll(".row-slot").length;
      expect(mounted).toBeLessThanOrEqual(60);
      expect(mounted).toBeGreaterThanOrEqual(15);
    }
  });

  test("T-P1.6-40 finished rows are not rendered again while the last message streams", async () => {
    const s = await withChat("running");
    const items = longRun("c1", 6);
    await push(s, items);
    const finished = Array.from(
      document.querySelectorAll(".row-slot .row"),
    ).slice(0, 10);
    expect(finished.length).toBeGreaterThan(5);
    let seq = items.length;
    await push(s, [
      ev("c1", seq + 1, {
        type: "messageStarted",
        messageId: "mx",
        role: "model",
      }),
    ]);
    seq += 1;
    for (let i = 0; i < 20; i += 1) {
      seq += 1;
      await push(s, [
        ev("c1", seq, {
          type: "textDelta",
          messageId: "mx",
          partIndex: 0,
          text: `d${String(i)} `,
        }),
      ]);
    }
    const after = Array.from(document.querySelectorAll(".row-slot .row")).slice(
      0,
      10,
    );
    for (let i = 0; i < finished.length; i += 1) {
      expect(after[i]).toBe(finished[i]);
    }
    expect(rowTexts().at(-1)).toContain("d19");
  });
});

describe("event order (S5)", () => {
  test("T-P1.6-140 only seq == last + 1 is applied; older and duplicates are ignored", async () => {
    const s = await withChat();
    await push(s, raEvents("c1").slice(0, 10));
    await push(s, [
      ev("c1", 11, { type: "messageStarted", messageId: "m2", role: "model" }),
      text("c1", 12, "It says", "m2"),
      text("c1", 12, "It says", "m2"),
      text("c1", 9, "OLD", "m2"),
      text("c1", 13, " hi.", "m2"),
    ]);
    expect(rowTexts().at(-1)).toBe("It says hi.");
    expect(s.fr.requests("chat.subscribe")).toHaveLength(1);
  });

  test("T-P1.6-141 a gap re-subscribes from last with one in flight", async () => {
    const s = await withChat();
    await push(s, raEvents("c1").slice(0, 10));
    const held = s.fr.hold("chat.subscribe");
    const all = raEvents("c1");
    await push(
      s,
      [all[11], all[12], all[14]].filter((x) => x !== undefined),
    );
    expect(s.fr.requests("chat.subscribe")).toEqual([
      { chatId: "c1", afterSeq: 0 },
      { chatId: "c1", afterSeq: 10 },
    ]);
    expect(s.store.getSnapshot().views.c1?.lastSeq).toBe(10);
    held.resolve({ lastSeq: 15 });
    await settle();
    await push(s, all.slice(10, 15));
    expect(s.store.getSnapshot().views.c1?.lastSeq).toBe(15);
    expect(rowTexts().at(-1)).toBe("It says hi.");
    expect(s.fr.requests("chat.subscribe")).toHaveLength(2);
  });

  test("T-P1.6-142 answers and pushes in either order", async () => {
    const s = await withChat();
    const sendHeld = s.fr.hold("chat.send");
    const area = screen.getByLabelText("Message");
    if (!(area instanceof HTMLTextAreaElement)) {
      throw new Error("no composer");
    }
    act(() => {
      area.focus();
    });
    typeText(area, "hi");
    fireEvent.keyDown(area, { key: "Enter" });
    await settle();
    await push(s, [
      ev("c1", 1, {
        type: "userMessage",
        messageId: "u",
        spans: [{ text: "hi", origin: "typed" }],
      }),
    ]);
    expect(area.value).toBe("hi");
    sendHeld.resolve({ seq: 1, taskId: "t1" });
    await settle();
    expect(area.value).toBe("");
    expect(rowTexts()).toEqual(["hi"]);
    const s2 = await setup((fr) => {
      fr.chats = [chatInfo("c2", "idle", 5)];
    });
    const subHeld = s2.fr.hold("chat.subscribe");
    act(() => {
      s2.store.openChat("c2");
    });
    await settle();
    await push(s2, raEvents("c2").slice(0, 5));
    expect(s2.store.getSnapshot().views.c2?.lastSeq).toBe(5);
    subHeld.resolve({ lastSeq: 5 });
    await settle();
    expect(s2.fr.requests("chat.subscribe")).toHaveLength(1);
  });

  test("T-P1.6-143 subscriptionEnded re-subscribes; seqAhead reloads from 0", async () => {
    const s = await withChat();
    await push(s, raEvents("c1"));
    await push(s, [
      note("chat.subscriptionEnded", { chatId: "c1", reason: "slowClient" }),
    ]);
    expect(s.fr.requests("chat.subscribe").at(-1)).toEqual({
      chatId: "c1",
      afterSeq: 16,
    });
    s.fr.on("chat.subscribe", (p) => {
      if (p.afterSeq === 16) {
        throw rpcError(-32602, "seqAhead", { lastSeq: 12 });
      }
      return { lastSeq: 12 };
    });
    await push(s, [
      note("chat.subscriptionEnded", { chatId: "c1", reason: "slowConsumer" }),
    ]);
    expect(s.fr.requests("chat.subscribe").slice(-2)).toEqual([
      { chatId: "c1", afterSeq: 16 },
      { chatId: "c1", afterSeq: 0 },
    ]);
    expect(rowTexts()).toEqual([]);
    await push(s, raEvents("c1").slice(0, 12));
    expect(rowTexts()).toEqual([
      "hi",
      "Looking.",
      "[chevron-right] Read 1 file, Listed 1 folder",
      "It says",
    ]);
    await openFolds();
    expect(rowTexts()).toEqual([
      "hi",
      "Looking.",
      "[chevron-down] Read 1 file, Listed 1 folder",
      "[chevron-right] list . (3 entries)",
      "[chevron-right] read README.md (3 lines)",
      "It says",
    ]);
  });

  test("T-P1.6-52 overflow: one re-subscribe in flight, a second end re-subscribes once more after the answer", async () => {
    const s = await withChat();
    await push(s, raEvents("c1").slice(0, 10));
    const held = s.fr.hold("chat.subscribe");
    await push(s, [
      note("chat.subscriptionEnded", { chatId: "c1", reason: "slowConsumer" }),
    ]);
    await push(s, [
      text("c1", 40, "stray"),
      note("chat.subscriptionEnded", { chatId: "c1", reason: "slowConsumer" }),
    ]);
    expect(s.fr.requests("chat.subscribe")).toEqual([
      { chatId: "c1", afterSeq: 0 },
      { chatId: "c1", afterSeq: 10 },
    ]);
    held.resolve({ lastSeq: 16 });
    await settle();
    expect(s.fr.requests("chat.subscribe")).toEqual([
      { chatId: "c1", afterSeq: 0 },
      { chatId: "c1", afterSeq: 10 },
      { chatId: "c1", afterSeq: 10 },
    ]);
    await push(s, raEvents("c1").slice(10));
    expect(rowTexts().at(-1)).toBe("It says hi.");
    expect(s.fr.requests("chat.subscribe")).toHaveLength(3);
  });

  test("T-P1.6-144 (P1.6 bug, N5) an off-screen chat is unsubscribed, ignores its events, and catches up from its seq when back", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("a", "idle", 10), chatInfo("b")];
    });
    await openChat(s, "a");
    await push(s, raEvents("a").slice(0, 10));
    await openFolds();
    await openChat(s, "b");
    expect(s.fr.requests("chat.unsubscribe")).toEqual([{ chatId: "a" }]);
    expect(s.fr.requests("chat.subscribe").at(-1)).toEqual({
      chatId: "b",
      afterSeq: 0,
    });
    const subscribes = s.fr.requests("chat.subscribe").length;
    await push(
      s,
      [raEvents("a")[12]].filter((x) => x !== undefined),
    );
    expect(s.fr.requests("chat.subscribe")).toHaveLength(subscribes);
    await openChat(s, "a");
    expect(s.fr.requests("chat.subscribe").at(-1)).toEqual({
      chatId: "a",
      afterSeq: 10,
    });
    expect(rowTexts()).toEqual([
      "hi",
      "Looking.",
      "[chevron-down] Read 1 file, Listed 1 folder",
      "[chevron-right] list . (3 entries)",
      "[chevron-right] read README.md (3 lines)",
    ]);
  });

  test("T-P1.6-101 a chat opens with chat.subscribe from 0, never chat.get", async () => {
    const s = await withChat();
    expect(s.fr.requests("chat.subscribe")).toEqual([
      { chatId: "c1", afterSeq: 0 },
    ]);
    expect(s.fr.requests("chat.get")).toEqual([]);
  });

  test("T-P1.6-176 the window acknowledges each batch after applying it, in order", async () => {
    const s = await withChat();
    const seenAtAck: number[] = [];
    const ack = s.fr.ackEvents.bind(s.fr);
    s.fr.ackEvents = (id: number) => {
      seenAtAck.push(s.store.getSnapshot().views.c1?.lastSeq ?? -1);
      return ack(id);
    };
    const all = raEvents("c1");
    const b1 = await push(s, all.slice(0, 5));
    const b2 = await push(s, [
      ...all.slice(5, 9),
      stateChanged("c1", "running", 9),
    ]);
    const b3 = await push(s, [stateChanged("zz", "idle", 1)]);
    const b4 = await push(s, [
      { kind: "connection", state: "connected", detail: null },
    ]);
    expect(s.fr.acks).toEqual([b1, b2, b3, b4]);
    expect(seenAtAck.slice(0, 2)).toEqual([5, 9]);
  });
});
