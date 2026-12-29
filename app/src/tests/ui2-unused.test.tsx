// @vitest-environment jsdom
// UI-2 UC: unused chats go when left and at start, and typed text holds one (ui2-stage1-daemon-tests.md U2-74 to U2-81, U2-91 to U2-94, U2-97).
import { act, cleanup } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { WorkspaceState } from "../generated/WorkspaceState";
import { must } from "./a4-fixtures";
import {
  type Deferred,
  type FakeRelay,
  backspace,
  composer,
  conn,
  disconnected,
  ev,
  note,
  paste,
  push,
  queueChanged,
  rpcError,
  settle,
  shownText,
  type,
} from "./harness";
import {
  COPY,
  type Opts,
  type Setup9,
  UP,
  button,
  chatPane,
  chatRow,
  click,
  drafted,
  next,
  o1Info,
  o9Info,
  open9,
  openPage,
  page,
  sent,
  setupCard,
  text,
  useO9Env,
  wsNote,
} from "./o9-fixtures";
import {
  ctrlJ,
  nothingAnswered,
  openId,
  polite,
  press,
  said,
  stateNote,
} from "./ui2-fixtures";

useO9Env(["notify_waiting", "pick_folder"]);

const ALPHA = "C:\\work\\alpha";
const GAMMA = "C:\\work\\gamma";
const DELETED = "This chat was deleted";
const NEW = "New chat Ctrl+N";
const HERE = "New chat in this folder";

const deletes = (s: Setup9) => sent(s, "chat.delete");
const unsubscribed = (s: Setup9) =>
  sent(s, "chat.unsubscribe").map((p) => p.chatId);
const subscribed = (s: Setup9) => sent(s, "chat.subscribe");
const listed = () =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-chat]")).map(
    (el) => el.dataset.chat,
  );
const gone = (chatId: string) => ({ chatId, ifUnused: true });

const nav = () => must(document.querySelector<HTMLElement>("nav.sidebar"));
const newChat = () => click(button(nav(), NEW));

// The daemon makes a chat in the asked folder and lists it; `ids` are the ids it gives, in order.
function makes(fr: FakeRelay, ids: string[], o: Partial<ChatInfo> = {}): void {
  const left = [...ids];
  fr.on("chat.create", (p) => {
    const chatId = must(left.shift());
    const folder = p.folder as string;
    fr.chats = [
      ...fr.chats,
      {
        ...o9Info("c1"),
        chatId,
        folder,
        projectPath: folder,
        projectId: folder === GAMMA ? "p3" : "p1",
        ...o,
      },
    ];
    return { chatId, projectId: "p1", mode: "ask" };
  });
}

const USED = [o9Info("c2"), o9Info("c3")];

// A window with c2 and c3, both used, and c1 made by New chat in alpha and open.
async function withNew(
  o: Partial<ChatInfo> = {},
  opts: Opts = {},
): Promise<Setup9> {
  const s = await open9({
    chats: USED,
    open: null,
    ...opts,
    configure: (fr, srv) => {
      fr.folder = ALPHA;
      makes(fr, ["c1", "n2", "n3", "n4"], o);
      opts.configure?.(fr, srv);
    },
  });
  await newChat();
  expect(openId(s)).toBe("c1");
  expect(deletes(s)).toEqual([]);
  return s;
}

const open = (chatId: string) => click(chatRow(chatId));

describe("U2-74 leaving an unused chat (UC2, UC5)", () => {
  const LEAVES: [string, (s: Setup9) => Promise<unknown>][] = [
    ["a click on another chat", () => open("c2")],
    [
      "Ctrl+J",
      async (s) => {
        await push(s, [stateNote("c2", "running", 17, { pendingAsk: true })]);
        await ctrlJ(document.body);
      },
    ],
    [
      "the count beside the hidden sidebar's button",
      async (s) => {
        await push(s, [stateNote("c2", "running", 17, { pendingAsk: true })]);
        await press("b", { ctrlKey: true }, document.body);
        await click(
          must(
            Array.from(document.querySelectorAll("button")).find((b) =>
              text(b).endsWith("chat waiting on you"),
            ),
          ),
        );
      },
    ],
    [
      "settings, then another chat",
      async () => {
        await openPage("alpha");
        await open("c2");
      },
    ],
    [
      "another project's settings, then another chat",
      async () => {
        await openPage("beta");
        await open("c2");
      },
    ],
  ];

  test.each(LEAVES)("%s: one delete", async (_, leave) => {
    const s = await withNew();
    await leave(s);
    expect(openId(s)).toBe("c2");
    expect(deletes(s)).toEqual([gone("c1")]);
    expect(unsubscribed(s)).toContain("c1");
    nothingAnswered(s);
  });

  test("New chat in another folder: one, once the new chat is open", async () => {
    const s = await withNew();
    s.fr.folder = GAMMA;
    const made = s.fr.hold("chat.create");
    await newChat();
    expect(deletes(s)).toEqual([]);
    s.fr.chats = [
      ...s.fr.chats,
      { ...o9Info("c3"), chatId: "n9", title: null },
    ];
    made.resolve({ chatId: "n9", projectId: "p2", mode: "ask" });
    await settle();
    expect(openId(s)).toBe("n9");
    expect(deletes(s)).toEqual([gone("c1")]);
    const order = s.fr.calls.map((c) => c.method);
    expect(order.lastIndexOf("chat.delete")).toBeGreaterThan(
      order.lastIndexOf("chat.create"),
    );
  });

  test("a cancelled picker, a refused new chat, settings and back: none", async () => {
    const s = await withNew();
    s.fr.folder = null;
    await newChat();
    s.fr.folder = GAMMA;
    s.fr.on("chat.create", () => {
      throw rpcError(-32602, "folderNotFound");
    });
    await newChat();
    await openPage("alpha");
    await click(button(page(), COPY.SP1));
    expect(openId(s)).toBe("c1");
    expect(composer().disabled).toBe(false);
    expect(deletes(s)).toEqual([]);
  });

  test("Set up on the setup card: the chat stays to return to", async () => {
    const s = await withNew(
      {},
      {
        configure: (fr) => {
          fr.on("onboarding.start", () => {
            fr.chats = [...fr.chats, o1Info({ state: "running", lastSeq: 0 })];
            return { chatId: "o1", projectId: "p1" };
          });
          fr.on("chat.delete", () => ({ deleted: false, cloneDeleted: false }));
        },
      },
    );
    await click(button(must(setupCard()), COPY.C3[0]));
    expect(openId(s)).toBe("o1");
    expect(listed()).toContain("c1");
    await open("c1");
    expect(openId(s)).toBe("c1");
    expect(composer().disabled).toBe(false);
    type(composer(), "hello");
    expect(composer().value).toBe("hello");
  });

  test("the draft form, then another chat: one", async () => {
    const s = await withNew(
      {},
      {
        chats: [...USED, o1Info()],
        stored: { o1: drafted() },
      },
    );
    await click(button(must(setupCard()), COPY.C5[1]));
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("alpha"));
    expect(deletes(s)).toEqual([]);
    await open("c2");
    expect(deletes(s)).toEqual([gone("c1")]);
  });

  test("a reconnect, the chat deleted elsewhere, the window closed: none", async () => {
    const s = await withNew();
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    expect(deletes(s)).toEqual([]);
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    await open("c2");
    expect(deletes(s)).toEqual([]);
    next();
    const t = await withNew();
    cleanup();
    await settle();
    expect(deletes(t)).toEqual([]);
  });

  test("left while disconnected: none, also not after the reconnect", async () => {
    const s = await withNew();
    await push(s, [conn("reconnecting")]);
    await open("c2");
    expect(openId(s)).toBe("c2");
    await push(s, [UP]);
    expect(deletes(s)).toEqual([]);
    expect(listed()).toContain("c1");
  });

  test("the new view doesn't wait for the answer", async () => {
    const s = await withNew();
    const d = s.fr.hold("chat.delete");
    await open("c2");
    expect(openId(s)).toBe("c2");
    expect(composer().disabled).toBe(false);
    type(composer(), "on we go");
    expect(composer().value).toBe("on we go");
    d.resolve({ deleted: true, cloneDeleted: true });
    await settle();
    expect(listed()).toEqual(expect.not.arrayContaining(["c1"]));
    expect(composer().value).toBe("on we go");
  });
});

const CHIP = Array.from({ length: 60 }, (_, i) => `line ${String(i)}`).join(
  "\n",
);

async function failedSend(s: Setup9, words = "try me"): Promise<void> {
  type(composer(), words);
  const d = s.fr.hold("chat.send");
  await press("Enter", {}, composer());
  expect(sent(s, "chat.send")).toHaveLength(1);
  d.reject(rpcError(-32602, "commitFailed"));
  await settle();
  expect(composer().value).toBe(words);
}

describe("U2-75 not unused (UC1)", () => {
  test.each<[string, (s: Setup9) => Promise<unknown>]>([
    ["a message", (s) => push(s, [ev("c1", 1, said("u1"))])],
    [
      "a title",
      (s) => push(s, [stateNote("c1", "idle", 1, { title: "a title" })]),
    ],
    ["a run going", (s) => push(s, [stateNote("c1", "running", 1)])],
    [
      "a queued message",
      (s) =>
        push(s, [
          queueChanged(
            "c1",
            [{ queueId: "q1", spans: [{ text: "later", origin: "typed" }] }],
            [],
          ),
        ]),
    ],
    [
      "a send in flight",
      async (s) => {
        type(composer(), "hello");
        s.fr.hold("chat.send");
        await press("Enter", {}, composer());
        expect(sent(s, "chat.send")).toHaveLength(1);
      },
    ],
  ])("%s", async (_, happens) => {
    const s = await withNew();
    await happens(s);
    await open("c2");
    expect(openId(s)).toBe("c2");
    expect(deletes(s)).toEqual([]);
  });

  test.each<[string, (s: Setup9) => unknown]>([
    [
      "one letter",
      () => {
        type(composer(), "a");
      },
    ],
    [
      "one space",
      () => {
        type(composer(), " ");
      },
    ],
    [
      "a pasted chip",
      () => {
        paste(composer(), CHIP);
      },
    ],
    ["a failed send's text", (s) => failedSend(s)],
    [
      "text, then settings",
      async () => {
        type(composer(), "half");
        await openPage("alpha");
      },
    ],
  ])("%s, which is there on return", async (_, happens) => {
    const s = await withNew();
    await happens(s);
    const was = s.store.draft("c1").display();
    expect(was).not.toBe("");
    await open("c2");
    expect(deletes(s)).toEqual([]);
    await open("c1");
    expect(composer().value).toBe(was);
  });

  test("an onboarding chat", async () => {
    const s = await open9({
      chats: [...USED, o1Info({ lastSeq: 0 })],
      open: null,
    });
    await open("o1");
    await open("c2");
    expect(deletes(s)).toEqual([]);
  });

  test("a chat whose history still loads", async () => {
    const s = await withNew();
    s.fr.hold("chat.subscribe");
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    await open("c2");
    expect(deletes(s)).toEqual([]);
  });

  test("text typed and cleared, or only a mode change, is unused still", async () => {
    const s = await withNew();
    type(composer(), "ab");
    backspace(composer());
    backspace(composer());
    expect(composer().value).toBe("");
    await open("c2");
    expect(deletes(s)).toEqual([gone("c1")]);
    next();
    const t = await withNew();
    await push(t, [
      ev("c1", 1, { type: "modeChanged", mode: "acceptEdits" }),
      stateNote("c1", "idle", 1),
    ]);
    await open("c2");
    expect(deletes(t)).toEqual([gone("c1")]);
  });
});

const plain = (chatId: string, o: Partial<ChatInfo> = {}): ChatInfo => ({
  ...o9Info("c1"),
  chatId,
  ...o,
});

describe("U2-76 at app start (UC2)", () => {
  const chats = () => [
    plain("a"),
    plain("f"),
    plain("b", { lastSeq: 1 }),
    plain("t", { title: "a title" }),
    plain("d", { kind: "onboarding" }),
    plain("e", { state: "running" }),
    ...USED,
  ];

  test("the first list's unused chats but the one opened, once, with nothing read to find out", async () => {
    let first: Deferred<unknown> | undefined;
    const s = await open9({
      chats: chats(),
      open: null,
      configure: (fr) => {
        fr.on("chat.delete", () => ({ deleted: false, cloneDeleted: false }));
        first = fr.hold("chat.delete");
      },
    });
    expect(deletes(s)).toEqual([gone("a")]);
    await open("f");
    must(first).resolve({ deleted: false, cloneDeleted: false });
    await settle();
    expect(deletes(s)).toEqual([gone("a"), gone("b")]);
    expect(subscribed(s).map((p) => p.chatId)).toEqual(["f"]);
    expect(s.fr.requests("chat.get")).toEqual([]);
    await act(async () => {
      await s.store.loadList(false);
    });
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    await push(s, [conn("died")]);
    await push(s, [UP]);
    expect(sent(s, "chat.list").length).toBeGreaterThan(3);
    expect(deletes(s)).toHaveLength(2);
    expect(listed()).toEqual(expect.arrayContaining(["a", "b", "f"]));
  });

  test("when the first list fails, the first that succeeds counts", async () => {
    const s = await open9({
      chats: [plain("a"), ...USED],
      open: null,
      configure: (fr) => {
        fr.hold("chat.list").reject(rpcError(-32603));
      },
    });
    expect(deletes(s)).toEqual([]);
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    expect(deletes(s)).toEqual([gone("a")]);
  });
});

describe("U2-94 one after another (UC2)", () => {
  const KEPT = { deleted: false, cloneDeleted: false };
  const ids = ["u1", "u2", "u3", "u4", "u5"];

  async function five(): Promise<[Setup9, Deferred<unknown>[]]> {
    let held: Deferred<unknown>[] = [];
    const s = await open9({
      chats: [...ids.map((id) => plain(id)), ...USED],
      open: null,
      configure: (fr) => {
        held = Array.from({ length: 6 }, () => fr.hold("chat.delete"));
        for (const d of held) {
          d.promise.catch(() => undefined);
        }
      },
    });
    return [s, held];
  }
  const asked = (s: Setup9) => deletes(s).map((p) => p.chatId);

  test("the window is drawn and works meanwhile; each answer, a no and an error too, lets the next one go", async () => {
    const [s, held] = await five();
    expect(asked(s)).toEqual(["u1"]);
    expect(listed()).toEqual(expect.arrayContaining([...ids, "c2"]));
    expect(document.querySelector(".start")).not.toBeNull();
    await open("c2");
    type(composer(), "hello");
    expect(composer().value).toBe("hello");
    expect(asked(s)).toEqual(["u1"]);
    held[0]?.resolve(KEPT);
    await settle();
    expect(asked(s)).toEqual(ids.slice(0, 2));
    held[1]?.reject(rpcError(-32603));
    await settle();
    expect(asked(s)).toEqual(ids.slice(0, 3));
    held[2]?.resolve({ deleted: true, cloneDeleted: true });
    await settle();
    expect(asked(s)).toEqual(ids.slice(0, 4));
    held[3]?.resolve(KEPT);
    held[4]?.resolve(KEPT);
    await settle();
    expect(asked(s)).toEqual(ids);
    expect(listed()).not.toContain("u3");
    expect(composer().value).toBe("hello");
  });

  test("one opened and typed in, one open and one with a title are not sent; leaving the open one sends its own", async () => {
    const [s, held] = await five();
    await open("u2");
    type(composer(), "keep me");
    await open("u3");
    await push(s, [stateNote("u4", "idle", 1, { title: "a title" })]);
    held[0]?.resolve(KEPT);
    await settle();
    expect(asked(s)).toEqual(["u1", "u5"]);
    held[1]?.resolve(KEPT);
    await settle();
    await open("c2");
    expect(asked(s)).toEqual(["u1", "u5", "u3"]);
    held[2]?.resolve(KEPT);
    await settle();
    expect(asked(s)).toEqual(["u1", "u5", "u3"]);
  });

  test.each([
    ["the window hears of the drop first", true],
    ["the unanswered call fails first", false],
  ])("the connection drops after the second: %s", async (_, dropFirst) => {
    const [s, held] = await five();
    held[0]?.resolve(KEPT);
    await settle();
    expect(asked(s)).toEqual(["u1", "u2"]);
    if (dropFirst) {
      await push(s, [conn("reconnecting")]);
    }
    held[1]?.reject(disconnected());
    await settle();
    await push(s, [conn("reconnecting")]);
    for (const d of held.slice(2)) {
      d.reject(disconnected());
    }
    await settle();
    await push(s, [UP]);
    await settle();
    expect(asked(s)).toEqual(["u1", "u2"]);
  });
});

// The daemon's own answer (UC5): alpha keeps its unused chats while it has an onboarding chat and no settings.
function daemonDecides(o: Opts = {}): Promise<Setup9> {
  return open9({
    chats: [
      plain("c1"),
      plain("c4"),
      o9Info("c2"),
      o9Info("c3", { title: null, lastSeq: 0 }),
      { ...o9Info("c3"), chatId: "c5" },
      o1Info(),
    ],
    stored: { o1: drafted() },
    open: null,
    ...o,
    configure: (fr, srv) => {
      fr.on("chat.delete", (p) => {
        const chat = fr.chats.find((c) => c.chatId === p.chatId);
        const waits =
          chat?.projectId === "p1" && srv.configs.p1?.status.exists === false;
        if (chat === undefined || waits) {
          return { deleted: false, cloneDeleted: false };
        }
        fr.chats = fr.chats.filter((c) => c !== chat);
        fr.push([note("chat.deleted", { chatId: chat.chatId })]);
        return { deleted: true, cloneDeleted: true };
      });
      o.configure?.(fr, srv);
    },
  });
}

describe("U2-77 while a project is being set up (UC5)", () => {
  // The draft form offers Skip, not Close, to a project with no settings (O9 F9).
  test.each([
    ["Skip, which returns to one", COPY.F9[1], true],
    ["Accept", COPY.F9[0], false],
  ])("its unused chats stay until %s", async (_, answer, returns) => {
    const s = await daemonDecides();
    expect(listed()).toEqual(expect.arrayContaining(["c1", "c4", "c2", "o1"]));
    expect(listed()).not.toContain("c3");
    await open("c1");
    await open("c2");
    expect(listed()).toEqual(expect.arrayContaining(["c1", "c4"]));
    await open("c1");
    expect(composer().disabled).toBe(false);
    await click(button(must(setupCard()), COPY.C5[1]));
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("alpha"));
    await click(button(page(), answer));
    expect(sent(s, "projectConfig.set")).toHaveLength(1);
    expect(openId(s)).toBe("c1");
    expect(document.querySelector(".composer textarea") !== null).toBe(returns);
    await open("c2");
    expect(listed()).not.toContain("c1");
    expect(listed()).toContain("c4");
    expect(shownText()).not.toContain(DELETED);
  });
});

describe("U2-78 New chat in the same folder (UC2)", () => {
  const inMenu = async () => {
    await click(must(chatRow("c1").parentElement?.querySelector(".row-more")));
    const item = must(
      Array.from(
        document.querySelectorAll<HTMLElement>('[role="menuitem"]'),
      ).find((el) => text(el).startsWith(HERE)),
    );
    await click(item);
  };
  const WAYS: [string, (s: Setup9) => Promise<unknown>][] = [
    [
      "the header's +",
      () => click(button(chatPane(), "Another chat in this folder")),
    ],
    ["the group's +", () => click(button(nav(), "New chat in alpha"))],
    ["the row's menu", inMenu],
    [
      "Ctrl+Shift+N",
      () => press("N", { ctrlKey: true, shiftKey: true }, document.body),
    ],
    ["the picker", newChat],
    [
      "the picker, in another letter case",
      (s) => {
        s.fr.folder = "c:\\WORK\\Alpha";
        return newChat();
      },
    ],
    [
      "the picker, with a last slash",
      (s) => {
        s.fr.folder = `${ALPHA}\\`;
        return newChat();
      },
    ],
  ];
  const created = (s: Setup9) => sent(s, "chat.create").length;

  for (const state of ["ready", "preparing"] as WorkspaceState[]) {
    test.each(WAYS)(`%s stays on it, its copy ${state}`, async (_, go) => {
      const s = await withNew({ workspaceState: state, mode: "acceptEdits" });
      await go(s);
      expect(openId(s)).toBe("c1");
      expect(created(s)).toBe(1);
      expect(deletes(s)).toEqual([]);
      expect(unsubscribed(s)).toEqual([]);
      expect(text(document.querySelector("button.mode"))).toBe("Accept edits");
      nothingAnswered(s);
    });
  }

  test.each<WorkspaceState>(["failed", "readOnly"])(
    "a copy that is %s: a new chat, then the old one's delete",
    async (state) => {
      for (const [name, go] of WAYS.slice(0, 5)) {
        const s = await withNew({ workspaceState: state });
        await go(s);
        expect(created(s), name).toBe(2);
        expect(openId(s), name).toBe("n2");
        expect(deletes(s), name).toEqual([gone("c1")]);
        next();
      }
    },
  );

  test("typed text or a message: a new chat, and the old one stays", async () => {
    for (const used of [
      () => {
        type(composer(), "x");
        return Promise.resolve();
      },
      (s: Setup9) => push(s, [ev("c1", 1, said("u1"))]),
    ]) {
      const s = await withNew();
      await used(s);
      await click(button(chatPane(), "Another chat in this folder"));
      expect(created(s)).toBe(2);
      expect(openId(s)).toBe("n2");
      expect(deletes(s)).toEqual([]);
      expect(listed()).toContain("c1");
      next();
    }
  });

  test("another folder of the same repo: a new chat, then the old one's delete", async () => {
    const s = await withNew();
    s.fr.folder = "C:\\work\\alpha-two";
    await newChat();
    expect(created(s)).toBe(2);
    expect(openId(s)).toBe("n2");
    expect(deletes(s)).toEqual([gone("c1")]);
  });

  test("an unused chat that isn't the open one is not gone back to", async () => {
    const s = await withNew();
    await open("c2");
    await click(button(nav(), "New chat in alpha"));
    expect(created(s)).toBe(2);
    expect(openId(s)).toBe("n2");
  });
});

describe("U2-79 whatever the answer, nothing is said (UC6)", () => {
  const answers: [
    string,
    (d: Deferred<unknown>, s: Setup9) => unknown,
    boolean,
  ][] = [
    [
      "true, the note first",
      async (d, s) => {
        await push(s, [note("chat.deleted", { chatId: "c1" })]);
        d.resolve({ deleted: true, cloneDeleted: false });
      },
      true,
    ],
    [
      "true, the note after",
      async (d, s) => {
        d.resolve({ deleted: true, cloneDeleted: true });
        await settle();
        await push(s, [note("chat.deleted", { chatId: "c1" })]);
      },
      true,
    ],
    [
      "false",
      (d) => {
        d.resolve({ deleted: false, cloneDeleted: false });
      },
      false,
    ],
    [
      "an error",
      (d) => {
        d.reject(rpcError(-32603, "shuttingDown"));
      },
      false,
    ],
    ["no answer", () => undefined, false],
    [
      "a dropped connection",
      async (d, s) => {
        await push(s, [conn("reconnecting")]);
        d.reject(disconnected());
        await settle();
        await push(s, [UP]);
      },
      false,
    ],
  ];

  test.each(answers)("%s", async (_, answers1, goes) => {
    const s = await withNew();
    const d = s.fr.hold("chat.delete");
    await open("c2");
    const heard = polite();
    const main = () => text(document.querySelector(".main"));
    const was = main();
    await answers1(d, s);
    await settle();
    expect(listed().filter((id) => id === "c1")).toHaveLength(goes ? 0 : 1);
    expect(main()).toBe(was);
    expect(document.querySelector("dialog[open]")).toBeNull();
    expect(document.querySelector('[role="alert"]')?.textContent).toBe("");
    expect(heard).toEqual([]);
    expect(shownText()).not.toContain(DELETED);
    expect(shownText()).not.toContain("finishes deleting");
    expect(deletes(s)).toHaveLength(1);
    expect(openId(s)).toBe("c2");
  });
});

describe("U2-80 going back at once (UC6)", () => {
  // c1 open again with its own delete unanswered.
  async function back(): Promise<[Setup9, Deferred<unknown>]> {
    const s = await withNew();
    const d = s.fr.hold("chat.delete");
    await open("c2");
    expect(composer().disabled).toBe(false);
    await open("c1");
    expect(openId(s)).toBe("c1");
    return [s, d];
  }

  async function atStart(): Promise<[Setup9, Deferred<unknown>]> {
    let d: Deferred<unknown> | undefined;
    const s = await open9({
      chats: [plain("c1"), ...USED],
      open: null,
      configure: (fr) => {
        d = fr.hold("chat.delete");
      },
    });
    expect(deletes(s)).toEqual([gone("c1")]);
    await open("c1");
    return [s, must(d)];
  }

  const FROM: [string, typeof back][] = [
    ["left and opened again", back],
    ["opened while its start-up delete is out", atStart],
  ];

  test.each(FROM)("%s: nothing can be typed or sent", async (_, go) => {
    const [s] = await go();
    expect(composer().disabled).toBe(true);
    expect(button(chatPane(), "Send").disabled).toBe(true);
    await press("Enter", {}, composer());
    expect(sent(s, "chat.send")).toEqual([]);
    await open("c2");
    expect(composer().disabled).toBe(false);
  });

  for (const [from, go] of FROM) {
    test.each<[string, (d: Deferred<unknown>, s: Setup9) => unknown]>([
      [
        "false",
        (d) => {
          d.resolve({ deleted: false, cloneDeleted: false });
        },
      ],
      [
        "an error",
        (d) => {
          d.reject(rpcError(-32603));
        },
      ],
      [
        "a drop and a reconnect",
        async (d, s) => {
          await push(s, [conn("reconnecting")]);
          d.reject(disconnected());
          await settle();
          await push(s, [UP]);
        },
      ],
    ])(`${from}, then %s: the composer works, empty`, async (_, ends) => {
      const [s, d] = await go();
      await ends(d, s);
      await settle();
      expect(openId(s)).toBe("c1");
      expect(composer().disabled).toBe(false);
      expect(composer().value).toBe("");
      type(composer(), "hello");
      await press("Enter", {}, composer());
      expect(sent(s, "chat.send")).toHaveLength(1);
      expect(deletes(s)).toHaveLength(1);
    });

    test.each([
      ["the note first", true],
      ["the answer first", false],
    ])(`${from}, then it goes, %s: P2.6 X4's view`, async (_, noteFirst) => {
      const [s, d] = await go();
      const steps = [
        () => push(s, [note("chat.deleted", { chatId: "c1" })]),
        async () => {
          d.resolve({ deleted: true, cloneDeleted: true });
          await settle();
        },
      ];
      for (const step of noteFirst ? steps : steps.reverse()) {
        await step();
      }
      const before = subscribed(s).length;
      expect(listed()).not.toContain("c1");
      expect(text(document.querySelector(".main"))).toContain(DELETED);
      expect(document.querySelector(".composer textarea")).toBeNull();
      await push(s, [conn("reconnecting")]);
      await push(s, [UP]);
      expect(
        subscribed(s)
          .slice(before)
          .map((p) => p.chatId),
      ).not.toContain("c1");
      expect(document.querySelector('[role="alert"]')?.textContent).toBe("");
    });
  }

  test("its own subscribe answered unknownChat shows no error", async () => {
    const s = await withNew();
    const d = s.fr.hold("chat.delete");
    await open("c2");
    s.fr.hold("chat.subscribe").reject(rpcError(-32602, "unknownChat"));
    await open("c1");
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    d.resolve({ deleted: true, cloneDeleted: true });
    await settle();
    expect(document.querySelector('[role="alert"]')?.textContent).toBe("");
    expect(document.querySelector(".banner")).toBeNull();
    expect(document.querySelector(".composer-error")).toBeNull();
    expect(listed()).not.toContain("c1");
  });
});

describe("U2-91 typed text holds the chat (UC7)", () => {
  const HOLDS: [string, (s: Setup9) => unknown][] = [
    [
      "a letter",
      () => {
        type(composer(), "a");
      },
    ],
    [
      "a space",
      () => {
        type(composer(), " ");
      },
    ],
    [
      "a pasted chip",
      () => {
        paste(composer(), CHIP);
      },
    ],
    ["a failed send's text", (s) => failedSend(s)],
  ];

  test.each(HOLDS)("%s", async (_, fill) => {
    const GOES: [() => Promise<unknown>, string][] = [
      [() => open("c2"), "c2"],
      [
        async () => {
          await openPage("beta");
          await open("c2");
        },
        "c2",
      ],
      [newChat, "n2"],
    ];
    for (const [go, to] of GOES) {
      const s = await withNew();
      await fill(s);
      const was = s.store.draft("c1").display();
      s.fr.folder = GAMMA;
      await go();
      expect(openId(s)).toBe(to);
      expect(unsubscribed(s)).toEqual([]);
      expect(deletes(s)).toEqual([]);
      await open("c1");
      expect(composer().value).toBe(was);
      next();
    }
  });

  test("three at once", async () => {
    const s = await withNew();
    type(composer(), "one");
    for (const [folder, words] of [
      [GAMMA, "two"],
      ["C:\\work\\delta", "three"],
    ] as const) {
      s.fr.folder = folder;
      await newChat();
      type(composer(), words);
    }
    await open("c2");
    expect(unsubscribed(s)).toEqual([]);
    expect(deletes(s)).toEqual([]);
    for (const [chatId, words] of [
      ["c1", "one"],
      ["n2", "two"],
      ["n3", "three"],
    ] as const) {
      await open(chatId);
      expect(composer().value).toBe(words);
    }
    expect(unsubscribed(s)).toEqual(["c2"]);
  });

  test("a used chat is unsubscribed on leaving, typed text or not", async () => {
    for (const typed of [true, false]) {
      for (const used of [
        ev("c1", 1, said("u1")),
        stateNote("c1", "running", 1),
      ]) {
        const s = await withNew();
        await push(s, [used]);
        if (typed) {
          type(composer(), "x");
        }
        await open("c2");
        expect(unsubscribed(s)).toEqual(["c1"]);
        expect(deletes(s)).toEqual([]);
        next();
      }
    }
    const s = await open9({
      chats: [...USED, o1Info({ lastSeq: 0 })],
      open: null,
    });
    await open("o1");
    await open("c2");
    expect(unsubscribed(s)).toEqual(["o1"]);
  });
});

describe("U2-92 what ends the hold (UC7)", () => {
  async function held(): Promise<Setup9> {
    const s = await withNew();
    type(composer(), "keep me");
    await open("c2");
    expect(unsubscribed(s)).toEqual([]);
    return s;
  }
  const mode = (seq: number, to: string) => [
    ev("c1", seq, { type: "modeChanged", mode: to } as ChatEvent),
    stateNote("c1", "idle", seq, {}),
  ];

  test("another window's mode changes: still held, and on return the new mode, no row twice", async () => {
    const s = await held();
    await push(s, mode(1, "ask"));
    await push(s, mode(2, "acceptEdits"));
    expect(unsubscribed(s)).toEqual([]);
    await open("c1");
    expect(text(document.querySelector("button.mode"))).toBe("Accept edits");
    expect(composer().value).toBe("keep me");
    await push(s, [ev("c1", 2, said("u0")), ev("c1", 3, said("u1", "ZqOnce"))]);
    expect(text(chatPane()).split("ZqOnce")).toHaveLength(2);
    expect(text(chatPane())).not.toContain("message u0");
  });

  test("its copy is ready, or failed: still held", async () => {
    for (const state of ["ready", "failed"] as const) {
      const s = await held();
      await push(s, [wsNote("c1", { state })]);
      expect(unsubscribed(s)).toEqual([]);
      expect(deletes(s)).toEqual([]);
      next();
    }
  });

  test("another window's message: one unsubscribe, no delete, and the text is there on return", async () => {
    const s = await held();
    await push(s, [
      stateNote("c1", "running", 1, { title: "hello" }),
      ev("c1", 1, said("u1")),
    ]);
    expect(unsubscribed(s)).toEqual(["c1"]);
    expect(deletes(s)).toEqual([]);
    await open("c1");
    expect(composer().value).toBe("keep me");
  });

  test("back, the text cleared, away: one unsubscribe and one delete", async () => {
    const s = await held();
    await open("c1");
    while (composer().value !== "") {
      backspace(composer());
    }
    await open("c2");
    expect(unsubscribed(s).filter((id) => id === "c1")).toHaveLength(1);
    expect(deletes(s)).toEqual([gone("c1")]);
  });

  test("back, the text sent, away: one unsubscribe, no delete", async () => {
    const s = await held();
    await open("c1");
    await press("Enter", {}, composer());
    expect(sent(s, "chat.send")).toHaveLength(1);
    await push(s, [
      ev("c1", 1, said("u1", "keep me")),
      stateNote("c1", "running", 1, { title: "keep me" }),
    ]);
    await open("c2");
    expect(unsubscribed(s).filter((id) => id === "c1")).toHaveLength(1);
    expect(deletes(s)).toEqual([]);
  });

  test("it is deleted: the row goes, and nothing subscribes to it again", async () => {
    const s = await held();
    const before = subscribed(s).length;
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    expect(listed()).not.toContain("c1");
    s.fr.chats = s.fr.chats.filter((c) => c.chatId !== "c1");
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    expect(
      subscribed(s)
        .slice(before)
        .map((p) => p.chatId),
    ).toEqual(["c2"]);
    expect(deletes(s)).toEqual([]);
  });
});

describe("U2-93 after a reconnect (UC7, P1.6 S9)", () => {
  // c2 open; c1 and n2 held; c3 left with a message in it and text typed.
  async function two(): Promise<Setup9> {
    const s = await withNew();
    type(composer(), "one");
    s.fr.folder = GAMMA;
    await newChat();
    type(composer(), "two");
    await push(s, [ev("n2", 1, { type: "modeChanged", mode: "ask" })]);
    await open("c3");
    await push(s, [ev("c3", 17, said("u1"))]);
    type(composer(), "three");
    await open("c2");
    return s;
  }
  const since = (s: Setup9, from: number) =>
    subscribed(s)
      .slice(from)
      .sort((a, b) => String(a.chatId).localeCompare(String(b.chatId)));

  test("the open chat and the held ones, each once from its last seq, every time", async () => {
    const s = await two();
    for (let i = 0; i < 2; i += 1) {
      const from = subscribed(s).length;
      await push(s, [conn("reconnecting")]);
      await push(s, [UP]);
      expect(since(s, from)).toEqual([
        { chatId: "c1", afterSeq: 0 },
        { chatId: "c2", afterSeq: 0 },
        { chatId: "n2", afterSeq: 1 },
      ]);
    }
    expect(deletes(s)).toEqual([]);
    const from = subscribed(s).length;
    await push(s, [
      note("chat.subscriptionEnded", { chatId: "c1", reason: "slowConsumer" }),
    ]);
    expect(since(s, from)).toEqual([{ chatId: "c1", afterSeq: 0 }]);
  });

  test("a held chat that got a title meanwhile ends up not subscribed", async () => {
    const s = await two();
    s.fr.chats = s.fr.chats.map((c) =>
      c.chatId === "n2" ? { ...c, title: "a title", lastSeq: 5 } : c,
    );
    const from = s.fr.calls.length;
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    const last = s.fr.calls
      .slice(from)
      .filter(
        (c) =>
          (c.params as { chatId?: string } | undefined)?.chatId === "n2" &&
          (c.method ?? "").endsWith("subscribe"),
      );
    expect(last.at(-1)?.method ?? "chat.unsubscribe").toBe("chat.unsubscribe");
    expect(deletes(s)).toEqual([]);
  });
});

describe("U2-97 left while its first message is being sent (UC7)", () => {
  const WORDS = "first words";
  const ofC1 = (s: Setup9, m: "chat.subscribe" | "chat.unsubscribe") =>
    sent(s, m).filter((p) => p.chatId === "c1").length;

  // c2 open; c1's first send unanswered.
  async function left(): Promise<[Setup9, Deferred<unknown>]> {
    const s = await withNew();
    type(composer(), WORDS);
    const d = s.fr.hold("chat.send");
    d.promise.catch(() => undefined);
    await press("Enter", {}, composer());
    await open("c2");
    expect(openId(s)).toBe("c2");
    held(s);
    return [s, d];
  }
  function held(s: Setup9): void {
    expect(ofC1(s, "chat.unsubscribe")).toBe(0);
    expect(deletes(s)).toEqual([]);
    expect(sent(s, "chat.send")).toHaveLength(1);
  }
  function letGo(s: Setup9): void {
    expect(ofC1(s, "chat.unsubscribe")).toBe(1);
    expect(deletes(s)).toEqual([]);
    expect(sent(s, "chat.send")).toHaveLength(1);
  }
  const fails = async (d: Deferred<unknown>) => {
    d.reject(rpcError(-32602, "commitFailed"));
    await settle();
  };
  const works = async (d: Deferred<unknown>) => {
    d.resolve({ messageId: "u1" });
    await settle();
  };
  const stored = (s: Setup9) =>
    push(s, [
      ev("c1", 1, said("u1", WORDS)),
      stateNote("c1", "running", 1, { title: WORDS }),
    ]);

  test("the send fails: still held, the text is back, and clearing it ends the hold", async () => {
    const [s, d] = await left();
    await fails(d);
    held(s);
    await open("c1");
    expect(composer().value).toBe(WORDS);
    held(s);
    while (composer().value !== "") {
      backspace(composer());
    }
    await open("c2");
    expect(ofC1(s, "chat.unsubscribe")).toBe(1);
    expect(deletes(s)).toEqual([gone("c1")]);
  });

  test.each([
    ["before", true],
    ["after", false],
  ])(
    "the send works, the message %s the answer: one unsubscribe, no delete",
    async (_, first) => {
      const [s, d] = await left();
      if (first) {
        await stored(s);
        await works(d);
      } else {
        await works(d);
        await stored(s);
      }
      letGo(s);
      await open("c1");
      expect(composer().value).toBe("");
      letGo(s);
    },
  );

  const drops = async (s: Setup9, d: Deferred<unknown>, heard: boolean) => {
    if (heard) {
      await push(s, [conn("reconnecting")]);
      d.reject(disconnected());
      await settle();
    } else {
      d.reject(disconnected());
      await settle();
      await push(s, [conn("reconnecting")]);
    }
  };
  const ORDER: [string, boolean][] = [
    ["the window hears of the drop first", true],
    ["the unanswered send fails first", false],
  ];

  test.each(ORDER)(
    "the connection drops, the message not stored, %s: held again after the reconnect",
    async (_, heard) => {
      const [s, d] = await left();
      await drops(s, d, heard);
      const before = ofC1(s, "chat.subscribe");
      await push(s, [UP]);
      await settle();
      expect(ofC1(s, "chat.subscribe")).toBe(before + 1);
      held(s);
      await open("c1");
      expect(composer().value).toBe(WORDS);
      held(s);
    },
  );

  test.each(ORDER)(
    "the connection drops, the message stored, %s: not subscribed in the end, no delete",
    async (_, heard) => {
      const [s, d] = await left();
      await drops(s, d, heard);
      s.fr.chats = s.fr.chats.map((c) =>
        c.chatId === "c1" ? { ...c, title: WORDS, lastSeq: 1 } : c,
      );
      const from = s.fr.calls.length;
      await push(s, [UP]);
      await settle();
      const last = s.fr.calls
        .slice(from)
        .filter(
          (c) =>
            (c.params as { chatId?: string } | undefined)?.chatId === "c1" &&
            (c.method ?? "").endsWith("subscribe"),
        )
        .at(-1);
      expect(last?.method ?? "chat.unsubscribe").toBe("chat.unsubscribe");
      expect(deletes(s)).toEqual([]);
      expect(sent(s, "chat.send")).toHaveLength(1);
    },
  );

  test("back before the answer, then it fails: the text is there, and leaving again holds it", async () => {
    const [s, d] = await left();
    await open("c1");
    await fails(d);
    expect(composer().value).toBe(WORDS);
    await open("c2");
    held(s);
  });

  test("back before the answer, then it works: let go only on leaving", async () => {
    const [s, d] = await left();
    await open("c1");
    await works(d);
    await stored(s);
    expect(composer().value).toBe("");
    held(s);
    await open("c2");
    letGo(s);
  });
});

describe("U2-81 Delete chat by hand is as before (P2.6 X1, X2)", () => {
  test.each<[string, object, string | null]>([
    ["gone with its copy", { deleted: true, cloneDeleted: true }, null],
    [
      "a kept copy",
      {
        deleted: true,
        cloneDeleted: false,
        keptPath: "C:\\u\\svwt\\c1",
        keptReason: "unbroughtWork",
      },
      "C:\\u\\svwt\\c1",
    ],
    [
      "a copy that goes later",
      { deleted: true, cloneDeleted: false },
      "It finishes deleting it the next time it starts.",
    ],
  ])("%s", async (_, result, words) => {
    const s = await withNew();
    s.fr.on("chat.delete", () => result);
    await click(must(chatRow("c1").parentElement?.querySelector(".row-more")));
    await click(
      must(
        Array.from(
          document.querySelectorAll<HTMLElement>('[role="menuitem"]'),
        ).find((el) => text(el).startsWith("Delete")),
      ),
    );
    expect(deletes(s)).toEqual([]);
    const dialog = must(document.querySelector("dialog[open]"));
    await click(button(dialog, "Delete"));
    expect(deletes(s)).toEqual([{ chatId: "c1", memories: [], items: [] }]);
    expect(listed()).not.toContain("c1");
    if (words === null) {
      expect(shownText()).not.toContain("finishes deleting");
    } else {
      expect(shownText()).toContain(words);
    }
  });
});
