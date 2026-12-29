// @vitest-environment jsdom
// P1.6 composer: spans, IME, chips, Enter routing, drafts (T-P1.6-10, 63, 132, 134, 135, 145 to 163), layer 1.
import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatState } from "../generated/ChatState";
import {
  type Setup,
  backspace,
  caret,
  chatInfo,
  composer,
  conn,
  disconnected,
  edit,
  ev,
  openChat,
  paste,
  push,
  rpcError,
  select,
  sentMessage,
  settle,
  setup,
  spans,
  type,
  useComponentEnv,
} from "./harness";

useComponentEnv();

async function chat(
  state: ChatState = "idle",
  extra?: (s: Setup) => Promise<void>,
): Promise<{ s: Setup; el: HTMLTextAreaElement }> {
  const s = await setup((fr) => {
    fr.chats = [
      chatInfo("c1", state, 0),
      chatInfo("c2", "idle", 0, "2026-11-28T10:00:00Z"),
    ];
  });
  await openChat(s, "c1");
  if (extra !== undefined) {
    await extra(s);
  }
  const el = composer();
  act(() => {
    el.focus();
  });
  return { s, el };
}

async function enter(el: HTMLTextAreaElement): Promise<void> {
  fireEvent.keyDown(el, { key: "Enter" });
  await settle();
}

function lines(n: number, width = 5): string {
  return Array.from({ length: n }, (_, i) =>
    `L${String(i + 1)}`.padEnd(width, "x"),
  ).join("\n");
}

describe("spans (S6, A2)", () => {
  test("T-P1.6-10 typed, pasted, a Backspace, an undo and a drop: merged spans", async () => {
    const { s, el } = await chat();
    type(el, "ab");
    paste(el, "XY");
    type(el, "c");
    backspace(el);
    fireEvent.keyDown(el, { key: "z", ctrlKey: true });
    edit(el, "c", "historyUndo");
    edit(el, "DD", "insertFromDrop");
    expect(el.value).toBe("abXYcDD");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans(["ab", "typed"], ["XYcDD", "pasted"]),
    );
    expect(el.value).toBe("");
  });

  test("T-P1.6-145 Enter sends, Shift+Enter adds a typed line; Enter and Esc do nothing while composing", async () => {
    const { s, el } = await chat();
    type(el, "a");
    fireEvent.keyDown(el, { key: "Enter", shiftKey: true });
    edit(el, "\n", "insertLineBreak");
    type(el, "b");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans(["a\nb", "typed"]));
    fireEvent.compositionStart(el);
    edit(el, "日本", "insertCompositionText");
    fireEvent.keyDown(el, { key: "Enter", isComposing: true });
    fireEvent.keyDown(el, { key: "Escape", isComposing: true });
    await settle();
    expect(s.fr.requests("chat.send")).toHaveLength(1);
    expect(s.fr.requests("chat.cancel")).toHaveLength(0);
    fireEvent.compositionEnd(el, { data: "日本" });
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans(["日本", "typed"]));
  });

  test("T-P1.6-146 IME commits are typed; a cancelled composition inserts nothing; a commit inside pasted text splits it", async () => {
    const { s, el } = await chat();
    type(el, "x");
    fireEvent.compositionStart(el);
    edit(el, "に", "insertCompositionText");
    edit(el, "にほ", "insertCompositionText", [1, 2]);
    edit(el, "日本", "insertCompositionText", [1, 3]);
    fireEvent.compositionEnd(el, { data: "日本" });
    type(el, "y");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans(["x日本y", "typed"]));
    fireEvent.compositionStart(el);
    edit(el, "か", "insertCompositionText");
    edit(el, "", "insertCompositionText", [0, 1]);
    fireEvent.compositionEnd(el, { data: "" });
    expect(el.value).toBe("");
    expect(s.store.draft("c1").spans()).toEqual([]);
    paste(el, "ABCD");
    caret(el, 2);
    edit(el, "漢", "insertCompositionText");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans(["AB", "pasted"], ["漢", "typed"], ["CD", "pasted"]),
    );
  });

  test("T-P1.6-147 an autocorrect replacement is pasted", async () => {
    const { s, el } = await chat();
    type(el, "fix teh bug");
    edit(el, "the", "insertReplacementText", [4, 7]);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans(["fix ", "typed"], ["the", "pasted"], [" bug", "typed"]),
    );
  });

  test("T-P1.6-148 undo and redo: restored text is pasted", async () => {
    const { s, el } = await chat();
    type(el, "ab");
    paste(el, "XY");
    edit(el, "", "historyUndo", [2, 4]);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans(["ab", "typed"]));
    type(el, "ab");
    paste(el, "XY");
    edit(el, "", "historyUndo", [2, 4]);
    edit(el, "XY", "historyRedo", [2, 2]);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans(["ab", "typed"], ["XY", "pasted"]));
    type(el, "abc");
    edit(el, "", "historyUndo", [1, 3]);
    edit(el, "bc", "historyRedo", [1, 1]);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans(["a", "typed"], ["bc", "pasted"]));
    type(el, "abc");
    select(el, 1, 2);
    edit(el, "", "deleteContentForward");
    edit(el, "b", "historyUndo", [1, 1]);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans(["a", "typed"], ["b", "pasted"], ["c", "typed"]),
    );
  });

  test("T-P1.6-149 deletion takes characters from their spans, never leaves an empty span, and merges neighbours", async () => {
    const { s, el } = await chat();
    type(el, "ab");
    paste(el, "XY");
    type(el, "cd");
    select(el, 1, 3);
    backspace(el);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans(["a", "typed"], ["Y", "pasted"], ["cd", "typed"]),
    );
    type(el, "a");
    paste(el, "X");
    type(el, "b");
    select(el, 1, 2);
    backspace(el);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans(["ab", "typed"]));
    paste(el, "XY");
    select(el, 0, 2);
    backspace(el);
    type(el, "z");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans(["z", "typed"]));
  });

  test("T-P1.6-150 typing inside pasted text, and pasting inside typed text, split the span", async () => {
    const { s, el } = await chat();
    paste(el, "ABCD");
    caret(el, 2);
    type(el, "x");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans(["AB", "pasted"], ["x", "typed"], ["CD", "pasted"]),
    );
    type(el, "abcd");
    caret(el, 2);
    paste(el, "X");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans(["ab", "typed"], ["X", "pasted"], ["cd", "typed"]),
    );
  });

  test("T-P1.6-151 cut and paste back, and a drag inside the composer, make the moved text pasted", async () => {
    const { s, el } = await chat();
    type(el, "hello world");
    select(el, 6, 11);
    edit(el, "", "deleteByCut");
    caret(el, 0);
    paste(el, "world");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans(["world", "pasted"], ["hello ", "typed"]),
    );
    type(el, "hello world");
    edit(el, "", "deleteByDrag", [0, 5]);
    edit(el, "hello", "insertFromDrop", [6, 6]);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans([" world", "typed"], ["hello", "pasted"]),
    );
  });

  test("T-P1.6-152 a rich paste gives plain text only; a paste with no text inserts nothing", async () => {
    const w = window as unknown as Record<string, unknown>;
    w.__p6 = undefined;
    const { s, el } = await chat();
    paste(
      el,
      "bold",
      '<b onclick="window.__p6=1">bold</b><script>window.__p6=2</script>',
    );
    expect(el.value).toBe("bold");
    expect(document.querySelector(".composer b, .composer script")).toBeNull();
    paste(el, "");
    expect(el.value).toBe("bold");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans(["bold", "pasted"]));
    expect(w.__p6).toBeUndefined();
  });

  test("T-P1.6-153 every other input type is pasted (fail closed)", async () => {
    const { s, el } = await chat();
    for (const kind of [
      "insertFromYank",
      "insertFromPasteAsQuotation",
      "insertTranspose",
      "insertLink",
      "insertFromFuture",
    ]) {
      edit(el, "Q", kind);
    }
    act(() => {
      el.value += "Z";
      el.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans(["QQQQQZ", "pasted"]));
  });

  test("T-P1.6-154 a whitespace-only draft is not sent; text is never trimmed", async () => {
    const { s, el } = await chat();
    type(el, "   ");
    await enter(el);
    expect(s.fr.requests("chat.send")).toEqual([]);
    expect(el.value).toBe("   ");
    edit(el, "", "deleteContentBackward", [0, 3]);
    type(el, " hi ");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans([" hi ", "typed"]));
  });

  test("T-P1.6-155 the draft is per chat and cleared only when chat.send succeeds", async () => {
    const { s, el } = await chat();
    type(el, "aa");
    paste(el, "PP");
    await openChat(s, "c2");
    type(composer(), "bb");
    await openChat(s, "c1");
    expect(composer().value).toBe("aaPP");
    s.fr.on("chat.send", () => {
      throw rpcError(-32602, "invalidMessage");
    });
    await enter(composer());
    expect(composer().value).toBe("aaPP");
    expect(
      screen.getByText("That message can't be sent.", {
        selector: ".composer-error",
      }),
    ).toBeTruthy();
    await openChat(s, "c2");
    expect(document.querySelector(".composer-error")).toBeNull();
    await openChat(s, "c1");
    s.fr.on("chat.send", () => {
      throw disconnected();
    });
    await enter(composer());
    await push(s, [
      conn("reconnecting"),
      conn("connected", {
        daemon: s.fr.status.daemon ?? {
          protocolVersion: 4,
          daemonVersion: { semver: "0", buildId: "x" },
          runningTasks: 0,
        },
        notice: null,
      }),
    ]);
    expect(composer().value).toBe("aaPP");
    expect(s.store.draft("c1").spans()).toEqual(
      spans(["aa", "typed"], ["PP", "pasted"]),
    );
    s.fr.on("chat.send", () => ({ seq: 1, taskId: "t" }));
    await openChat(s, "c2");
    expect(document.querySelector(".composer-error")).toBeNull();
    await openChat(s, "c1");
    expect(
      screen.getByText(
        "svapna's daemon isn't connected. Try again once it reconnects.",
        { selector: ".composer-error" },
      ),
    ).toBeTruthy();
    await enter(composer());
    expect(composer().value).toBe("");
    expect(document.querySelector(".composer-error")).toBeNull();
    await openChat(s, "c2");
    expect(composer().value).toBe("bb");
  });
});

describe("long-paste chip (S6, C19, A16)", () => {
  test("T-P1.6-63 a long paste is one chip, deletes whole, undo restores it, and it is sent as one pasted span", async () => {
    const { s, el } = await chat();
    const text = lines(12);
    type(el, "see ");
    paste(el, text);
    type(el, " thanks");
    expect(el.value).toBe("see [Pasted text #1 +12 lines] thanks");
    edit(el, "", "deleteContentBackward", [
      el.value.length - 7,
      el.value.length,
    ]);
    caret(el, el.value.length);
    backspace(el);
    expect(el.value).toBe("see ");
    fireEvent.keyDown(el, { key: "z", ctrlKey: true });
    expect(el.value).toBe("see [Pasted text #1 +12 lines]");
    caret(el, el.value.length);
    type(el, " thanks");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans(["see ", "typed"], [text, "pasted"], [" thanks", "typed"]),
    );
    expect(JSON.stringify(sentMessage(s.fr))).not.toContain("[Pasted text");
  });

  test("T-P1.6-156 threshold: more than 10 lines or 800 scalar values", async () => {
    const { s, el } = await chat();
    const emoji = "😀".repeat(100);
    const cases: [string, string | null][] = [
      [lines(10), null],
      [lines(11), "[Pasted text #1 +11 lines]"],
      ["a".repeat(800), null],
      ["a".repeat(801), "[Pasted text #1 +1 line]"],
      [`${lines(10)}\n`, null],
      [lines(11).replace(/\n/g, "\r\n"), "[Pasted text #1 +11 lines]"],
      [emoji + "b".repeat(700), null],
      [emoji + "b".repeat(701), "[Pasted text #1 +1 line]"],
      [lines(11).replace(/\n/g, "\r"), "[Pasted text #1 +11 lines]"],
    ];
    for (const [text, label] of cases) {
      paste(el, text);
      expect(el.value).toBe(label ?? text);
      await enter(el);
      expect(sentMessage(s.fr)).toEqual(spans([text, "pasted"]));
    }
  });

  test("T-P1.6-157 chips number from 1 per draft and restart after a send", async () => {
    const { el } = await chat();
    paste(el, lines(12));
    type(el, " and ");
    paste(el, lines(30));
    expect(el.value).toBe(
      "[Pasted text #1 +12 lines] and [Pasted text #2 +30 lines]",
    );
    await enter(el);
    paste(el, lines(11));
    expect(el.value).toBe("[Pasted text #1 +11 lines]");
  });

  test("T-P1.6-158 a chip deletes as a whole from either side or a partial selection", async () => {
    const label = "[Pasted text #1 +12 lines]";
    const { s, el } = await chat();
    const reset = async (): Promise<void> => {
      if (el.value !== "") {
        edit(el, "", "deleteContentBackward", [0, el.value.length]);
      }
      s.store.draft("c1").clear();
      await settle();
      type(el, "a");
      paste(el, lines(12));
      type(el, "b");
    };
    await reset();
    caret(el, 1 + label.length);
    backspace(el);
    expect(el.value).toBe("ab");
    await reset();
    edit(el, "", "deleteContentForward", [1, 2]);
    expect(el.value).toBe("ab");
    await reset();
    edit(el, "", "deleteContentBackward", [0, 5]);
    expect(el.value).toBe("b");
    await reset();
    select(el, 0, el.value.length);
    edit(el, "z", "insertText");
    expect(s.store.draft("c1").spans()).toEqual(spans(["z", "typed"]));
    await reset();
    edit(el, "q", "insertText", [1, 1 + label.length]);
    expect(s.store.draft("c1").spans()).toEqual(spans(["aqb", "typed"]));
  });

  test("T-P1.6-159 the placeholder is never sent; typed by hand it is just text", async () => {
    const label = "[Pasted text #1 +12 lines]";
    const { s, el } = await chat();
    type(el, label);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans([label, "typed"]));
    paste(el, label);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans([label, "pasted"]));
    paste(el, lines(12));
    type(el, label);
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans([lines(12), "pasted"], [label, "typed"]),
    );
  });

  test("T-P1.6-160 a chip merges with neighbouring pasted text when sent", async () => {
    const { s, el } = await chat();
    paste(el, lines(12));
    paste(el, "xy");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans([`${lines(12)}xy`, "pasted"]));
    paste(el, lines(12));
    paste(el, lines(20));
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(spans([lines(12) + lines(20), "pasted"]));
  });

  test("T-P1.6-162 copy and cut over a chip put its full text on the clipboard", async () => {
    const { s, el } = await chat();
    type(el, "a");
    paste(el, lines(12));
    const clip = (kind: "copy" | "cut"): string => {
      const data = new DataTransfer();
      const e = new Event(kind, { bubbles: true, cancelable: true });
      Object.defineProperty(e, "clipboardData", { value: data });
      act(() => {
        el.dispatchEvent(e);
      });
      return data.getData("text/plain");
    };
    select(el, 0, 5);
    expect(clip("copy")).toBe(`a${lines(12)}`);
    expect(el.value).toBe("a[Pasted text #1 +12 lines]");
    select(el, 3, 4);
    expect(clip("cut")).toBe(lines(12));
    expect(el.value).toBe("a");
    paste(el, lines(12));
    expect(el.value).toBe("a[Pasted text #2 +12 lines]");
    await enter(el);
    expect(JSON.stringify(sentMessage(s.fr))).not.toContain("[Pasted text");
  });

  test("T-P1.6-163 typing and an IME commit next to a chip", async () => {
    const { s, el } = await chat();
    paste(el, lines(12));
    caret(el, 0);
    type(el, "a");
    caret(el, el.value.length);
    edit(el, "語", "insertCompositionText");
    await enter(el);
    expect(sentMessage(s.fr)).toEqual(
      spans(["a", "typed"], [lines(12), "pasted"], ["語", "typed"]),
    );
  });
});

describe("Enter routing and the queue (Q9, C18)", () => {
  test("T-P1.6-132 Enter while running queues; the draft clears only on success", async () => {
    const { s, el } = await chat("running");
    const held = s.fr.hold("chat.queue");
    type(el, "first");
    fireEvent.keyDown(el, { key: "Enter" });
    await settle();
    expect(s.fr.requests("chat.queue")).toEqual([
      { chatId: "c1", spans: spans(["first", "typed"]) },
    ]);
    expect(s.fr.requests("chat.send")).toEqual([]);
    expect(el.value).toBe("first");
    held.resolve({ queueId: "qa", delivered: false });
    await settle();
    expect(el.value).toBe("");
    type(el, "x");
    s.fr.on("chat.queue", () => {
      throw rpcError(-32602, "invalidMessage");
    });
    await enter(el);
    expect(el.value).toBe("x");
    expect(
      screen.getByText("That message can't be sent.", {
        selector: ".composer-error",
      }),
    ).toBeTruthy();
    s.fr.on("chat.queue", () => {
      throw disconnected();
    });
    await enter(el);
    expect(el.value).toBe("x");
    await openChat(s, "c2");
    expect(document.querySelector(".composer-error")).toBeNull();
    await openChat(s, "c1");
    expect(document.querySelector(".composer-error")).not.toBeNull();
    s.fr.on("chat.queue", () => ({ queueId: "qz", delivered: true }));
    await enter(composer());
    expect(composer().value).toBe("");
    expect(document.querySelector(".composer-error")).toBeNull();
  });

  test("T-P1.6-134 Enter with an empty or newline-only composer sends nothing", async () => {
    const { s, el } = await chat("running");
    await enter(el);
    fireEvent.keyDown(el, { key: "Enter", shiftKey: true });
    edit(el, "\n", "insertLineBreak");
    await enter(el);
    expect(s.fr.requests("chat.queue")).toEqual([]);
    expect(s.fr.requests("chat.send")).toEqual([]);
  });

  test("T-P1.6-135 Enter uses chat.queue for running and interrupted, chat.send otherwise, and retries chatBusy once with chat.queue", async () => {
    const methodFor = async (
      state: ChatState,
      lastStop?: "interruptedByRestart",
    ): Promise<string[]> => {
      const { s, el } = await chat(state, async (x) => {
        if (lastStop !== undefined) {
          await push(x, [
            ev("c1", 1, {
              type: "error",
              kind: lastStop,
              message: "svapna was restarted while answering.",
            }),
            ev("c1", 2, {
              type: "taskState",
              taskId: "t",
              state: "stopped",
              reason: lastStop,
            }),
          ]);
        }
      });
      type(el, "go");
      await enter(el);
      const used = s.fr.calls
        .filter((c) => c.method === "chat.send" || c.method === "chat.queue")
        .map((c) => c.method ?? "");
      act(() => {
        document.body.innerHTML = "";
      });
      return used;
    };
    expect(await methodFor("idle")).toEqual(["chat.send"]);
    expect(await methodFor("stopped")).toEqual(["chat.send"]);
    expect(await methodFor("running")).toEqual(["chat.queue"]);
    expect(await methodFor("interrupted")).toEqual(["chat.queue"]);
    expect(await methodFor("stopped", "interruptedByRestart")).toEqual([
      "chat.send",
    ]);
    const { s, el } = await chat("idle");
    s.fr.on("chat.send", () => {
      throw rpcError(-32602, "chatBusy");
    });
    type(el, "go");
    await enter(el);
    expect(s.fr.requests("chat.queue")).toEqual([
      { chatId: "c1", spans: spans(["go", "typed"]) },
    ]);
    expect(el.value).toBe("");
    type(el, "again");
    s.fr.on("chat.queue", () => {
      throw rpcError(-32602, "chatBusy");
    });
    await enter(el);
    expect(s.fr.requests("chat.send")).toHaveLength(2);
    expect(s.fr.requests("chat.queue")).toHaveLength(2);
    expect(el.value).toBe("again");
  });
});
