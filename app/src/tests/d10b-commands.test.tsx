// @vitest-environment jsdom
// The message box's commands (d10b-dream-screens-tests.md T-D10b-09 to 13, 57 in part, 60).
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import { w } from "./d10b-copy";
import {
  CARD,
  type SD,
  SET_ASK,
  SET_OFF,
  SET_ON,
  WLIST,
  answered,
  askCard,
  asks,
  box,
  button,
  command,
  exactly,
  failNext,
  failing,
  focused,
  h1,
  heading,
  infoOf,
  inside,
  maybeRow,
  must,
  onDP,
  openD,
  press,
  quoted,
  refuseD,
  refuseP,
  rx,
  say,
  sent,
  shows,
  hides,
  tap,
  text,
  useD10bEnv,
  user,
  w2x,
  why,
  works,
  writes,
  hold,
} from "./d10b-fixtures";
import {
  disconnected,
  edit,
  openChat,
  paste,
  queueChanged,
  spans,
  type,
} from "./harness";
import {
  ASSERT,
  POLITE,
  drop,
  forget,
  let5,
  reconnect,
  working,
} from "./m5-fixtures";

useD10bEnv(["notify_waiting", "pick_folder"]);

const chat = (): HTMLElement =>
  must(document.querySelector<HTMLElement>("section.chat"));
const list = (): HTMLElement | null =>
  document.querySelector<HTMLElement>('[role="listbox"]');
const options = (): HTMLElement[] =>
  Array.from(document.querySelectorAll<HTMLElement>('[role="option"]'));
const marked = (): string => {
  const id = box().getAttribute("aria-activedescendant");
  return id === null || id === "" ? "" : text(document.getElementById(id));
};
const noted = (words: string): RegExp => rx("CP2.noted", quoted(words));
const lines = (words: string): number =>
  text(chat()).split(noted(words)).length - 1;
const sentSpans = (s: SD): unknown => sent(s, "pending.add").at(-1)?.spans;

describe("T-D10b-09 what is a command, and what is text", () => {
  const TEXT = [
    "/rememberx Use tabs.",
    "/remember: x",
    "/remember\tUse tabs.",
    "/remember\nUse tabs.",
    "/dream",
    "/dream now please",
    "/dream  now",
    "/dreams",
    "/dream now\n",
    "/Remember x",
    "/DREAM NOW",
    " /remember x",
    "\n/remember x",
    "Please /remember x",
    "/help",
    "/",
    "/mnt/c/work",
  ];
  test.each(TEXT)("%j goes out as text, byte for byte", async (words) => {
    const s = await openD();
    await command(words);
    expect(writes(s)).toEqual(["chat.send"]);
    expect(sent(s, "chat.send")).toEqual([
      { chatId: "c2", message: spans([words, "typed"]) },
    ]);
  });

  test("a /remember with words is one pending.add", async () => {
    const s = await openD();
    await command("/remember Use tabs.");
    expect(writes(s)).toEqual(["pending.add"]);
  });

  test.each([
    "/remember",
    "/remember ",
    "/remember   ",
    "/remember\n",
    "/remember \n ",
  ])(
    "%j says what is missing, sends nothing and keeps the text",
    async (words) => {
      const s = await openD();
      await command(words);
      expect(writes(s)).toEqual([]);
      expect(box().value).toBe(words);
      shows(chat(), w("CP1.empty"));
    },
  );

  test.each(["/dream now", "/dream now   "])(
    "%j is the command",
    async (words) => {
      const s = await openD();
      await command(words);
      expect(writes(s)).toEqual(["dream.now"]);
    },
  );

  test("what counts is the whole text, and the spans go as they are", async () => {
    const s = await openD();
    await user(() => {
      act(() => {
        box().focus();
      });
      paste(box(), "/remember ");
      type(box(), "Use tabs.");
    });
    await press("Enter", {}, box());
    expect(sentSpans(s)).toEqual(
      spans(["/remember ", "pasted"], ["Use tabs.", "typed"]),
    );
    await user(() => {
      type(box(), "/rem");
      paste(box(), "ember");
      type(box(), " Use spaces.");
    });
    await press("Enter", {}, box());
    expect(sentSpans(s)).toEqual(
      spans(["/rem", "typed"], ["ember", "pasted"], [" Use spaces.", "typed"]),
    );
    expect(writes(s)).toEqual(["pending.add", "pending.add"]);
  });

  test("while an answer streams, and while a message is on its way", async () => {
    const s = await openD();
    await works(s);
    await command("/remember Use tabs.");
    expect(writes(s)).toEqual(["pending.add"]);
    await command("/dream now");
    expect(writes(s)).toEqual(["pending.add", "dream.now"]);
  });

  test("the chat is busy by the daemon's word: a command never falls back to the queue", async () => {
    const s = await openD();
    failing(s, "pending.add", refuseP("chatBusy"));
    await command("/remember Use tabs.");
    expect(writes(s)).toEqual(["pending.add"]);
    expect(box().value).toBe("/remember Use tabs.");
  });
});

describe("T-B2-23 pasted commands (B2 PA9)", () => {
  const pasteAll = async (words: string): Promise<void> => {
    await user(() => {
      act(() => {
        box().focus();
      });
      paste(box(), words);
    });
    await press("Enter", {}, box());
  };

  test("/dream now is text and starts nothing", async () => {
    const s = await openD();
    await pasteAll("/dream now");
    expect(writes(s)).toEqual(["chat.send"]);
    expect(sent(s, "chat.send")).toEqual([
      { chatId: "c2", message: spans(["/dream now", "pasted"]) },
    ]);
  });

  test("/dream now picked once: pasted later it is still text", async () => {
    const s = await openD();
    await say("/d");
    await press("ArrowDown", {}, box());
    await press("Enter", {}, box());
    await press("Enter", {}, box());
    expect(writes(s)).toEqual(["dream.now"]);
    await openChat(s, "c2");
    await pasteAll("/dream now");
    expect(writes(s)).toEqual(["dream.now", "chat.send"]);
  });

  test("/remember is refused with the reason, and is never a message", async () => {
    const s = await openD();
    failing(s, "pending.add", refuseP("pasted"));
    await pasteAll("/remember Use tabs.");
    expect(sent(s, "chat.send")).toEqual([]);
    expect(box().value).toBe("/remember Use tabs.");
    shows(chat(), w("CP2.pasted"));
  });
});

describe("T-D10b-10 the list of commands while typing", () => {
  test("which rows, and none marked at first", async () => {
    await openD();
    await say("/");
    expect(options().slice(0, 2).map(text)).toEqual([
      expect.stringContaining(w("CP1.remember.line")),
      expect.stringContaining(w("CP1.dreamNow.line")),
    ]);
    shows(options()[0] ?? null, w("CP1.remember"));
    shows(options()[1] ?? null, w("CP1.dreamNow"));
    expect(marked()).toBe("");
    expect(focused()).toBe(box());
    await say("r");
    expect(options()).toHaveLength(1);
    shows(options()[0] ?? null, w("CP1.remember"));
    await say("emember");
    expect(options()).toHaveLength(1);
    await say(" ");
    expect(list()).toBeNull();
  });

  test.each([
    ["/dr", 1],
    ["/x", 0],
    ["a/", 0],
    ["a /", 0],
  ])("%s", async (words, count) => {
    await openD();
    await say(words);
    expect(options()).toHaveLength(count);
  });

  test("pasted text that starts with a slash opens nothing", async () => {
    await openD();
    await user(() => {
      act(() => {
        box().focus();
      });
      paste(box(), "/");
    });
    expect(list()).toBeNull();
  });

  test("Down and Up mark a row and say it, and the focus stays", async () => {
    const s = await openD();
    await say("/");
    forget();
    await press("ArrowDown", {}, box());
    expect(marked()).toContain(w("CP1.remember"));
    await press("ArrowDown", {}, box());
    expect(marked()).toContain(w("CP1.dreamNow"));
    await press("ArrowUp", {}, box());
    expect(marked()).toContain(w("CP1.remember"));
    expect(focused()).toBe(box());
    expect(POLITE()).toEqual([]);
    await press("Tab", {}, box());
    expect(box().value).toBe("/remember ");
    expect(writes(s)).toEqual([]);
  });

  test("with no row marked, Enter sends what is typed", async () => {
    const s = await openD();
    await command("/");
    expect(writes(s)).toEqual(["chat.send"]);
  });

  test("Esc closes the list only; the next one stops the answer", async () => {
    const s = await openD();
    await works(s);
    await say("/r");
    await press("Escape", {}, box());
    expect(list()).toBeNull();
    expect(box().value).toBe("/r");
    expect(sent(s, "chat.cancel")).toEqual([]);
    await press("Escape", {}, box());
    expect(sent(s, "chat.cancel")).toHaveLength(1);
  });

  test("nothing opens and no key is taken while composing", async () => {
    const s = await openD();
    await user(() => {
      act(() => {
        box().focus();
      });
      fireEvent.compositionStart(box());
      edit(box(), "/", "insertCompositionText");
    });
    expect(list()).toBeNull();
    for (const key of ["ArrowDown", "Enter", "Tab"]) {
      const taken = await press(key, { isComposing: true }, box());
      expect(taken, key).toBe(false);
    }
    expect(writes(s)).toEqual([]);
  });
});

describe("T-D10b-11 /remember that works", () => {
  const WORDS1 = "Use pnpm, not npm.";
  const ADD = {
    chatId: "c2",
    spans: spans([`/remember ${WORDS1}`, "typed"]),
  };
  const STATES: [string, (s: SD) => Promise<void>][] = [
    ["idle", () => Promise.resolve()],
    ["streaming", (s) => works(s)],
    ["a permission card waits", (s) => asks(s)],
    [
      "a queued message waits",
      async (s) => {
        await works(s);
        await let5(() => {
          s.fr.push([
            queueChanged(
              "c2",
              [{ queueId: "q1", spans: spans(["later", "typed"]) }],
              [],
            ),
          ]);
        });
      },
    ],
  ];
  test.each(STATES)(
    "%s: one request, one line, and the rest goes on",
    async (_, go) => {
      const s = await openD();
      await go(s);
      const card = askCard() !== null;
      await command(`/remember ${WORDS1}`);
      expect(writes(s)).toEqual(["pending.add"]);
      expect(sent(s, "pending.add")).toEqual([ADD]);
      expect(box().value).toBe("");
      expect(focused()).toBe(box());
      expect(lines(WORDS1)).toBe(1);
      hides(chat(), w("CP2.dreamsOff"), "/remember");
      expect(askCard() !== null).toBe(card);
      if (card) {
        await answered(s);
        expect(lines(WORDS1)).toBe(1);
      }
    },
  );

  test("the line is svapna's own row, and there once in a fresh window", async () => {
    const event = {
      type: "remembered" as const,
      itemId: "w0000001",
      spans: spans([`/remember ${WORDS1}`, "typed"]),
    };
    const s = await openD({
      chats: [infoOf("c2", { lastSeq: 1 })],
      stored: { c2: [event] },
    });
    expect(lines(WORDS1)).toBe(1);
    const row = must(
      Array.from(document.querySelectorAll(".row-slot")).find((r) =>
        noted(WORDS1).test(text(r)),
      ),
    );
    expect(row.querySelector(".user")).toBeNull();
    await drop(s);
    await reconnect(s);
    expect(lines(WORDS1)).toBe(1);
  });

  test("a new chat: made first, once, and its first row is the line", async () => {
    const s = await openD({ open: null, chats: [] });
    s.fr.on("chat.create", () => {
      s.fr.chats = [infoOf("c1")];
      return { chatId: "c1", projectId: "p1", mode: "ask" };
    });
    await tap(button(/^New chat/));
    await command(`/remember ${WORDS1}`);
    await press("Enter", {}, box());
    const order = s.fr.calls
      .map((c) => c.method ?? "")
      .filter((m) => m === "chat.create" || m === "pending.add");
    expect(order).toEqual(["chat.create", "pending.add"]);
    expect(sent(s, "pending.add")).toEqual([{ ...ADD, chatId: "c1" }]);
    expect(lines(WORDS1)).toBe(1);
  });

  test("See the list opens the project's page at that item", async () => {
    await openD();
    await command(`/remember ${WORDS1}`);
    await tap(button(w("CP2.see"), chat()));
    expect(text(h1())).toBe("Memory for alpha");
    const row = must(maybeRow(WORDS1, WLIST()));
    expect(row.contains(focused()) || focused() === row).toBe(true);
  });

  test("the answer comes after the user went to another chat", async () => {
    const s = await openD();
    const add = hold(s, "pending.add");
    await command(`/remember ${WORDS1}`);
    await user(() => openChat(s, "c1"));
    await say("half a sentence");
    await add.release();
    expect(box().value).toBe("half a sentence");
    hides(chat(), noted(WORDS1));
    await user(() => openChat(s, "c2"));
    expect(box().value).toBe("");
    expect(lines(WORDS1)).toBe(1);

    const refused = hold(s, "pending.add");
    await command("/remember again");
    await user(() => openChat(s, "c1"));
    await refused.fail(refuseP("pasted"));
    hides(chat(), w("CP2.pasted"));
    expect(box().value).toBe("half a sentence");
    await user(() => openChat(s, "c2"));
    shows(chat(), w("CP2.pasted"));
    expect(box().value).toBe("/remember again");
  });

  test("said before: the same line; two quick presses: one request", async () => {
    const s = await openD();
    const add = hold(s, "pending.add");
    await say(`/remember ${WORDS1}`);
    await user(() => {
      act(() => {
        fireEvent.keyDown(box(), { key: "Enter" });
        fireEvent.keyDown(box(), { key: "Enter" });
      });
    });
    expect(sent(s, "pending.add")).toHaveLength(1);
    await add.release();
    await command(`/remember ${WORDS1}`);
    expect(sent(s, "pending.add")).toHaveLength(2);
    expect(lines(WORDS1)).toBe(2);
  });
});

describe("T-D10b-12 /remember that is refused, and with dreams off", () => {
  const long = "x".repeat(301);
  const ROWS: [string, string, object, string][] = [
    ["pasted", "Use tabs.", {}, w("CP2.pasted")],
    ["tooLong", long, {}, w("CP2.tooLong")],
    [
      "badText",
      "a\u202Eb",
      { codePoint: 0x202e },
      w("CP2.badText", "<U+202E>"),
    ],
    ["secret", "my key", { name: "GEMINI" }, w("CP2.secret", "GEMINI")],
    ["listFull", "one more", {}, w("CP2.listFull")],
    ["onboardingChat", "x", {}, w("CP2.onboardingChat")],
    ["secretsUnavailable", "x", {}, w("CP2.secretsUnavailable")],
    ["dreamStateBusy", "x", {}, w("CP2.dreamStateBusy")],
    ["dreamStateUnavailable", "x", {}, w("CP2.dreamStateUnavailable")],
    ["empty", "x", {}, w("CP2.other")],
    ["unknownChat", "x", {}, w("CP2.other")],
    ["unknownProject", "x", {}, w("CP2.other")],
    ["someNewReason", "x", {}, w("CP2.other")],
  ];
  test.each(ROWS)("%s", async (reason, words, extra, said) => {
    const s = await openD();
    failing(s, "pending.add", refuseP(reason, extra));
    forget();
    await command(`/remember ${words}`);
    shows(chat(), said);
    expect(why(box())).toContain(said);
    expect(ASSERT()).toEqual([expect.stringContaining(said)]);
    const region = must(document.querySelector('[aria-live="assertive"]'));
    expect(region.textContent).toContain(said);
    expect(box().value).toBe(`/remember ${words}`);
    expect(text(chat())).not.toMatch(/Noted:/);
    expect(text(chat())).not.toContain("someNewReason");
    await press("Enter", {}, box());
    expect(sent(s, "pending.add")).toHaveLength(2);
    await user(() => {
      type(box(), "!");
    });
    shows(chat(), said);
    await user(() => {
      edit(box(), "", "deleteContentBackward", [0, box().value.length]);
    });
    hides(chat(), said);
    expect(region.textContent).toBe("");
  });

  test("a failure without a reason, and the list that is full", async () => {
    const s = await openD();
    failing(s, "pending.add", inside());
    await command("/remember x");
    shows(chat(), w("CP2.other"));
    failing(s, "pending.add", refuseP("listFull"));
    await press("Enter", {}, box());
    shows(chat(), w("CP2.listFull"));
    await tap(button(w("CP2.see"), chat()));
    expect(text(h1())).toBe("Memory for alpha");
    expect(WLIST()).not.toBeNull();
  });

  test("a sent message takes the reason away", async () => {
    const s = await openD();
    failing(s, "pending.add", refuseP("tooLong"));
    await command("/remember x");
    await user(() => {
      edit(box(), "hi", "insertText", [0, box().value.length]);
    });
    await press("Enter", {}, box());
    expect(sent(s, "chat.send")).toHaveLength(1);
    hides(chat(), w("CP2.tooLong"));
  });

  const PASTES: [string, () => void, UserMessageSpan[]][] = [
    [
      "all of it",
      () => {
        paste(box(), "/remember Use tabs.");
      },
      spans(["/remember Use tabs.", "pasted"]),
    ],
    [
      "the text",
      () => {
        type(box(), "/remember ");
        paste(box(), "Use tabs.");
      },
      spans(["/remember ", "typed"], ["Use tabs.", "pasted"]),
    ],
    [
      "one letter in the middle",
      () => {
        type(box(), "/remember Use ");
        paste(box(), "t");
        type(box(), "abs.");
      },
      spans(["/remember Use ", "typed"], ["t", "pasted"], ["abs.", "typed"]),
    ],
  ];
  test.each(PASTES)("pasted: %s stays pasted", async (_, does, want) => {
    const s = await openD();
    failing(s, "pending.add", refuseP("pasted"));
    await user(() => {
      act(() => {
        box().focus();
      });
      does();
    });
    await press("Enter", {}, box());
    shows(chat(), w("CP2.pasted"));
    expect(sentSpans(s)).toEqual(want);
    await press("Enter", {}, box());
    expect(sentSpans(s)).toEqual(want);
    expect(sent(s, "pending.add")).toHaveLength(2);
  });

  test("off line nothing is sent; a lost answer keeps the text and isn't sent again", async () => {
    const s = await openD();
    await drop(s);
    await command("/remember Use tabs.");
    expect(writes(s)).toEqual([]);
    expect(box().value).toBe("/remember Use tabs.");
    await reconnect(s);
    expect(writes(s)).toEqual([]);
    const add = hold(s, "pending.add");
    await press("Enter", {}, box());
    await drop(s);
    await add.fail(disconnected());
    await reconnect(s);
    expect(sent(s, "pending.add")).toHaveLength(1);
    expect(box().value).toBe("/remember Use tabs.");
    hides(chat(), w("CP2.other"));
  });

  test.each([
    ["off", SET_OFF],
    ["unanswered", SET_ASK],
  ])("dreams %s: the line says so until they are on", async (_, settings) => {
    const s = await openD({ world: { settings } });
    await command("/remember Use tabs.");
    shows(chat(), noted("Use tabs."), w("CP2.dreamsOff"));
    await w2x(s, (d) => {
      d.settings = SET_ON;
    });
    shows(chat(), noted("Use tabs."));
    hides(chat(), w("CP2.dreamsOff"));
  });
});

describe("T-D10b-13 /dream now", () => {
  test("started: DP with its heading focused and the run on top", async () => {
    const s = await openD();
    await command("/dream now");
    expect(sent(s, "dream.now")).toEqual([{}]);
    expect(writes(s)).toEqual(["dream.now"]);
    expect(onDP()).toBe(true);
    expect(focused()).toBe(h1());
    shows(document.body, w("DP4.step.lateFacts"));
    await tap(button("Back"));
    expect(box().value).toBe("");
    expect(focused()).toBe(box());
  });

  const REFUSED: [string, string][] = [
    ["purgeWaiting", w("RU3.purge")],
    ["memoryHeld", w("RU3.memoryHeld")],
    ["memoryUnavailable", w("RU3.memoryUnavailable")],
    ["capUsed", w("RU3.capUsed")],
  ];
  test.each(REFUSED)(
    "%s: its words are on top and said",
    async (reason, words) => {
      const s = await openD();
      s.fr.on("dream.now", () => ({ started: false, why: reason }));
      forget();
      await command("/dream now");
      expect(onDP()).toBe(true);
      shows(document.body, words);
      expect([...POLITE(), ...ASSERT()].join(" ")).toContain(words);
      expect(writes(s)).toEqual(["dream.now"]);
    },
  );

  test("alreadyRunning: the run is on top", async () => {
    const s = await openD({
      world: {
        status: { state: "running", step: "debate", tokens: 5, cap: 150_000 },
      },
    });
    s.fr.on("dream.now", () => ({ started: false, why: "alreadyRunning" }));
    await command("/dream now");
    shows(document.body, w("DP4.step.debate"));
  });

  test("dream files can't be read, and a failure without a reason", async () => {
    const s = await openD();
    s.d.fault = { why: "damaged" };
    s.fr.on("dream.now", () => ({
      started: false,
      why: "dreamStateUnavailable",
    }));
    failing(
      s,
      "dream.status",
      refuseD("dreamStateUnavailable", { why: "damaged" }),
    );
    await command("/dream now");
    shows(document.body, w("RU3.dreamStateUnavailable"));
    await tap(button("Back"));
    s.d.fault = null;
    working(s, "dream.status");
    failNext(s, "dream.now", inside());
    await command("/dream now");
    expect(onDP()).toBe(true);
    shows(document.body, w("RU3.failed"));
  });

  test.each(["notAnswered", "off", "providerNotAgreed"])(
    "%s: CARD leads the page, and nothing is switched on",
    async (reason) => {
      const s = await openD({ world: { settings: SET_ASK } });
      s.fr.on("dream.now", () => ({ started: false, why: reason }));
      await command("/dream now");
      const card = must(CARD());
      expect(heading(focused())).toBe(true);
      expect(card.contains(focused())).toBe(true);
      expect(writes(s)).toEqual(["dream.now"]);
    },
  );

  test("a task runs: sent at once, and the page says what it waits for", async () => {
    const s = await openD();
    await works(s);
    s.fr.on("dream.now", () => ({ started: true }));
    s.d.status = { state: "waiting", why: "task", tokens: 0, cap: 150_000 };
    await command("/dream now");
    expect(writes(s)).toEqual(["dream.now"]);
    shows(document.body, w("RU3.task"));
  });

  test("the connection goes before the answer: not sent again", async () => {
    const s = await openD();
    const now = hold(s, "dream.now");
    await command("/dream now");
    await drop(s);
    await now.fail(disconnected());
    expect(onDP()).toBe(true);
    await reconnect(s);
    expect(sent(s, "dream.now")).toHaveLength(1);
  });
});

describe("T-D10b-60 /remember picked from the list", () => {
  const PICKED = spans(
    ["/", "typed"],
    ["remember ", "pasted"],
    ["Use tabs.", "typed"],
  );
  test.each([
    ["/", "Enter"],
    ["/", "Tab"],
    ["/rem", "Enter"],
    ["/rem", "Tab"],
  ])("%s and %s: svapna's letters never count as typed", async (typed, key) => {
    const s = await openD();
    await say(typed);
    await press("ArrowDown", {}, box());
    await press(key, {}, box());
    expect(box().value).toBe("/remember ");
    expect(box().selectionStart).toBe("/remember ".length);
    expect(focused()).toBe(box());
    expect(writes(s)).toEqual([]);
    await command("Use tabs.");
    expect(writes(s)).toEqual(["pending.add"]);
    expect(sentSpans(s)).toEqual(PICKED);
  });

  test("picked with a click", async () => {
    const s = await openD();
    await say("/");
    await user(() => {
      act(() => {
        fireEvent.mouseDown(must(options()[0]));
        fireEvent.click(must(options()[0]));
      });
    });
    expect(box().value).toBe("/remember ");
    await command("Use tabs.");
    expect(sentSpans(s)).toEqual(PICKED);
  });

  test("picked and nothing more; picked and then pasted", async () => {
    const s = await openD();
    await say("/");
    await press("ArrowDown", {}, box());
    await press("Enter", {}, box());
    await press("Enter", {}, box());
    expect(writes(s)).toEqual([]);
    shows(chat(), w("CP1.empty"));
    failing(s, "pending.add", refuseP("pasted"));
    await user(() => {
      paste(box(), "Use tabs.");
    });
    await press("Enter", {}, box());
    expect(sentSpans(s)).toEqual(
      spans(["/", "typed"], ["remember Use tabs.", "pasted"]),
    );
    shows(chat(), w("CP2.pasted"));
  });

  test("/dream now picked, then Enter again", async () => {
    const s = await openD();
    await say("/d");
    await press("ArrowDown", {}, box());
    await press("Enter", {}, box());
    expect(box().value).toMatch(/^\/dream now *$/);
    expect(writes(s)).toEqual([]);
    await press("Enter", {}, box());
    expect(writes(s)).toEqual(["dream.now"]);
  });

  test("typed by hand to the end: one typed span", async () => {
    const s = await openD();
    await command("/remember Use tabs.");
    expect(sentSpans(s)).toEqual(spans(["/remember Use tabs.", "typed"]));
  });
});

test("T-D10b-04 a noted text shows escaped", async () => {
  const bad = "a <b>x</b> [l](https://example.invalid)";
  await openD();
  await command(`/remember ${bad}`);
  shows(chat(), noted(bad));
  expect(
    chat().querySelectorAll(".row-slot b, .row-slot a[href*=invalid]"),
  ).toHaveLength(0);
  expect(exactly(bad)).not.toBe(bad);
});

describe("T-D10b-63 a chat with only a noted line is not unused", () => {
  const NOTED = {
    type: "remembered" as const,
    itemId: "w0000001",
    spans: spans(["/remember Use tabs.", "typed"]),
  };
  const withLine = () => ({
    open: "c1",
    chats: [infoOf("c1", { lastSeq: 1 }), infoOf("c2")],
    stored: { c1: [NOTED] },
  });
  const listed = (): boolean =>
    document.querySelector('[data-chat="c1"]') !== null;
  const c1Deletes = (s: SD) =>
    sent(s, "chat.delete").filter((p) => p.chatId === "c1");

  test.each([
    ["it is left", false],
    ["it is left after a reconnect", true],
  ])("%s", async (_, again) => {
    const s = await openD(withLine());
    const from = c1Deletes(s).length;
    expect(lines("Use tabs.")).toBe(1);
    if (again) {
      await drop(s);
      await reconnect(s);
    }
    await user(() => openChat(s, "c2"));
    expect(c1Deletes(s)).toHaveLength(from);
    expect(listed()).toBe(true);
    await user(() => openChat(s, "c1"));
    expect(lines("Use tabs.")).toBe(1);
  });

  test("noted a moment ago, then left", async () => {
    const s = await openD({ open: "c1" });
    const from = c1Deletes(s).length;
    await command("/remember Use tabs.");
    await user(() => openChat(s, "c2"));
    expect(c1Deletes(s)).toHaveLength(from);
    expect(listed()).toBe(true);
  });

  test("at the start the daemon's no keeps it, without a word", async () => {
    await openD({ ...withLine(), open: null });
    expect(listed()).toBe(true);
    expect(ASSERT()).toEqual([]);
  });

  test("a refused one is no use of the chat", async () => {
    const s = await openD({ open: "c1", chats: [infoOf("c1"), infoOf("c2")] });
    const from = c1Deletes(s).length;
    failing(s, "pending.add", refuseP("tooLong"));
    await command("/remember x");
    await user(() => {
      edit(box(), "", "deleteContentBackward", [0, box().value.length]);
    });
    await user(() => openChat(s, "c2"));
    expect(c1Deletes(s).slice(from)).toEqual([
      { chatId: "c1", ifUnused: true },
    ]);
  });
});
