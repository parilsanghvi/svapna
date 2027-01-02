// @vitest-environment jsdom
// B1 DR and N: a folder dropped on the window (b1-quick-wins-tests.md T-B1-28 to T-B1-31, T-B1-35, T-B1-36, T-B1-43).
import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { BatchItem } from "../relay/types";
import { must } from "./a4-fixtures";
import {
  type Call,
  type FakeRelay,
  type Setup,
  chatInfo,
  composer,
  conn,
  ev,
  note,
  openChat,
  paste,
  push,
  rpcError,
  settle,
  setup,
  type,
  useComponentEnv,
} from "./harness";
import { UP } from "./o9-fixtures";
import { ASK, CALL, answer, said } from "./ui2-fixtures";

useComponentEnv();

const NEW = "C:\\work\\brand-new";
const KNOWN = "C:\\work\\c2-folder";
const NOT_ONE = "Drop one folder to start a chat in it.";
const SLOW =
  "That folder didn't answer. Check that you can open it, then drop it again.";
const LAYER = "Drop a folder to start a chat, or pictures to add them";

const drag = (over: boolean): BatchItem => ({ kind: "folderDrag", over });
const dropped = (path: string | null, slow = false): BatchItem => ({
  kind: "folderDropped",
  path,
  slow,
});

const layer = (): HTMLElement | null =>
  document.querySelector<HTMLElement>(".drop-layer");
const lines = (): string[] =>
  Array.from(document.querySelectorAll("main .notice")).flatMap((n) =>
    [NOT_ONE, SLOW].filter((t) => n.textContent.includes(t)),
  );
const out = (s: Setup): Call[] =>
  s.fr.calls.filter((c) => c.cmd !== "ack_events");

const CHATS = [
  { ...chatInfo("c1"), workspaceState: "ready" },
  { ...chatInfo("c2"), workspaceState: "ready" },
] as ChatInfo[];

// The daemon makes a chat in the asked folder and lists it.
function makes(fr: FakeRelay): void {
  let made = 0;
  fr.on("chat.create", (p) => {
    made += 1;
    const chatId = `n${String(made)}`;
    fr.chats = [
      ...fr.chats,
      { ...chatInfo(chatId), folder: p.folder as string },
    ];
    return { chatId, projectId: `p-${chatId}` };
  });
}

const DONE = [said("u1"), ...answer("m1", "Yes.")];

async function open(
  events: ChatEvent[] = DONE,
  configure?: (fr: FakeRelay) => void,
): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = CHATS;
    makes(fr);
    fr.on("rules.list", () => ({ state: "ok", hash: null, rules: [] }));
    configure?.(fr);
  });
  await openChat(s, "c1");
  await push(
    s,
    events.map((e, i) => ev("c1", i + 1, e)),
  );
  return s;
}

const asking = (folder = NEW): BatchItem =>
  note("project.ask", {
    askId: "k1",
    folder,
    candidates: [{ projectId: "p1", lastKnownPath: "C:\\old" }],
  });
const asks = (fr: FakeRelay): void => {
  fr.on("chat.create", () => {
    throw rpcError(-32602, "projectAskPending", { askId: "k1" });
  });
};

// What a person and the daemon see of the window now.
function seen(s: Setup) {
  const state = s.store.getSnapshot();
  return {
    calls: out(s).filter((c) => c.cmd !== "pick_folder"),
    open: state.openChatId,
    view: state.mainView.kind,
    page: must(document.querySelector("main")).textContent,
    dialog: document.querySelector("dialog")?.textContent,
    focus: [
      document.activeElement?.tagName,
      document.activeElement?.getAttribute("aria-label"),
    ],
    draft: s.store.draft("c1").spans(),
  };
}

async function pick(s: Setup, path: string): Promise<void> {
  s.fr.folder = path;
  act(() => {
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
  });
  await settle();
}

async function drop(s: Setup, path: string): Promise<void> {
  await push(s, [drag(true)]);
  await push(s, [drag(false), dropped(path)]);
}

describe("T-B1-28 dropping is the same as picking (DR1, N1)", () => {
  const withAsk = async (): Promise<Setup> => {
    const s = await open(DONE, asks);
    await push(s, [asking()]);
    return s;
  };
  const unused = () =>
    open([], (fr) => {
      fr.chats = [{ ...must(CHATS[0]), title: null }, must(CHATS[1])];
    });
  const refused = () =>
    open(DONE, (fr) => {
      fr.on("chat.create", () => {
        throw rpcError(-32602, "folderNotAllowed");
      });
    });
  const drafted = async (): Promise<Setup> => {
    const s = await open();
    type(composer(), "half a ");
    paste(composer(), "thought");
    return s;
  };
  const waiting = () =>
    open([
      said("u1"),
      { type: "taskState", taskId: "t1", state: "running" },
      CALL,
      ASK,
    ]);
  const onPage = (go: (s: Setup) => void) => async (): Promise<Setup> => {
    const s = await open();
    act(() => {
      go(s);
    });
    await settle();
    return s;
  };

  test.each<[string, string, () => Promise<Setup>]>([
    ["a new folder", NEW, () => open()],
    ["a known project's folder", KNOWN, () => open()],
    ["a folder that may be another project", NEW, withAsk],
    ["the unused open chat's folder", "C:\\work\\c1-folder", unused],
    ["a folder the daemon refuses", "C:\\", refused],
    ["a draft in the box", NEW, drafted],
    ["a running task with a card", NEW, waiting],
    [
      "the settings",
      NEW,
      onPage((s) => {
        s.store.openSettings("p-c1");
      }),
    ],
    [
      "the Memory page",
      NEW,
      onPage((s) => {
        s.store.openMemory({ kind: "user" });
      }),
    ],
  ])("%s", async (_, path, ready) => {
    const ends = [];
    for (const way of [pick, drop]) {
      const s = await ready();
      const before = out(s).length;
      await way(s, path);
      ends.push(seen(s));
      const asked = out(s).slice(before);
      expect(
        asked.filter((c) =>
          /send|queue|answer|rules\.add|setMode|resume/i.test(c.method ?? ""),
        ),
      ).toEqual([]);
      cleanup();
    }
    expect(ends[1]).toEqual(ends[0]);
  });

  test("the rows reach what they are named for", async () => {
    const s = await open();
    await drop(s, NEW);
    expect(s.fr.requests("chat.create")).toEqual([{ folder: NEW }]);
    expect(s.store.getSnapshot().openChatId).toBe("n1");
    cleanup();
    const stays = await unused();
    await drop(stays, "C:\\work\\c1-folder");
    expect(stays.fr.requests("chat.create")).toEqual([]);
    expect(stays.store.getSnapshot().openChatId).toBe("c1");
    cleanup();
    await drop(await withAsk(), NEW);
    expect(screen.getByRole("dialog").textContent).toContain(NEW);
  });

  test("twice, the second before the first is answered", async () => {
    const asked = [];
    for (const way of [pick, drop]) {
      const s = await open();
      const held = s.fr.hold("chat.create");
      await way(s, NEW);
      await way(s, NEW);
      held.resolve({ chatId: "c2", projectId: "p-c2" });
      await settle();
      asked.push(s.fr.requests("chat.create"));
      cleanup();
    }
    expect(asked[1]).toEqual(asked[0]);
  });
});

test.each([
  ["something that isn't one folder", false, NOT_ONE],
  ["a folder that didn't answer", true, SLOW],
])("T-B1-29 %s (DR2)", async (_, slow, words) => {
  const s = await open();
  type(composer(), "draft");
  const before = out(s).length;
  await push(s, [drag(true)]);
  await push(s, [drag(false), dropped(null, slow)]);
  await push(s, [dropped(null, slow)]);
  expect(lines()).toEqual([words]);
  expect(out(s)).toHaveLength(before);
  expect(s.store.getSnapshot().openChatId).toBe("c1");
  expect(composer().value).toBe("draft");
  expect(
    Array.from(document.querySelectorAll("[aria-live]")).some((r) =>
      r.textContent.includes(words),
    ),
  ).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
  await settle();
  expect(lines()).toEqual([]);
  await push(s, [dropped(null, !slow)]);
  await push(s, [dropped(null, slow)]);
  expect(lines()).toEqual([words]);
  await push(s, [dropped(NEW)]);
  expect(lines()).toEqual([]);
  expect(s.fr.requests("chat.create")).toEqual([{ folder: NEW }]);
});

describe("T-B1-30 the layer comes and goes (DR3)", () => {
  async function shows(): Promise<Setup> {
    const s = await open();
    act(() => {
      composer().focus();
    });
    type(composer(), "ab");
    act(() => {
      composer().setSelectionRange(1, 1);
    });
    await push(s, [drag(true)]);
    expect(layer()?.textContent).toBe(LAYER);
    return s;
  }

  test.each<[string, BatchItem[]]>([
    ["the drag leaves", [drag(false)]],
    ["a folder is dropped", [drag(false), dropped(NEW)]],
    ["a file is dropped", [drag(false), dropped(null)]],
    ["the drop comes alone", [dropped(null)]],
    ["it came over twice", [drag(true), drag(false)]],
  ])("%s", async (_, items) => {
    const s = await shows();
    await push(s, items);
    expect(layer()).toBeNull();
  });

  test("a pointer that moves means the drag is over", async () => {
    await shows();
    fireEvent.pointerMove(must(layer()));
    await settle();
    expect(layer()).toBeNull();
  });

  test("hidden from the keyboard and screen readers, and typing goes on", async () => {
    await shows();
    const el = must(layer());
    expect(el.getAttribute("aria-hidden")).toBe("true");
    expect(
      el.querySelectorAll("button, a, input, textarea, select, [tabindex]"),
    ).toHaveLength(0);
    expect(document.activeElement).toBe(composer());
    expect(composer().selectionStart).toBe(1);
    type(composer(), "x");
    expect(composer().value).toBe("axb");
    for (const live of document.querySelectorAll("[aria-live]")) {
      expect(live.textContent).not.toContain(LAYER);
    }
  });
});

describe("T-B1-31 not connected, or a dialog is open (DR4)", () => {
  async function ignored(s: Setup): Promise<void> {
    const before = out(s).length;
    for (const item of [dropped(NEW), dropped(null), dropped(null, true)]) {
      await push(s, [drag(true)]);
      expect(layer()).toBeNull();
      await push(s, [drag(false), item]);
      expect(lines()).toEqual([]);
    }
    expect(out(s)).toHaveLength(before);
    expect(s.store.getSnapshot().openChatId).toBe("c1");
  }

  test("reconnecting, and nothing is made up for later", async () => {
    const s = await open();
    await push(s, [conn("reconnecting")]);
    await ignored(s);
    await push(s, [UP]);
    expect(s.fr.requests("chat.create")).toEqual([]);
    expect(lines()).toEqual([]);
    await push(s, [dropped(NEW)]);
    expect(s.fr.requests("chat.create")).toEqual([{ folder: NEW }]);
  });

  test("the daemon died", async () => {
    const s = await open();
    await push(s, [conn("died")]);
    await ignored(s);
  });

  test("the card for a folder that may be another project", async () => {
    const s = await open(DONE, asks);
    await push(s, [asking()]);
    await pick(s, NEW);
    const was = screen.getByRole("dialog").outerHTML;
    await ignored(s);
    expect(screen.getByRole("dialog").outerHTML).toBe(was);
    fireEvent.keyDown(window, { key: "Escape" });
    await settle();
    expect(screen.queryByRole("dialog")).toBeNull();
    await push(s, [drag(true)]);
    expect(layer()).not.toBeNull();
  });

  test("the card that asks for a key", async () => {
    const s = await open(DONE, (fr) => {
      fr.hasKey = false;
    });
    expect(document.querySelector("dialog[open]")).not.toBeNull();
    await ignored(s);
  });

  test("the connection drops during the drag", async () => {
    const s = await open();
    await push(s, [drag(true)]);
    await push(s, [conn("reconnecting")]);
    expect(layer()).toBeNull();
    const before = out(s).length;
    await push(s, [dropped(NEW)]);
    expect(out(s)).toHaveLength(before);
  });

  test("a dialog opens during the drag", async () => {
    const s = await open();
    await push(s, [asking()]);
    const held = s.fr.hold("chat.create");
    await pick(s, NEW);
    await push(s, [drag(true)]);
    expect(layer()).not.toBeNull();
    act(() => {
      held.reject(rpcError(-32602, "projectAskPending", { askId: "k1" }));
    });
    await settle();
    expect(document.querySelector("dialog[open]")).not.toBeNull();
    const before = out(s).length;
    expect(layer()).toBeNull();
    await push(s, [drag(false), dropped(NEW)]);
    expect(out(s)).toHaveLength(before);
  });
});

test("T-B1-35 the page's own drop events start nothing (DR5, N2)", async () => {
  const s = await open();
  const before = out(s).length;
  const html = document.body.innerHTML;
  const data = new DataTransfer();
  data.setData("text/uri-list", "file:///C:/work/evil");
  data.setData("text/plain", "C:\\work\\evil");
  for (const target of [window, document.body, composer()]) {
    for (const name of ["dragenter", "dragover", "drop"]) {
      const event = new Event(name, { bubbles: true, cancelable: true });
      Object.defineProperty(event, "dataTransfer", { value: data });
      act(() => {
        target.dispatchEvent(event);
      });
    }
  }
  await settle();
  expect(out(s)).toHaveLength(before);
  expect(document.body.innerHTML).toBe(html);
});

describe("T-B1-36 odd names are shown as text (N2)", () => {
  test.each([
    "&lt;img src=x onerror=alert(1)&gt;",
    "**bold** [a](http://x)",
    "x".repeat(250),
  ])("%s", async (name) => {
    const s = await open();
    await drop(s, `C:\\work\\${name}`);
    expect(document.querySelector(".chat-path")?.textContent).toBe(
      `C:\\work\\${name}`,
    );
    expect(document.querySelectorAll("img, strong, main a")).toHaveLength(0);
  });

  const TURNED = "C:\\work\\a\u202Etxt.exe";

  test("a mark that turns the text around, in the chat", async () => {
    const s = await open();
    await drop(s, TURNED);
    expect(document.querySelector(".chat-path")?.textContent).toBe(
      "C:\\work\\a<U+202E>txt.exe",
    );
  });

  test("a mark that turns the text around, on the card", async () => {
    const s = await open(DONE, asks);
    await push(s, [asking(TURNED)]);
    await drop(s, TURNED);
    const card = screen.getByRole("dialog").textContent;
    expect(card).toContain("txt.exe");
    expect(card).not.toContain("\u202E");
  });
});

test("T-B1-43 nothing is sent, answered or changed (N1)", async () => {
  const s = await open([
    said("u1", "the last"),
    { type: "taskState", taskId: "t1", state: "running" },
    { type: "modeChanged", mode: "acceptEdits" },
    CALL,
    ASK,
  ]);
  const before = out(s).length;
  const was = must(s.store.getSnapshot().views.c1);
  const mode = s.store.modeOf("c1");
  const el = composer();
  for (const init of [
    { key: "ArrowUp" },
    { key: "z", ctrlKey: true },
    { key: "ArrowUp" },
  ]) {
    act(() => {
      fireEvent.keyDown(el, init);
    });
    await settle();
  }
  expect(el.value).toBe("the last");
  await push(s, [drag(true)]);
  await push(s, [drag(false)]);
  await push(s, [drag(true)]);
  await push(s, [drag(false), dropped(null)]);
  await push(s, [dropped(null, true)]);
  expect(out(s)).toHaveLength(before);
  expect(must(s.store.getSnapshot().views.c1)).toEqual(was);
  expect(s.store.modeOf("c1")).toBe(mode);
  expect(mode).toBe("acceptEdits");
});
