// @vitest-environment jsdom
// P1.7 follow-ups in the window: the breakaway notice (F2) and new chat in this folder (F3, with sidebar T5's header + and row menu) (T-P1.6-192, 195 to 201), layer 1.
import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatState } from "../generated/ChatState";
import {
  HELLO,
  type FakeRelay,
  type Setup,
  chatInfo,
  composer,
  conn,
  connectedStatus,
  ev,
  expectOnlyKnownCommands,
  note,
  openChat,
  push,
  rpcError,
  settle,
  setup,
  stateChanged,
  type,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const CONNECTED = conn("connected", { daemon: HELLO, notice: null });
const C1 = "C:\\work\\c1-folder";
const C2 = "C:\\work\\c2-folder";
const CLOSES = "daemonClosesWithApp";

// FR as the F3 cases' Pre: c1 and c2 listed, c1 open; chat.create answers n1 and lists it with the folder it was given.
async function twoChats(
  state: ChatState = "idle",
  configure?: (fr: FakeRelay) => void,
): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = [chatInfo("c1", state, 0), chatInfo("c2")];
    fr.on("chat.create", (p) => {
      fr.chats = [
        {
          ...chatInfo("n1", "idle", 0, "2026-11-30T12:00:00Z"),
          folder: String(p.folder),
          title: null,
        },
        ...fr.chats,
      ];
      return { chatId: "n1", projectId: "p-c1" };
    });
    configure?.(fr);
  });
  await openChat(s, "c1");
  return s;
}

function headerPlus(): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", {
    name: "Another chat in this folder",
  });
}

// Sidebar T5: the + sits on the project group's header, named after the group.
function groupPlus(folderName: string): HTMLButtonElement {
  return within(
    screen.getByRole("navigation", { name: "Chats" }),
  ).getByRole<HTMLButtonElement>("button", {
    name: `New chat in ${folderName}`,
  });
}

function itemOf(chatId: string): HTMLElement {
  const item = document.querySelector<HTMLElement>(
    `.chat-item[data-chat="${chatId}"]`,
  );
  if (item === null) {
    throw new Error(`no row ${chatId}`);
  }
  return item;
}

// Sidebar T5: the row's ⋯ menu keeps New chat in this folder; opening it renders the menu at once.
function menuNewHere(chatId: string): HTMLButtonElement {
  const more = itemOf(chatId).querySelector<HTMLButtonElement>(".row-more");
  if (more === null) {
    throw new Error(`no menu button on ${chatId}`);
  }
  fireEvent.click(more);
  return within(itemOf(chatId)).getByRole<HTMLButtonElement>("menuitem", {
    name: "New chat in this folder",
  });
}

// The ⋯ button toggles the menu shut; Esc may be taken by a blocking card first.
function closeMenu(chatId: string): void {
  const more = itemOf(chatId).querySelector<HTMLButtonElement>(".row-more");
  if (more !== null && itemOf(chatId).querySelector(".row-menu") !== null) {
    fireEvent.click(more);
  }
}

function newChatButton(): HTMLButtonElement {
  return within(
    screen.getByRole("navigation", { name: "Chats" }),
  ).getByRole<HTMLButtonElement>("button", { name: /^New chat Ctrl\+N$/ });
}

function ctrlShiftN(target: Window | Element = window, key = "N"): boolean {
  return fireEvent.keyDown(target, { key, ctrlKey: true, shiftKey: true });
}

function sidebarFolders(): string[] {
  return Array.from(document.querySelectorAll(".chat-row .chat-folder")).map(
    (e) => e.textContent,
  );
}

function clear(): void {
  act(() => {
    document.body.innerHTML = "";
  });
}

describe("the breakaway notice (F2)", () => {
  test("T-P1.6-192 a dismissible one-line notice, not a card, beside a config warning; it stays dismissed for the same kind", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1")];
      fr.status = connectedStatus({
        configWarning: { keys: ["agent.layer1_retries"], unreadable: false },
        notices: [CLOSES],
        connection: {
          state: "connected",
          detail: { daemon: HELLO, notice: CLOSES },
        },
      });
    });
    await openChat(s, "c1");
    const notices = (): Element[] =>
      Array.from(document.querySelectorAll(".statusbar .notice"));
    const closes = (): Element | undefined =>
      notices().find((n) =>
        n.textContent.includes("close when the app closes"),
      );
    expect(notices()).toHaveLength(2);
    expect(closes()?.textContent).toContain(
      "Windows kept svapna's daemon tied to this app, so it will close when the app closes.",
    );
    expect(
      notices().some((n) => n.textContent.includes("agent.layer1_retries")),
    ).toBe(true);
    expect(screen.queryByRole("dialog")).toBeNull();
    type(composer(), "x");
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Send" }).disabled,
    ).toBe(false);
    expect(headerPlus().disabled).toBe(false);
    fireEvent.click(
      within(closes() as HTMLElement).getByRole("button", { name: "Dismiss" }),
    );
    await settle();
    expect(closes()).toBeUndefined();
    expect(notices()).toHaveLength(1);
    await push(s, [conn("reconnecting")]);
    await push(s, [conn("connected", { daemon: HELLO, notice: CLOSES })]);
    expect(closes()).toBeUndefined();
    clear();
    await setup((fr) => {
      fr.status = connectedStatus();
    });
    expect(document.querySelector(".statusbar .notice")).toBeNull();
    clear();
    const late = await setup();
    await push(late, [conn("connected", { daemon: HELLO, notice: CLOSES })]);
    expect(
      Array.from(document.querySelectorAll(".statusbar .notice")).some((n) =>
        n.textContent.includes("close when the app closes"),
      ),
    ).toBe(true);
  });
});

describe("new chat in this folder (F3, A19)", () => {
  test("T-P1.6-195 the header + creates in the open chat's folder with no picker, opens it and reloads the list", async () => {
    const s = await twoChats();
    const lists = s.fr.requests("chat.list").length;
    expect(headerPlus().title).toContain("Ctrl+Shift+N");
    fireEvent.click(headerPlus());
    await settle();
    expect(s.fr.commands("pick_folder")).toHaveLength(0);
    expect(s.fr.requests("chat.create")).toEqual([{ folder: C1 }]);
    expect(s.fr.requests("chat.list")).toHaveLength(lists + 1);
    expect(s.store.getSnapshot().openChatId).toBe("n1");
    expect(s.fr.requests("chat.subscribe")).toEqual([
      { chatId: "c1", afterSeq: 0 },
      { chatId: "n1", afterSeq: 0 },
    ]);
    expect(s.fr.requests("chat.unsubscribe")).toEqual([{ chatId: "c1" }]);
    expect(sidebarFolders().filter((f) => f === "c1-folder")).toHaveLength(2);
    expectOnlyKnownCommands(s.fr);
  });

  test("T-P1.6-196 (sidebar T5) the group header's + and the row menu create in that folder without opening the row's chat first; rows have no + of their own", async () => {
    const s = await twoChats();
    expect(document.querySelectorAll(".chat-item .new-here")).toHaveLength(0);
    const plus = groupPlus("c2-folder");
    expect(plus.tagName).toBe("BUTTON");
    expect(plus.tabIndex).toBeGreaterThanOrEqual(0);
    fireEvent.click(plus);
    await settle();
    expect(s.fr.requests("chat.create")).toEqual([{ folder: C2 }]);
    expect(s.fr.requests("chat.subscribe")).toEqual([
      { chatId: "c1", afterSeq: 0 },
      { chatId: "n1", afterSeq: 0 },
    ]);
    expect(s.store.getSnapshot().openChatId).toBe("n1");
    fireEvent.click(menuNewHere("c1"));
    await settle();
    expect(s.fr.requests("chat.create")).toEqual([
      { folder: C2 },
      { folder: C1 },
    ]);
    expect(s.fr.requests("chat.subscribe").map((p) => p.chatId)).not.toContain(
      "c2",
    );
    expect(s.fr.commands("pick_folder")).toHaveLength(0);
  });

  test("T-P1.6-197 Ctrl+Shift+N creates in the open chat's folder from anywhere; with no chat open it does nothing", async () => {
    const s = await twoChats();
    const el = composer();
    type(el, "draft");
    el.focus();
    expect(ctrlShiftN(el, "N")).toBe(false);
    await settle();
    await openChat(s, "c1");
    const again = composer();
    expect(again.value).toBe("draft");
    expect(ctrlShiftN(again, "n")).toBe(false);
    await settle();
    await openChat(s, "c1");
    expect(ctrlShiftN(document.body)).toBe(false);
    await settle();
    expect(s.fr.requests("chat.create")).toEqual([
      { folder: C1 },
      { folder: C1 },
      { folder: C1 },
    ]);
    expect(s.fr.commands("pick_folder")).toHaveLength(0);
    await openChat(s, "c1");
    expect(composer().value).toBe("draft");
    clear();
    const none = await setup((fr) => {
      fr.chats = [chatInfo("c1")];
    });
    ctrlShiftN();
    await settle();
    expect(none.fr.commands("pick_folder")).toHaveLength(0);
    expect(none.fr.requests("chat.create")).toHaveLength(0);
  });

  test("T-P1.6-198 Ctrl+N and New chat keep the picker with a chat open; a cancelled picker creates nothing", async () => {
    const s = await twoChats();
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    await settle();
    await openChat(s, "c1");
    fireEvent.click(newChatButton());
    await settle();
    expect(s.fr.commands("pick_folder")).toHaveLength(2);
    expect(s.fr.requests("chat.create")).toEqual([
      { folder: "C:\\work\\picked" },
      { folder: "C:\\work\\picked" },
    ]);
    s.fr.folder = null;
    await openChat(s, "c1");
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    await settle();
    expect(s.fr.commands("pick_folder")).toHaveLength(3);
    expect(s.fr.requests("chat.create")).toHaveLength(2);
  });

  test("T-P1.6-199 every entry point follows S3: the project card in both orders, folderNotFound copy, the git notice", async () => {
    const entries: [string, string, () => void][] = [
      ["header", C1, () => fireEvent.click(headerPlus())],
      ["group", C2, () => fireEvent.click(groupPlus("c2-folder"))],
      ["menu", C2, () => fireEvent.click(menuNewHere("c2"))],
      ["keys", C1, () => ctrlShiftN()],
    ];
    for (const [name, folder, trigger] of entries) {
      for (const askFirst of [false, true]) {
        const ask = {
          askId: "k1",
          folder,
          candidates: [{ projectId: "p2", lastKnownPath: "D:\\repo" }],
        };
        let creates = 0;
        const s = await twoChats("idle", (fr) => {
          fr.on("chat.create", () => {
            creates += 1;
            if (creates === 1) {
              throw rpcError(-32602, "projectAskPending", { askId: "k1" });
            }
            fr.chats = [{ ...chatInfo("n1"), folder }, ...fr.chats];
            return { chatId: "n1", projectId: "p2" };
          });
        });
        if (askFirst) {
          await push(s, [note("project.ask", ask)]);
        }
        trigger();
        await settle();
        if (!askFirst) {
          await push(s, [note("project.ask", ask)]);
        }
        const card = screen.getByRole("dialog", {
          name: "Which project is this folder?",
        });
        expect(card.textContent, name).toContain(folder);
        fireEvent.click(within(card).getByRole("button", { name: /D:\\repo/ }));
        await settle();
        expect(s.fr.requests("project.answer"), name).toEqual([
          { askId: "k1", choice: "p2" },
        ]);
        expect(s.fr.requests("chat.create"), name).toEqual([
          { folder },
          { folder },
        ]);
        expect(s.store.getSnapshot().openChatId, name).toBe("n1");
        expect(s.fr.commands("pick_folder"), name).toHaveLength(0);
        clear();
      }
      const gone = await twoChats("idle", (fr) => {
        fr.on("chat.create", () => {
          throw rpcError(-32602, "folderNotFound");
        });
      });
      trigger();
      await settle();
      const banner =
        document.querySelector(".main > .notice.problem")?.textContent ?? "";
      expect(banner, name).not.toBe("");
      expect(banner, name).not.toMatch(/-32602|folderNotFound/);
      expect(gone.store.getSnapshot().openChatId, name).toBe("c1");
      expect(gone.fr.commands("pick_folder"), name).toHaveLength(0);
      clear();
    }
    const s = await twoChats();
    fireEvent.click(headerPlus());
    await settle();
    await push(s, [
      note("project.warning", { folder: C1, state: "gitMissing" }),
    ]);
    expect(s.store.getSnapshot().openChatId).toBe("n1");
    expect(
      document.querySelector(".chat-header .header-notice")?.textContent ?? "",
    ).not.toBe("");
  });

  test("T-P1.6-200 the + buttons, the row menu's New chat in this folder and Ctrl+Shift+N do nothing while not connected, exactly like New chat", async () => {
    const states: [string, () => ReturnType<typeof conn>][] = [
      ["connecting", () => conn("connecting")],
      ["reconnecting", () => conn("reconnecting")],
      ["died", () => conn("died")],
      [
        "error",
        () =>
          conn("error", {
            error: "handshakeTimedOut",
            message: "x",
            daemon: null,
          }),
      ],
    ];
    const s = await twoChats();
    for (const [name, item] of states) {
      await push(s, [item()]);
      expect(newChatButton().disabled, name).toBe(true);
      expect(headerPlus().disabled, name).toBe(true);
      expect(groupPlus("c1-folder").disabled, name).toBe(true);
      expect(groupPlus("c2-folder").disabled, name).toBe(true);
      const here = menuNewHere("c2");
      expect(here.disabled, name).toBe(true);
      fireEvent.click(headerPlus());
      fireEvent.click(groupPlus("c2-folder"));
      fireEvent.click(here);
      closeMenu("c2");
      ctrlShiftN();
      await settle();
      expect(s.fr.requests("chat.create"), name).toHaveLength(0);
      expect(s.fr.commands("pick_folder"), name).toHaveLength(0);
    }
    await push(s, [CONNECTED]);
    expect(headerPlus().disabled).toBe(false);
    expect(groupPlus("c2-folder").disabled).toBe(false);
    const here = menuNewHere("c2");
    expect(here.disabled).toBe(false);
    closeMenu("c2");
    fireEvent.click(headerPlus());
    await settle();
    expect(s.fr.requests("chat.create")).toEqual([{ folder: C1 }]);
    clear();
    const early = await setup((fr) => {
      fr.chats = [chatInfo("c1")];
      fr.status = connectedStatus({
        connection: { state: "connecting", detail: null },
      });
    });
    await openChat(early, "c1");
    expect(document.querySelectorAll("button.new-here")).toHaveLength(0);
    ctrlShiftN();
    await settle();
    expect(early.fr.requests("chat.create")).toHaveLength(0);
    expect(early.fr.commands("pick_folder")).toHaveLength(0);
  });

  test("T-P1.6-201 a running chat is left running; going back catches up from its last seq and keeps the draft", async () => {
    const s = await twoChats("running");
    await push(s, [
      ev("c1", 1, {
        type: "userMessage",
        messageId: "u1",
        spans: [{ text: "hi", origin: "typed" }],
      }),
      ev("c1", 2, { type: "taskState", taskId: "t1", state: "running" }),
    ]);
    type(composer(), "later");
    fireEvent.click(headerPlus());
    await settle();
    expect(s.fr.requests("chat.cancel")).toHaveLength(0);
    expect(s.store.getSnapshot().openChatId).toBe("n1");
    const c1Row = (): string =>
      Array.from(document.querySelectorAll(".chat-row")).find(
        (r) =>
          r.textContent.includes("c1-folder") && !r.classList.contains("open"),
      )?.textContent ?? "";
    expect(c1Row()).toMatch(/working/i);
    await push(s, [stateChanged("c1", "idle", 9)]);
    expect(c1Row()).not.toMatch(/working/i);
    await openChat(s, "c1");
    expect(s.fr.requests("chat.subscribe").at(-1)).toEqual({
      chatId: "c1",
      afterSeq: 2,
    });
    expect(composer().value).toBe("later");
  });
});
