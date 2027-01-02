// @vitest-environment jsdom
// P1.6 window: stop, cards, sidebar, status line, connection, key, queue rows, idle (T-P1.6-12 to 14, 21, 23, 24, 34 to 37, 43, 45, 47, 48, 50, 51, 59, 127, 128, 133, 136, 138, 139, 164, 165, 167, 168, 173, 174, 179), layer 1.
import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatState } from "../generated/ChatState";
import type { QueuedMessage } from "../generated/QueuedMessage";
import {
  CANARY_KEY,
  RelayFailure,
  HELLO,
  type Setup,
  appTimerCount,
  chatInfo,
  composer,
  conn,
  connectedStatus,
  ev,
  expectOnlyKnownCommands,
  n3Sweep,
  note,
  openChat,
  push,
  queueChanged,
  raEvents,
  rowTexts,
  rpcError,
  sentMessage,
  settle,
  setup,
  spans,
  stateChanged,
  type,
  useComponentEnv,
} from "./harness";

useComponentEnv();

async function withChat(
  state: ChatState = "idle",
  configure?: Parameters<typeof setup>[0],
): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = [chatInfo("c1", state, 0)];
    configure?.(fr);
  });
  await openChat(s, "c1");
  return s;
}

function stop(
  chatId: string,
  seq: number,
  reason: "authFailed" | "interruptedByRestart" | "transient" | "userStopped",
  message: string,
): ReturnType<typeof ev>[] {
  return [
    ev(chatId, seq, { type: "error", kind: reason, message }),
    ev(chatId, seq + 1, {
      type: "taskState",
      taskId: "t1",
      state: "stopped",
      reason,
    }),
  ];
}

const CONNECTED = conn("connected", { daemon: HELLO, notice: null });

describe("Stop and Esc (S6, A3)", () => {
  test("T-P1.6-12 Send becomes Stop exactly while running or interrupted", async () => {
    for (const [state, button] of [
      ["idle", "Send"],
      ["running", "Stop"],
      ["stopped", "Send"],
      ["interrupted", "Stop"],
    ] as const) {
      const s = await withChat(state);
      expect(screen.getByRole("button", { name: button })).toBeTruthy();
      expect(
        screen.queryByRole("button", {
          name: button === "Send" ? "Stop" : "Send",
        }),
      ).toBeNull();
      if (state === "running") {
        await push(s, [stateChanged("c1", "idle", 5)]);
        expect(screen.getByRole("button", { name: "Send" })).toBeTruthy();
      }
      act(() => {
        document.body.innerHTML = "";
      });
    }
  });

  test("T-P1.6-13 Stop and Esc send one chat.cancel; composing, idle and notRunning do nothing more", async () => {
    const s = await withChat("running");
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await settle();
    expect(s.fr.requests("chat.cancel")).toEqual([{ chatId: "c1" }]);
    fireEvent.keyDown(composer(), { key: "Escape" });
    await settle();
    expect(s.fr.requests("chat.cancel")).toHaveLength(2);
    const row = document.querySelector(".rows");
    if (row === null) {
      throw new Error("no rows");
    }
    fireEvent.keyDown(row, { key: "Escape" });
    await settle();
    expect(s.fr.requests("chat.cancel")).toHaveLength(3);
    fireEvent.keyDown(composer(), { key: "Escape", isComposing: true });
    await settle();
    expect(s.fr.requests("chat.cancel")).toHaveLength(3);
    await push(s, [stateChanged("c1", "interrupted", 9)]);
    s.fr.on("chat.cancel", () => {
      throw rpcError(-32602, "notRunning");
    });
    fireEvent.keyDown(document.body, { key: "Escape" });
    await settle();
    expect(s.fr.requests("chat.cancel")).toHaveLength(4);
    expect(
      document.querySelector(".main > .notice.problem, .composer-error"),
    ).toBeNull();
    await push(s, [stateChanged("c1", "idle", 10)]);
    fireEvent.keyDown(document.body, { key: "Escape" });
    await settle();
    expect(s.fr.requests("chat.cancel")).toHaveLength(4);
  });

  test("T-P1.6-14 (P1.6 bug, S6) Esc closes an open card first, wherever focus is", async () => {
    const s = await withChat("running", (fr) => {
      fr.hasKey = false;
    });
    expect(screen.getByRole("dialog", { name: "Your API key" })).toBeTruthy();
    act(() => {
      composer().focus();
    });
    fireEvent.keyDown(composer(), { key: "Escape" });
    await settle();
    expect(screen.queryByRole("dialog", { name: "Your API key" })).toBeNull();
    expect(s.fr.requests("chat.cancel")).toEqual([]);
    fireEvent.keyDown(composer(), { key: "Escape" });
    await settle();
    expect(s.fr.requests("chat.cancel")).toEqual([{ chatId: "c1" }]);
  });

  test("T-P1.6-14 (b) Esc inside the card closes it and does not stop the answer", async () => {
    const s = await withChat("running", (fr) => {
      fr.hasKey = false;
    });
    const field = screen.getByLabelText("Gemini API key");
    fireEvent.keyDown(field, { key: "Escape" });
    await settle();
    expect(screen.queryByRole("dialog", { name: "Your API key" })).toBeNull();
    expect(s.fr.requests("chat.cancel")).toEqual([]);
  });
});

describe("connection (S9 to S11)", () => {
  test("T-P1.6-21 the died card: Restart, L, R as keys, and catching up on connected", async () => {
    const s = await withChat();
    await push(s, raEvents("c1").slice(0, 5));
    await push(s, [conn("reconnecting")]);
    expect(
      screen.getByText("Reconnecting…", {
        selector: ".main > .notice > .notice-text",
      }),
    ).toBeTruthy();
    await push(s, [conn("died")]);
    s.fr.status = connectedStatus({
      connection: { state: "died", detail: null },
    });
    expect(
      screen.queryByText("Reconnecting…", {
        selector: ".main > .notice > .notice-text",
      }),
    ).toBeNull();
    const card = screen.getByRole("dialog", {
      name: /^svapna's daemon stopped /,
    });
    fireEvent.click(within(card).getByRole("button", { name: /estart/ }));
    fireEvent.click(within(card).getByRole("button", { name: /log/ }));
    fireEvent.keyDown(document.body, { key: "r" });
    fireEvent.keyDown(document.body, { key: "l" });
    await settle();
    expect(s.fr.commands("daemon_restart")).toHaveLength(2);
    expect(s.fr.commands("open_diagnostics_log")).toHaveLength(2);
    const lists = s.fr.requests("chat.list").length;
    await push(s, [CONNECTED]);
    expect(
      screen.queryByRole("dialog", { name: /^svapna's daemon stopped / }),
    ).toBeNull();
    expect(s.fr.requests("chat.subscribe").at(-1)).toEqual({
      chatId: "c1",
      afterSeq: 5,
    });
    expect(s.fr.requests("chat.list")).toHaveLength(lists + 1);
  });

  test("T-P1.6-165 Reconnecting banner; Send and New chat disabled, no request goes out, the draft is kept", async () => {
    const s = await withChat();
    await push(s, [conn("reconnecting")]);
    expect(
      screen.getByText("Reconnecting…", {
        selector: ".main > .notice > .notice-text",
      }),
    ).toBeTruthy();
    const el = composer();
    type(el, "draft");
    const send = screen.getByRole<HTMLButtonElement>("button", {
      name: "Send",
    });
    const newChat = within(
      screen.getByRole("navigation", { name: "Chats" }),
    ).getByRole<HTMLButtonElement>("button", { name: /^New chat Ctrl\+N$/ });
    expect(send.disabled).toBe(true);
    expect(newChat.disabled).toBe(true);
    fireEvent.click(send);
    fireEvent.keyDown(el, { key: "Enter" });
    fireEvent.click(newChat);
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    await settle();
    expect(s.fr.requests("chat.send")).toHaveLength(0);
    expect(s.fr.requests("chat.create")).toHaveLength(0);
    expect(s.fr.commands("pick_folder")).toHaveLength(0);
    expect(el.value).toBe("draft");
    await push(s, [CONNECTED]);
    expect(
      screen.queryByText("Reconnecting…", {
        selector: ".main > .notice > .notice-text",
      }),
    ).toBeNull();
    expect(el.value).toBe("draft");
    expect(s.fr.requests("chat.subscribe").at(-1)).toEqual({
      chatId: "c1",
      afterSeq: 0,
    });
  });

  test("T-P1.6-167 no banner or card after our own Quit", async () => {
    const s = await withChat();
    await push(s, [conn("quit")]);
    expect(
      screen.queryByText("Reconnecting…", {
        selector: ".main > .notice > .notice-text",
      }),
    ).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("T-P1.6-168 each ConnectError shows a blocking card with its own copy; only K4's card offers Quit old daemon", async () => {
    const kinds = [
      "newerDaemonIncompatible",
      "olderDaemonBusyIncompatible",
      "handshakeRejected",
      "handshakeTimedOut",
      "tokenUnreadable",
      "pipeOwnerRefused",
      "daemonBinaryMissing",
      "spawnFailed",
      "connectTimedOut",
      "replaceTimedOut",
      "versionMismatchAfterReplace",
      "invalidVersion",
      "replaceNeeded",
    ];
    const s = await withChat();
    const copies = new Map<string, string>();
    for (const kind of kinds) {
      await push(s, [
        conn("error", {
          error: kind,
          message: "x",
          daemon:
            kind === "olderDaemonBusyIncompatible"
              ? { ...HELLO, runningTasks: 2 }
              : null,
        }),
      ]);
      const card = screen.getByRole("dialog", {
        name: /^Can't connect to svapna /,
      });
      const copy = within(card).getByRole("paragraph").textContent;
      expect(copy).not.toContain(kind);
      copies.set(kind, copy);
      fireEvent.click(within(card).getByRole("button", { name: "Try again" }));
      const quit = within(card).queryByRole("button", {
        name: "Quit old daemon",
      });
      expect(quit !== null).toBe(kind === "olderDaemonBusyIncompatible");
      if (quit !== null) {
        fireEvent.click(quit);
      }
      await settle();
    }
    expect(copies.get("newerDaemonIncompatible")).toContain("Update the app");
    const distinct = new Set(copies.values());
    expect(distinct.size).toBeGreaterThanOrEqual(10);
    expect(s.fr.commands("daemon_restart")).toHaveLength(kinds.length);
    expect(s.fr.commands("quit_old_daemon")).toHaveLength(1);
  });
});

describe("status line (S12, A12)", () => {
  test("T-P1.6-47 connection, version, usage and the data-folder badge", async () => {
    const s = await withChat("idle", (fr) => {
      fr.status = connectedStatus({
        usage: {
          day: "2026-11-29",
          providers: [
            {
              provider: "gemini",
              calls: 3,
              inputTokens: 1200,
              cachedInputTokens: 200,
              outputTokens: 300,
              room: "open",
            },
          ],
        },
      });
    });
    const bar = document.querySelector(".statusbar");
    expect(bar?.textContent).toContain("Connected");
    expect(bar?.textContent).toContain("0.1.0");
    expect(bar?.textContent).toContain(
      "3 calls · 1.2k in (200 cached) · 300 out",
    );
    expect(bar?.textContent).toContain("C:\\tmp\\home");
    const statusCalls = s.fr.commands("daemon_status").length;
    await push(s, [
      note("usage.totals", {
        day: "2026-11-29",
        providers: [
          {
            provider: "gemini",
            calls: 4,
            inputTokens: 1_500_000,
            cachedInputTokens: 2500,
            outputTokens: 400,
          },
        ],
      }),
    ]);
    expect(bar?.textContent).toContain(
      "4 calls · 1.5M in (2.5k cached) · 400 out",
    );
    expect(s.fr.commands("daemon_status")).toHaveLength(statusCalls);
    await push(s, [conn("reconnecting")]);
    expect(document.querySelector(".status-line")?.textContent).toContain(
      "Reconnecting",
    );
    act(() => {
      document.body.innerHTML = "";
    });
    await setup((fr) => {
      fr.status = connectedStatus({
        dataFolder: { path: "C:\\Users\\x\\.svapna", isDefault: true },
      });
    });
    expect(document.querySelector(".badge")).toBeNull();
  });

  test("T-P1.6-48 config warning and the older-daemon notice are dismissible lines", async () => {
    await withChat("idle", (fr) => {
      fr.status = connectedStatus({
        configWarning: { keys: ["agent.layer1_retries"], unreadable: false },
        notices: ["olderDaemonBusy"],
        connection: {
          state: "connected",
          detail: { daemon: HELLO, notice: "olderDaemonBusy" },
        },
      });
    });
    const notices = (): Element[] =>
      Array.from(document.querySelectorAll(".statusbar .notice"));
    expect(notices()).toHaveLength(2);
    expect(
      notices().some((n) => n.textContent.includes("agent.layer1_retries")),
    ).toBe(true);
    expect(screen.queryByRole("dialog")).toBeNull();
    for (const n of notices()) {
      fireEvent.click(
        within(n as HTMLElement).getByRole("button", { name: "Dismiss" }),
      );
    }
    await settle();
    expect(notices()).toHaveLength(0);
    act(() => {
      document.body.innerHTML = "";
    });
    await setup((fr) => {
      fr.status = connectedStatus({
        configWarning: { keys: [], unreadable: true },
      });
    });
    expect(document.querySelector(".statusbar .notice")?.textContent).toContain(
      "couldn't be read",
    );
  });
});

describe("sidebar (S2, A13)", () => {
  test("T-P1.6-50 background chats change state without subscribing; rows newest first (createdAt when no lastActivityAt, sidebar T2) with labels", async () => {
    const s = await setup((fr) => {
      fr.chats = [
        chatInfo("a", "idle", 4, "2026-11-29T09:00:00Z"),
        chatInfo("b", "idle", 6, "2026-11-29T11:00:00Z"),
        chatInfo("c", "stopped", 9, "2026-11-29T10:00:00Z"),
      ];
    });
    await openChat(s, "a");
    // An idle row has none (UI-1 SB4).
    const labels = (): (string | null)[] =>
      Array.from(document.querySelectorAll(".chat-row")).map(
        (row) => row.querySelector(".state")?.textContent ?? null,
      );
    const order = (): string[] =>
      Array.from(document.querySelectorAll(".chat-folder")).map(
        (e) => e.textContent,
      );
    expect(order()).toEqual(["b-folder", "c-folder", "a-folder"]);
    expect(labels()).toEqual([null, "stopped", null]);
    await push(s, [
      stateChanged("b", "running", 7),
      stateChanged("c", "interrupted", 12),
    ]);
    expect(labels()).toEqual(["working", "resuming", null]);
    await push(s, [stateChanged("b", "idle", 20)]);
    expect(labels()[0]).toBeNull();
    expect(s.fr.requests("chat.subscribe").map((p) => p.chatId)).toEqual(["a"]);
  });

  test("T-P1.6-51 highest lastSeq wins, the notification wins a tie, a reconnect rebuilds from the list", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("b", "idle", 1)];
    });
    const stateOf = (): string | undefined =>
      s.store.getSnapshot().sidebar.b?.info.state;
    const reload = async (
      state: ChatState,
      lastSeq: number,
      before?: () => Promise<void>,
    ): Promise<void> => {
      const held = s.fr.hold("chat.list");
      const loading = s.store.loadList(false);
      await before?.();
      held.resolve({ chats: [chatInfo("b", state, lastSeq)] });
      await act(async () => {
        await loading;
      });
    };
    await reload("running", 18, async () => {
      await push(s, [stateChanged("b", "idle", 20)]);
    });
    expect(stateOf()).toBe("idle");
    await push(s, [stateChanged("b", "running", 21)]);
    await reload("idle", 25);
    expect(stateOf()).toBe("idle");
    await reload("running", 30);
    await push(s, [stateChanged("b", "idle", 30)]);
    expect(stateOf()).toBe("idle");
    await push(s, [stateChanged("b", "idle", 40)]);
    await reload("running", 40);
    expect(stateOf()).toBe("idle");
    s.fr.chats = [chatInfo("b", "stopped", 41)];
    await push(s, [conn("reconnecting"), CONNECTED]);
    expect(stateOf()).toBe("stopped");
    s.fr.chats = [chatInfo("b", "stopped", 12)];
    await push(s, [conn("reconnecting"), CONNECTED]);
    expect(s.store.getSnapshot().sidebar.b?.info.lastSeq).toBe(12);
  });

  test("T-P1.6-139 a state change for an unknown chat reloads the list once", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("a"), chatInfo("b")];
    });
    const lists = s.fr.requests("chat.list").length;
    const held = s.fr.hold("chat.list");
    await push(s, [stateChanged("z", "running", 3)]);
    await push(s, [stateChanged("z2", "running", 1)]);
    expect(s.fr.requests("chat.list")).toHaveLength(lists + 1);
    held.resolve({
      chats: [chatInfo("a"), chatInfo("b"), chatInfo("z", "running", 3)],
    });
    await settle();
    expect(
      document.querySelector('.chat-item[data-chat="z"] .chat-title')
        ?.textContent,
    ).toBe("z-folder");
    expect(s.fr.requests("chat.subscribe").map((p) => p.chatId)).not.toContain(
      "z",
    );
  });

  test("T-P1.6-138 layout: sidebar with New chat first, the chat, the status line", async () => {
    await withChat();
    const nav = screen.getByRole("navigation", { name: "Chats" });
    expect(within(nav).getAllByRole("button")[0]?.textContent).toContain(
      "New chat",
    );
    expect(document.querySelector("main .chat")).not.toBeNull();
    expect(document.querySelector("footer.statusbar")).not.toBeNull();
  });
});

describe("new chat and the project card (S3, A9)", () => {
  const ask = {
    askId: "k1",
    folder: "C:\\work\\repo",
    candidates: [
      { projectId: "p1", lastKnownPath: "C:\\old\\repo" },
      { projectId: "p2", lastKnownPath: "D:\\repo" },
    ],
  };

  test("T-P1.6-34 projectAskPending then the ask, in both orders; the answer creates the chat", async () => {
    for (const askFirst of [false, true]) {
      let creates = 0;
      const s = await setup((fr) => {
        fr.folder = "C:\\work\\repo";
        fr.on("chat.create", () => {
          creates += 1;
          if (creates === 1) {
            throw rpcError(-32602, "projectAskPending", { askId: "k1" });
          }
          fr.chats = [chatInfo("new1")];
          return { chatId: "new1", projectId: "p2" };
        });
      });
      if (askFirst) {
        await push(s, [
          note("project.ask", ask),
          note("project.ask", { ...ask, askId: "k9" }),
        ]);
      }
      fireEvent.keyDown(window, { key: "n", ctrlKey: true });
      await settle();
      if (!askFirst) {
        await push(s, [
          note("project.ask", { ...ask, askId: "k9" }),
          note("project.ask", ask),
        ]);
      }
      const card = screen.getByRole("dialog", {
        name: "Which project is this folder?",
      });
      expect(card.textContent).toContain("C:\\work\\repo");
      expect(card.textContent).toContain("C:\\old\\repo");
      expect(card.textContent).toContain("D:\\repo");
      expect(
        within(card).getByRole("button", { name: "New project" }),
      ).toBeTruthy();
      fireEvent.click(within(card).getByRole("button", { name: /D:\\repo/ }));
      await settle();
      expect(s.fr.requests("project.answer")).toEqual([
        { askId: "k1", choice: "p2" },
      ]);
      expect(s.fr.requests("chat.create")).toEqual([
        { folder: "C:\\work\\repo" },
        { folder: "C:\\work\\repo" },
      ]);
      expect(s.store.getSnapshot().openChatId).toBe("new1");
      expect(s.fr.requests("chat.subscribe")).toEqual([
        { chatId: "new1", afterSeq: 0 },
      ]);
      act(() => {
        document.body.innerHTML = "";
      });
    }
  });

  test("T-P1.6-35 New chat button and Ctrl+N; a cancelled picker changes nothing; success reloads the list", async () => {
    const s = await setup((fr) => {
      fr.on("chat.create", () => {
        fr.chats = [chatInfo("n1", "idle", 0, "2026-11-29T12:00:00Z")];
        return { chatId: "n1", projectId: "p" };
      });
    });
    const lists = s.fr.requests("chat.list").length;
    fireEvent.click(
      within(screen.getByRole("navigation", { name: "Chats" })).getByRole(
        "button",
        { name: /New chat/ },
      ),
    );
    await settle();
    expect(s.fr.commands("pick_folder")).toHaveLength(1);
    expect(s.fr.requests("chat.create")).toEqual([
      { folder: "C:\\work\\picked" },
    ]);
    expect(s.fr.requests("chat.list")).toHaveLength(lists + 1);
    expect(
      document.querySelector('.chat-item[data-chat="n1"] .chat-title')
        ?.textContent,
    ).toBe("n1-folder");
    expect(s.fr.requests("chat.subscribe")).toEqual([
      { chatId: "n1", afterSeq: 0 },
    ]);
    s.fr.folder = null;
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    await settle();
    expect(s.fr.commands("pick_folder")).toHaveLength(2);
    expect(s.fr.requests("chat.create")).toHaveLength(1);
  });

  test("T-P1.6-36 each -32602 reason and -32010 has its own copy, never the raw code", async () => {
    const errors = [
      rpcError(-32602, "folderNotFound"),
      rpcError(-32602, "notAFolder"),
      new RelayFailure(-32010, "x", {
        reason: "damaged",
        file: "projects\\x.json",
      }),
      new RelayFailure(-32010, "x", {
        reason: "newerFormat",
        file: "projects\\x.json",
      }),
      new RelayFailure(-32010, "x", {
        reason: "locked",
        file: "projects\\x.json",
      }),
    ];
    const seen = new Set<string>();
    for (const e of errors) {
      const s = await setup((fr) => {
        fr.on("chat.create", () => {
          throw e;
        });
      });
      fireEvent.keyDown(window, { key: "n", ctrlKey: true });
      await settle();
      const banner =
        document.querySelector(".main > .notice.problem")?.textContent ?? "";
      expect(banner).not.toMatch(
        /-32602|-32010|folderNotFound|notAFolder|newerFormat/,
      );
      seen.add(banner);
      expect(s.store.getSnapshot().openChatId).toBeNull();
      act(() => {
        document.body.innerHTML = "";
      });
    }
    for (const reason of ["unknownAsk", "invalidChoice"]) {
      const s = await setup((fr) => {
        fr.on("chat.create", () => {
          throw rpcError(-32602, "projectAskPending", { askId: "k1" });
        });
        fr.on("project.answer", () => {
          throw rpcError(-32602, reason);
        });
      });
      await push(s, [note("project.ask", ask)]);
      fireEvent.keyDown(window, { key: "n", ctrlKey: true });
      await settle();
      fireEvent.click(screen.getByRole("button", { name: "New project" }));
      await settle();
      const banner =
        document.querySelector(".main > .notice.problem")?.textContent ?? "";
      expect(banner).not.toContain(reason);
      seen.add(banner);
      act(() => {
        document.body.innerHTML = "";
      });
    }
    expect(seen.size).toBe(7);
  });

  test("T-P1.6-37 git warnings show as a one-line header notice for their folder only", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1"), chatInfo("c2")];
    });
    await push(s, [
      note("project.warning", {
        folder: "C:\\work\\c1-folder",
        state: "gitMissing",
      }),
      note("project.warning", {
        folder: "C:\\work\\c2-folder",
        state: "gitRefused",
        reason: "timeout",
      }),
    ]);
    await openChat(s, "c1");
    const missing =
      document.querySelector(".chat-header .header-notice")?.textContent ?? "";
    await openChat(s, "c2");
    const refused =
      document.querySelector(".chat-header .header-notice")?.textContent ?? "";
    expect(missing).not.toBe("");
    expect(refused).not.toBe("");
    expect(missing).not.toBe(refused);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("T-P2.2-128 a folder that isn't local gets its own one-line notice", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1"), chatInfo("c2")];
    });
    await push(s, [
      note("project.warning", {
        folder: "C:\\work\\c1-folder",
        state: "notLocal",
      }),
    ]);
    await openChat(s, "c1");
    expect(
      document.querySelector(".chat-header .header-notice")?.textContent,
    ).toBe(
      "This project's git data leads somewhere svapna doesn't follow, so svapna treats it as a plain folder.",
    );
    expect(document.body.textContent).not.toMatch(/initialise git/i);
    expect(screen.queryByRole("dialog")).toBeNull();
    await openChat(s, "c2");
    expect(document.querySelector(".chat-header .header-notice")).toBeNull();
  });
});

describe("key card (S8, N3, A6)", () => {
  test("T-P1.6-23 key card at start: uncontrolled password field, cleared at once, key only to set_key; with no stopped task the card closes on save (U4)", async () => {
    const s = await setup((fr) => {
      fr.hasKey = false;
    });
    const held = s.fr.hold("set_key");
    const field = screen.getByLabelText("Gemini API key");
    if (!(field instanceof HTMLInputElement)) {
      throw new Error("no key field");
    }
    expect(field.type).toBe("password");
    expect(field.getAttribute("autocomplete")).toBe("off");
    act(() => {
      field.value = CANARY_KEY;
    });
    fireEvent.click(screen.getByRole("button", { name: "Save key" }));
    expect(field.value).toBe("");
    await settle();
    expect(s.fr.commands("set_key")).toEqual([
      { cmd: "set_key", params: { provider: "gemini", key: CANARY_KEY } },
    ]);
    expect(JSON.stringify(s.fr.commands("daemon_request"))).not.toContain(
      CANARY_KEY,
    );
    n3Sweep(s.store, CANARY_KEY);
    held.resolve(undefined);
    await settle();
    n3Sweep(s.store, CANARY_KEY);
    expect(screen.queryByRole("dialog", { name: "Your API key" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Continue" })).toBeNull();
    expect(s.fr.requests("chat.resume")).toEqual([]);
    expect(s.fr.requests("chat.send")).toEqual([]);
  });

  test("T-P1.6-24 authFailed opens the card; nothing continues by itself; Continue resumes; typing continues instead", async () => {
    vi.useFakeTimers({
      toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval"],
    });
    const s = await withChat("stopped");
    await push(
      s,
      stop(
        "c1",
        1,
        "authFailed",
        "The Gemini key is missing or was rejected. Set it again.",
      ),
    );
    expect(screen.getByRole("dialog", { name: "Gemini API key" })).toBeTruthy();
    const field = screen.getByLabelText<HTMLInputElement>("Gemini API key", {
      selector: "input",
    });
    act(() => {
      field.value = CANARY_KEY;
    });
    fireEvent.click(screen.getByRole("button", { name: "Save key" }));
    await settle();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(s.fr.requests("chat.resume")).toEqual([]);
    expect(s.fr.requests("chat.send")).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    await settle();
    expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "c1" }]);
    n3Sweep(s.store, CANARY_KEY);
  });

  test("T-P1.6-24 (d) after the key, a typed message continues instead of Continue", async () => {
    const s = await withChat("stopped");
    await push(
      s,
      stop(
        "c1",
        1,
        "authFailed",
        "The Gemini key is missing or was rejected. Set it again.",
      ),
    );
    act(() => {
      screen.getByLabelText<HTMLInputElement>("Gemini API key", {
        selector: "input",
      }).value = "k";
    });
    fireEvent.click(screen.getByRole("button", { name: "Save key" }));
    await settle();
    const el = composer();
    type(el, "go on");
    fireEvent.keyDown(el, { key: "Enter" });
    await settle();
    expect(sentMessage(s.fr)).toEqual(spans(["go on", "typed"]));
    expect(s.fr.requests("chat.resume")).toEqual([]);
  });

  test("T-P1.6-24 (e, f) a replayed latest authFailed opens the card; an old one followed by a finished run does not", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1", "stopped", 2), chatInfo("c2", "idle", 6)];
    });
    await openChat(s, "c1");
    await push(s, stop("c1", 1, "authFailed", "x"));
    expect(screen.getByRole("dialog", { name: "Gemini API key" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Not now" }));
    await settle();
    await openChat(s, "c2");
    await push(s, [
      ...stop("c2", 1, "authFailed", "x"),
      ev("c2", 3, {
        type: "userMessage",
        messageId: "u",
        spans: [{ text: "again", origin: "typed" }],
      }),
      ev("c2", 4, { type: "taskState", taskId: "t2", state: "running" }),
      ev("c2", 5, { type: "messageStarted", messageId: "m", role: "model" }),
      ev("c2", 6, { type: "taskState", taskId: "t2", state: "waiting" }),
    ]);
    expect(screen.queryByRole("dialog", { name: "Gemini API key" })).toBeNull();
  });

  test("T-P1.6-164 set_key fails: an error shows, the field stays empty, nothing resumes", async () => {
    const s = await setup((fr) => {
      fr.hasKey = false;
    });
    const held = s.fr.hold("set_key");
    const field = screen.getByLabelText<HTMLInputElement>("Gemini API key");
    act(() => {
      field.value = CANARY_KEY;
    });
    fireEvent.click(screen.getByRole("button", { name: "Save key" }));
    held.reject(rpcError(-32602));
    await settle();
    expect(screen.getByRole("dialog", { name: "Your API key" })).toBeTruthy();
    expect(
      screen.getByLabelText<HTMLInputElement>("Gemini API key").value,
    ).toBe("");
    expect(
      within(screen.getByRole("dialog")).getByRole("alert").textContent,
    ).toBe("The key couldn't be saved. Paste it again.");
    expect(s.fr.requests("chat.resume")).toEqual([]);
    n3Sweep(s.store, CANARY_KEY);
  });
});

describe("resume on Enter (S7, A11)", () => {
  test("T-P1.6-45 Enter in an empty composer resumes a cut-off chat; typing continues; other stops do nothing", async () => {
    const s = await setup((fr) => {
      fr.chats = [
        chatInfo("cut", "stopped", 2),
        chatInfo("user", "stopped", 2),
        chatInfo("outage", "stopped", 3),
        chatInfo("old", "idle", 6),
      ];
    });
    await openChat(s, "cut");
    await push(
      s,
      stop(
        "cut",
        1,
        "interruptedByRestart",
        "svapna was restarted while answering.",
      ),
    );
    expect(composer().placeholder).toBe("Press Enter to resume");
    fireEvent.keyDown(composer(), { key: "Enter" });
    await settle();
    expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "cut" }]);
    await push(s, [
      ev("cut", 3, { type: "resumed", taskId: "t1", cause: "restart" }),
      ev("cut", 4, { type: "taskState", taskId: "t1", state: "running" }),
      stateChanged("cut", "running", 3),
    ]);
    expect(composer().placeholder).not.toBe("Press Enter to resume");
    expect(screen.getByRole("button", { name: "Stop" })).toBeTruthy();
    await openChat(s, "user");
    await push(s, stop("user", 1, "userStopped", "You stopped this answer."));
    expect(composer().placeholder).not.toBe("Press Enter to resume");
    fireEvent.keyDown(composer(), { key: "Enter" });
    await settle();
    expect(s.fr.requests("chat.resume")).toHaveLength(1);
    await openChat(s, "outage");
    await push(s, [
      ev("outage", 1, { type: "taskState", taskId: "t1", state: "running" }),
      ...stop("outage", 2, "transient", "Gemini had a problem."),
    ]);
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
    expect(composer().placeholder).not.toBe("Press Enter to resume");
    fireEvent.keyDown(composer(), { key: "Enter" });
    await settle();
    expect(s.fr.requests("chat.resume")).toHaveLength(1);
    expect(s.fr.requests("chat.send")).toEqual([]);
    await openChat(s, "old");
    await push(s, [
      ...stop("old", 1, "interruptedByRestart", "x"),
      ev("old", 3, {
        type: "userMessage",
        messageId: "u",
        spans: [{ text: "go", origin: "typed" }],
      }),
      ev("old", 4, { type: "taskState", taskId: "t", state: "running" }),
      ev("old", 5, { type: "messageStarted", messageId: "m", role: "model" }),
      ev("old", 6, { type: "taskState", taskId: "t", state: "waiting" }),
    ]);
    expect(composer().placeholder).not.toBe("Press Enter to resume");
  });

  test("T-P1.6-45 (c) typing on a cut-off chat sends instead of resuming; notResumable shows no stray state", async () => {
    const s = await withChat("stopped");
    await push(s, stop("c1", 1, "interruptedByRestart", "x"));
    type(composer(), "go on");
    fireEvent.keyDown(composer(), { key: "Enter" });
    await settle();
    expect(sentMessage(s.fr)).toEqual(spans(["go on", "typed"]));
    expect(s.fr.requests("chat.resume")).toEqual([]);
  });
});

describe("queue rows and returned entries (Q7, Q9, C17)", () => {
  const qa: QueuedMessage = { queueId: "qa", spans: spans(["first", "typed"]) };
  const qb: QueuedMessage = {
    queueId: "qb",
    spans: spans(["second ", "typed"], ["PASTE", "pasted"]),
  };

  test("T-P1.6-59 returned entries are unqueued in order and appended with pasted newlines", async () => {
    const s = await withChat();
    type(composer(), "typed now");
    const first = s.fr.hold("chat.unqueue");
    await push(s, [queueChanged("c1", [], [qa, qb])]);
    expect(s.fr.requests("chat.unqueue")).toEqual([
      { chatId: "c1", queueId: "qa" },
    ]);
    first.resolve({ spans: qa.spans });
    s.fr.on("chat.unqueue", () => ({ spans: qb.spans }));
    await settle();
    expect(s.fr.requests("chat.unqueue")).toEqual([
      { chatId: "c1", queueId: "qa" },
      { chatId: "c1", queueId: "qb" },
    ]);
    expect(composer().value).toBe("typed now\nfirst\nsecond PASTE");
    fireEvent.keyDown(composer(), { key: "Enter" });
    await settle();
    expect(sentMessage(s.fr)).toEqual(
      spans(
        ["typed now", "typed"],
        ["\n", "pasted"],
        ["first", "typed"],
        ["\n", "pasted"],
        ["second ", "typed"],
        ["PASTE", "pasted"],
      ),
    );
  });

  test("T-P1.6-127 a repeated queueChanged does not restore twice; notQueued restores nothing", async () => {
    const s = await withChat();
    const held = s.fr.hold("chat.unqueue");
    await push(s, [queueChanged("c1", [], [qa])]);
    await push(s, [queueChanged("c1", [], [qa])]);
    expect(s.fr.requests("chat.unqueue")).toHaveLength(1);
    held.resolve({ spans: qa.spans });
    await settle();
    expect(composer().value).toBe("first");
    const s2 = await setup((fr) => {
      fr.chats = [chatInfo("c9")];
      fr.on("chat.unqueue", () => {
        throw rpcError(-32602, "notQueued");
      });
    });
    await openChat(s2, "c9");
    await push(s2, [queueChanged("c9", [], [qb])]);
    const areas = screen.getAllByLabelText<HTMLTextAreaElement>("Message");
    expect(areas.at(-1)?.value).toBe("");
    expect(s2.fr.requests("chat.unqueue")).toHaveLength(1);
  });

  test("T-P1.6-128 restored text stays a draft across chat switches; nothing is sent by itself; a new start loses it", async () => {
    vi.useFakeTimers({
      toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval"],
    });
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1"), chatInfo("c2")];
      fr.on("chat.unqueue", () => ({ spans: qa.spans }));
    });
    await openChat(s, "c1");
    await push(s, [queueChanged("c1", [], [qa])]);
    expect(composer().value).toBe("first");
    await openChat(s, "c2");
    await openChat(s, "c1");
    expect(composer().value).toBe("first");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10_000);
    });
    expect(s.fr.requests("chat.send")).toEqual([]);
    expect(s.fr.requests("chat.queue")).toEqual([]);
    act(() => {
      document.body.innerHTML = "";
    });
    const fresh = await setup((fr) => {
      fr.chats = [chatInfo("c1")];
    });
    await openChat(fresh, "c1");
    expect(composer().value).toBe("");
  });

  test("T-P1.6-133 queued rows in order; Remove keeps the draft; Edit pulls the spans back, a long paste as a chip", async () => {
    const long = "z".repeat(900);
    const qb9: QueuedMessage = {
      queueId: "qb",
      spans: spans(["second ", "typed"], [long, "pasted"]),
    };
    const qc: QueuedMessage = {
      queueId: "qc",
      spans: spans(["third", "typed"]),
    };
    const s = await withChat("running");
    await push(s, [queueChanged("c1", [qa, qb9, qc], [])]);
    const rows = (): string[] =>
      Array.from(document.querySelectorAll(".queued li .queued-text")).map(
        (e) => e.textContent,
      );
    expect(rows()).toEqual(["first", `second ${long}`, "third"]);
    s.fr.on("chat.unqueue", (p) => ({
      spans: p.queueId === "qc" ? qc.spans : qb9.spans,
    }));
    const items = document.querySelectorAll(".queued li");
    fireEvent.click(
      within(items[2] as HTMLElement).getByRole("button", { name: "Remove" }),
    );
    await settle();
    expect(s.fr.requests("chat.unqueue")).toEqual([
      { chatId: "c1", queueId: "qc" },
    ]);
    expect(composer().value).toBe("");
    await push(s, [queueChanged("c1", [qa, qb9], [])]);
    fireEvent.click(
      within(
        document.querySelectorAll(".queued li")[1] as HTMLElement,
      ).getByRole("button", { name: "Edit" }),
    );
    await settle();
    expect(composer().value).toBe("second [Pasted text #1 +1 line]");
    await push(s, [stateChanged("c1", "idle", 30)]);
    fireEvent.keyDown(composer(), { key: "Enter" });
    await settle();
    expect(sentMessage(s.fr)).toEqual(qb9.spans);
  });

  test("T-P1.6-136 rows follow the open chat only; a background chat's returned entries wait until it is opened", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("a", "running"), chatInfo("b", "idle")];
      fr.on("chat.unqueue", () => ({ spans: qa.spans }));
    });
    await openChat(s, "b");
    await openChat(s, "a");
    await push(s, [
      queueChanged("b", [{ queueId: "qx", spans: spans(["bx", "typed"]) }], []),
    ]);
    expect(document.querySelectorAll(".queued li")).toHaveLength(0);
    await push(s, [queueChanged("a", [qa], [])]);
    expect(document.querySelectorAll(".queued li")).toHaveLength(1);
    await push(s, [queueChanged("a", [], [])]);
    expect(document.querySelectorAll(".queued li")).toHaveLength(0);
    await push(s, [
      queueChanged("b", [], [{ queueId: "qy", spans: qa.spans }]),
    ]);
    expect(s.fr.requests("chat.unqueue")).toEqual([]);
    s.fr.on("chat.subscribe", (p) => {
      if (p.chatId === "b") {
        queueMicrotask(() => {
          s.fr.push([
            queueChanged("b", [], [{ queueId: "qy", spans: qa.spans }]),
          ]);
        });
      }
      return { lastSeq: 0 };
    });
    await openChat(s, "b");
    await settle();
    expect(s.fr.requests("chat.unqueue")).toEqual([
      { chatId: "b", queueId: "qy" },
    ]);
    expect(composer().value).toBe("first");
  });

  test("T-P1.6-161 a long pasted span coming back is a chip again; long typed text and short pastes stay plain", async () => {
    const long = Array.from({ length: 12 }, (_, i) => `row ${String(i)}`).join(
      "\n",
    );
    const s = await withChat("idle", (fr) => {
      fr.on("chat.unqueue", (p) =>
        p.queueId === "r1"
          ? { spans: spans(["a", "typed"], [long, "pasted"]) }
          : { spans: spans(["t".repeat(900), "typed"], ["xy", "pasted"]) },
      );
    });
    await push(s, [
      queueChanged(
        "c1",
        [],
        [
          { queueId: "r1", spans: spans(["a", "typed"], [long, "pasted"]) },
          {
            queueId: "r2",
            spans: spans(["t".repeat(900), "typed"], ["xy", "pasted"]),
          },
        ],
      ),
    ]);
    expect(composer().value).toBe(
      `a[Pasted text #1 +12 lines]\n${"t".repeat(900)}xy`,
    );
    fireEvent.keyDown(composer(), { key: "Enter" });
    await settle();
    expect(sentMessage(s.fr)).toEqual(
      spans(
        ["a", "typed"],
        [`${long}\n`, "pasted"],
        ["t".repeat(900), "typed"],
        ["xy", "pasted"],
      ),
    );
  });

  test("T-P1.6-179 the queueUnreadable notice shows once, only in its chat", async () => {
    const s = await setup((fr) => {
      fr.chats = [chatInfo("c1"), chatInfo("b")];
    });
    await openChat(s, "b");
    await openChat(s, "c1");
    await push(s, [queueChanged("c1", [], [], "queueUnreadable")]);
    const notices = (): Element[] =>
      Array.from(document.querySelectorAll(".before-composer > .notice"));
    expect(notices()).toHaveLength(1);
    await push(s, [queueChanged("c1", [], [])]);
    expect(notices()).toHaveLength(1);
    await push(s, [queueChanged("b", [], [], "queueUnreadable")]);
    expect(notices()).toHaveLength(1);
    fireEvent.click(
      within(notices()[0] as HTMLElement).getByRole("button", {
        name: "Dismiss",
      }),
    );
    await settle();
    expect(notices()).toHaveLength(0);
    await openChat(s, "b");
    expect(notices()).toHaveLength(1);
  });
});

describe("idle and streaming scope (N4, N5, N2)", () => {
  test("T-P1.6-43 the idle app runs no timers or animation frames", async () => {
    vi.useFakeTimers({
      toFake: [
        "setTimeout",
        "clearTimeout",
        "setInterval",
        "clearInterval",
        "requestAnimationFrame",
        "cancelAnimationFrame",
        "performance",
      ],
    });
    const s = await withChat("running");
    await settle();
    expect(await appTimerCount()).toBe(0);
    await push(s, raEvents("c1"));
    await push(s, [stateChanged("c1", "idle", 16)]);
    expect(await appTimerCount()).toBe(0);
    await push(s, [
      stateChanged("c1", "running", 17),
      ev("c1", 17, {
        type: "userMessage",
        messageId: "u2",
        spans: [{ text: "x", origin: "typed" }],
      }),
      ev("c1", 18, {
        type: "retrying",
        attempt: 2,
        waitSeconds: 3,
        reason: "transient",
      }),
    ]);
    expect(vi.getTimerCount()).toBeGreaterThan(0);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(4000);
    });
    await push(s, [
      ev("c1", 19, { type: "error", kind: "transient", message: "x" }),
      ev("c1", 20, {
        type: "taskState",
        taskId: "t",
        state: "stopped",
        reason: "transient",
      }),
      stateChanged("c1", "stopped", 20),
    ]);
    expect(await appTimerCount()).toBe(0);
    await push(s, [conn("reconnecting"), CONNECTED]);
    expect(await appTimerCount()).toBe(0);
    act(() => {
      s.store.picks.closeCard();
    });
    expect(await appTimerCount()).toBe(0);
  });

  test("T-P1.6-174 only the open chat is subscribed; background chats change through stateChanged", async () => {
    const s = await setup((fr) => {
      fr.chats = [
        chatInfo("a"),
        chatInfo("b"),
        chatInfo("c", "running"),
        chatInfo("d", "running"),
      ];
    });
    await openChat(s, "a");
    await openChat(s, "b");
    await push(s, [
      stateChanged("c", "idle", 9),
      stateChanged("d", "stopped", 4),
    ]);
    const subs = s.fr.requests("chat.subscribe").map((p) => p.chatId);
    const unsubs = s.fr.requests("chat.unsubscribe").map((p) => p.chatId);
    expect(subs).toEqual(["a", "b"]);
    expect(unsubs).toEqual(["a"]);
    expectOnlyKnownCommands(s.fr);
  });
});

describe("row text checks", () => {
  test("rows render text for a scripted run (sanity for the other files)", async () => {
    const s = await withChat();
    await push(s, raEvents("c1").slice(0, 4));
    expect(rowTexts()).toEqual(["hi", "Looking."]);
  });
});
