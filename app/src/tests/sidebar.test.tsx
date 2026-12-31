// @vitest-environment jsdom
// The sidebar upgrade: titles, last-activity order, project groups, the header + and the row menu (p1.6-app-tests.md T-P1.6-209 to 222), layer 1.
import { act, cleanup, fireEvent, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import type { BatchItem } from "../relay/types";
import {
  type Setup,
  appTimerCount,
  chatInfo,
  composer,
  conn,
  ev,
  note,
  push,
  settle,
  setup,
  stateChanged,
  type as typeText,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const DAY = "2026-12-10";
const NOW = `${DAY}T12:00:00.000Z`;

function info(chatId: string, patch: Partial<ChatInfo>): ChatInfo {
  return { ...chatInfo(chatId, "idle", 1), ...patch };
}

// The cases' Pre: alpha (a1, worktree a2), beta (b1), gamma without projectPath (c1).
function preList(): ChatInfo[] {
  return [
    info("a1", {
      projectId: "pa",
      projectPath: "C:\\work\\alpha",
      folder: "C:\\work\\alpha",
      title: "fix the login bug",
      lastActivityAt: `${DAY}T10:00:00.000Z`,
      createdAt: "2026-12-01T10:00:00Z",
    }),
    info("a2", {
      projectId: "pa",
      projectPath: "C:\\work\\alpha",
      folder: "C:\\work\\alpha-wt",
      lastActivityAt: `${DAY}T10:30:00.000Z`,
      createdAt: "2026-12-02T10:00:00Z",
    }),
    info("b1", {
      projectId: "pb",
      projectPath: "C:\\work\\beta",
      folder: "C:\\work\\beta",
      lastSeq: 6,
      lastActivityAt: `${DAY}T09:00:00.000Z`,
      createdAt: "2026-12-03T10:00:00Z",
    }),
    info("c1", {
      projectId: "pc",
      folder: "C:\\work\\gamma",
      lastActivityAt: `${DAY}T11:00:00.000Z`,
      createdAt: "2026-11-30T10:00:00Z",
    }),
  ];
}

async function sidebarOf(chats: ChatInfo[] = preList()): Promise<Setup> {
  return setup((fr) => {
    fr.chats = chats;
    fr.on("chat.create", (p) => {
      fr.chats = [
        info("n1", {
          projectId: "pn",
          folder: String(p.folder),
          lastActivityAt: `${DAY}T11:59:00.000Z`,
          title: null,
        }),
        ...fr.chats,
      ];
      return { chatId: "n1", projectId: "pn" };
    });
  });
}

function must<T>(v: T | null | undefined): T {
  if (v === null || v === undefined) {
    throw new Error("missing");
  }
  return v;
}

function nav(): HTMLElement {
  return must(document.querySelector<HTMLElement>("nav.sidebar"));
}

function groupOf(projectId: string): HTMLElement {
  return must(
    document.querySelector<HTMLElement>(
      `.chat-group[data-project="${projectId}"]`,
    ),
  );
}

function toggleOf(projectId: string): HTMLButtonElement {
  return must(
    groupOf(projectId).querySelector<HTMLButtonElement>(".group-toggle"),
  );
}

function headerPlusOf(projectId: string): HTMLButtonElement {
  return must(
    groupOf(projectId).querySelector<HTMLButtonElement>(
      ".group-head .new-here",
    ),
  );
}

function itemOf(chatId: string): HTMLElement {
  return must(
    document.querySelector<HTMLElement>(`.chat-item[data-chat="${chatId}"]`),
  );
}

function rowOf(chatId: string): HTMLButtonElement {
  return must(itemOf(chatId).querySelector<HTMLButtonElement>(".chat-row"));
}

function headers(): string[] {
  return Array.from(document.querySelectorAll(".group-toggle .group-name")).map(
    (e) => e.textContent,
  );
}

function rowsIn(projectId: string): string[] {
  return Array.from(groupOf(projectId).querySelectorAll(".chat-item")).map(
    (e) => e.getAttribute("data-chat") ?? "",
  );
}

function rowOrder(): string[] {
  return Array.from(document.querySelectorAll(".chat-item")).map(
    (e) => e.getAttribute("data-chat") ?? "",
  );
}

function titleOf(chatId: string): string {
  return must(itemOf(chatId).querySelector(".chat-title")).textContent;
}

function timeLine(chatId: string): string {
  return must(itemOf(chatId).querySelector(".chat-created")).textContent;
}

function whereOf(chatId: string): string | null {
  return itemOf(chatId).querySelector(".chat-where")?.textContent ?? null;
}

async function click(b: HTMLElement): Promise<void> {
  act(() => {
    b.click();
  });
  await settle();
}

async function openMenu(chatId: string): Promise<HTMLElement> {
  await click(
    must(itemOf(chatId).querySelector<HTMLButtonElement>(".row-more")),
  );
  return within(itemOf(chatId)).getByRole("menu");
}

function stateWithActivity(
  chatId: string,
  lastSeq: number,
  lastActivityAt?: string,
): BatchItem {
  const params: Record<string, unknown> = {
    chatId,
    state: "running",
    lastSeq,
    pendingAsk: false,
  };
  if (lastActivityAt !== undefined) {
    params.lastActivityAt = lastActivityAt;
  }
  return note("chat.stateChanged", params);
}

function fakeClock(at = NOW): void {
  vi.useFakeTimers({
    toFake: [
      "setTimeout",
      "clearTimeout",
      "setInterval",
      "clearInterval",
      "Date",
    ],
  });
  vi.setSystemTime(new Date(at));
}

describe("sidebar upgrade (T1 to T5)", () => {
  test("T-P1.6-209 a row leads with its title, else its folder name; a title with markup shows as text", async () => {
    await sidebarOf([
      ...preList().map((c) => (c.chatId === "a1" ? c : { ...c, title: null })),
      info("m1", {
        projectId: "pm",
        folder: "C:\\work\\markup",
        title: "<b>bold</b> & co",
      }),
    ]);
    expect(titleOf("a1")).toBe("fix the login bug");
    expect(titleOf("a2")).toBe("alpha-wt");
    expect(titleOf("b1")).toBe("beta");
    expect(titleOf("c1")).toBe("gamma");
    expect(titleOf("m1")).toBe("<b>bold</b> & co");
    expect(nav().querySelector("b")).toBeNull();
    expect(rowOf("a1").title).toBe("fix the login bug\nC:\\work\\alpha");
    expect(rowOf("b1").title).toBe("C:\\work\\beta");
  });

  test("T-P1.6-210 one header per project, named from projectPath with the full path as tooltip; the newest chat's folder without one", async () => {
    await sidebarOf();
    expect(headers()).toEqual(["gamma", "alpha", "beta"]);
    expect(toggleOf("pa").title).toBe("C:\\work\\alpha");
    expect(toggleOf("pb").title).toBe("C:\\work\\beta");
    expect(toggleOf("pc").title).toBe("C:\\work\\gamma");
    expect(rowsIn("pa").sort()).toEqual(["a1", "a2"]);
    expect(rowsIn("pb")).toEqual(["b1"]);
    expect(rowsIn("pc")).toEqual(["c1"]);
    expect(
      within(nav()).queryAllByText("alpha-wt", { selector: ".group-name" }),
    ).toHaveLength(0);
  });

  test("T-P1.6-211 groups and rows newest activity first; createdAt when an older daemon sends no lastActivityAt", async () => {
    await sidebarOf();
    expect(rowOrder()).toEqual(["c1", "a2", "a1", "b1"]);
    cleanup();
    await sidebarOf(
      preList().map((c) => {
        const older = { ...c };
        delete older.lastActivityAt;
        delete older.projectPath;
        delete older.title;
        return older;
      }),
    );
    expect(rowOrder()).toEqual(["b1", "a2", "a1", "c1"]);
    expect(headers()).toEqual(["beta", "alpha-wt", "gamma"]);
  });

  test("T-P1.6-212 headers collapse and expand for the window session only; all start expanded", async () => {
    const s = await sidebarOf();
    for (const p of ["pa", "pb", "pc"]) {
      expect(toggleOf(p).getAttribute("aria-expanded"), p).toBe("true");
    }
    await click(toggleOf("pa"));
    expect(toggleOf("pa").getAttribute("aria-expanded")).toBe("false");
    expect(rowsIn("pa")).toEqual([]);
    expect(rowOrder()).toEqual(["c1", "b1"]);
    const lists = s.fr.requests("chat.list").length;
    await push(s, [stateChanged("a1", "running", 9)]);
    await push(s, [stateChanged("zz", "running", 1)]);
    expect(s.fr.requests("chat.list")).toHaveLength(lists + 1);
    expect(rowsIn("pa")).toEqual([]);
    await click(toggleOf("pa"));
    expect(rowsIn("pa")).toEqual(["a2", "a1"]);
    await click(toggleOf("pb"));
    expect(localStorage.length + sessionStorage.length).toBe(0);
    cleanup();
    await sidebarOf();
    for (const p of ["pa", "pb", "pc"]) {
      expect(toggleOf(p).getAttribute("aria-expanded"), p).toBe("true");
    }
    expect(rowOrder()).toEqual(["c1", "a2", "a1", "b1"]);
  });

  test("T-P1.6-213 the header + creates in the folder of the group's most recent chat, no picker; disabled while not connected; rows have no + of their own", async () => {
    const s = await sidebarOf();
    for (const id of ["a1", "a2", "b1", "c1"]) {
      expect(itemOf(id).querySelector(".new-here"), id).toBeNull();
    }
    expect(headerPlusOf("pa").getAttribute("aria-label")).toBe(
      "New chat in alpha",
    );
    await click(headerPlusOf("pa"));
    expect(s.fr.requests("chat.create")).toEqual([
      { folder: "C:\\work\\alpha-wt" },
    ]);
    expect(s.store.getSnapshot().openChatId).toBe("n1");
    await click(headerPlusOf("pb"));
    expect(s.fr.requests("chat.create")).toEqual([
      { folder: "C:\\work\\alpha-wt" },
      { folder: "C:\\work\\beta" },
    ]);
    expect(s.fr.commands("pick_folder")).toHaveLength(0);
    await push(s, [conn("reconnecting")]);
    expect(headerPlusOf("pc").disabled).toBe(true);
    fireEvent.click(headerPlusOf("pc"));
    await settle();
    expect(s.fr.requests("chat.create")).toHaveLength(2);
  });

  test("T-P1.6-214 the row menu has Rename, New chat in this folder and Delete chat; it creates in the row's folder without opening the row", async () => {
    const s = await sidebarOf();
    const menu = await openMenu("a1");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((b) => b.textContent),
    ).toEqual(["Rename F2", "New chat in this folder", "Delete chat"]);
    fireEvent.keyDown(menu, { key: "Escape" });
    await settle();
    const wt = await openMenu("a2");
    await click(
      within(wt).getByRole("menuitem", { name: "New chat in this folder" }),
    );
    expect(s.fr.requests("chat.create")).toEqual([
      { folder: "C:\\work\\alpha-wt" },
    ]);
    expect(s.fr.requests("chat.subscribe").map((p) => p.chatId)).toEqual([
      "n1",
    ]);
    expect(document.querySelector('[role="menu"]')).toBeNull();
    expect(s.fr.commands("pick_folder")).toHaveLength(0);
    await push(s, [conn("reconnecting")]);
    const off = await openMenu("b1");
    const item = within(off).getByRole<HTMLButtonElement>("menuitem", {
      name: "New chat in this folder",
    });
    expect(item.disabled).toBe(true);
    fireEvent.click(item);
    await settle();
    expect(s.fr.requests("chat.create")).toHaveLength(1);
  });

  test("T-P1.6-215 the folder name follows the time only when it differs from the project path; the row tooltip is the chat's title above its folder", async () => {
    await sidebarOf([
      ...preList(),
      info("a3", {
        projectId: "pa",
        projectPath: "C:\\work\\alpha",
        folder: "c:\\work\\ALPHA\\",
        lastActivityAt: `${DAY}T08:00:00.000Z`,
      }),
      info("c2", {
        projectId: "pc",
        folder: "C:\\work\\gamma-2",
        lastActivityAt: `${DAY}T07:00:00.000Z`,
      }),
    ]);
    expect(whereOf("a2")).toBe("alpha-wt");
    expect(timeLine("a2").endsWith(" · alpha-wt")).toBe(true);
    for (const id of ["a1", "a3", "b1", "c1"]) {
      expect(whereOf(id), id).toBeNull();
    }
    expect(whereOf("c2")).toBe("gamma-2");
    expect(rowOf("a2").title).toBe("a2-folder\nC:\\work\\alpha-wt");
    expect(rowOf("a3").title).toBe("a3-folder\nc:\\work\\ALPHA\\");
  });

  test("T-P1.6-216 relative time: now, minutes, hours, weekday within a week, then the date; one 60 s sidebar timer refreshes it", async () => {
    fakeClock();
    const intervals = vi.spyOn(window, "setInterval");
    const clears = vi.spyOn(window, "clearInterval");
    const at = (id: string, when: string): ChatInfo =>
      info(id, {
        projectId: `p-${id}`,
        folder: `C:\\w\\${id}`,
        lastActivityAt: when,
      });
    const weekday = (when: string): string =>
      new Date(when).toLocaleDateString(undefined, { weekday: "short" });
    await sidebarOf([
      at("t0", `${DAY}T11:59:30.000Z`),
      at("t1", `${DAY}T11:55:00.000Z`),
      at("t2", `${DAY}T11:01:00.000Z`),
      at("t3", `${DAY}T11:00:00.000Z`),
      at("t4", `${DAY}T09:00:00.000Z`),
      at("t5", "2026-12-09T12:00:01.000Z"),
      at("t6", "2026-12-09T12:00:00.000Z"),
      at("t7", "2026-12-03T12:00:01.000Z"),
      at("t8", "2026-12-03T12:00:00.000Z"),
      at("t9", "2026-12-01T12:00:00.000Z"),
    ]);
    expect(timeLine("t0")).toBe("now");
    expect(timeLine("t1")).toBe("5m");
    expect(timeLine("t2")).toBe("59m");
    expect(timeLine("t3")).toBe("1h");
    expect(timeLine("t4")).toBe("3h");
    expect(timeLine("t5")).toBe("23h");
    expect(timeLine("t6")).toBe(weekday("2026-12-09T12:00:00.000Z"));
    expect(timeLine("t7")).toBe(weekday("2026-12-03T12:00:01.000Z"));
    const dated = [timeLine("t8"), timeLine("t9")];
    for (const d of dated) {
      expect(d).not.toMatch(/^(now|\d+[mh])$/);
      expect(d).not.toBe(weekday("2026-12-01T12:00:00.000Z"));
      expect(d).not.toBe(weekday("2026-12-03T12:00:00.000Z"));
    }
    expect(dated[0]).not.toBe(dated[1]);
    const minute = intervals.mock.calls.filter(([, ms]) => ms === 60_000);
    expect(minute).toHaveLength(1);
    expect(intervals.mock.calls).toHaveLength(1);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60_000);
    });
    expect(timeLine("t0")).toBe("1m");
    expect(timeLine("t1")).toBe("6m");
    expect(timeLine("t2")).toBe("1h");
    expect(intervals.mock.calls).toHaveLength(1);
    const handle = intervals.mock.results[0]?.value as unknown;
    cleanup();
    expect(clears.mock.calls.map(([h]) => h as unknown)).toContain(handle);
  });

  test("T-P1.6-220 the minute timer stops while the window is hidden; showing it refreshes the times at once and restarts it", async () => {
    fakeClock();
    const visibility = vi.spyOn(document, "visibilityState", "get");
    const setHidden = (hidden: boolean) => {
      visibility.mockReturnValue(hidden ? "hidden" : "visible");
      act(() => {
        document.dispatchEvent(new Event("visibilitychange"));
      });
    };
    visibility.mockReturnValue("visible");
    const intervals = vi.spyOn(window, "setInterval");
    await sidebarOf([
      info("t0", {
        projectId: "p0",
        folder: "C:\\w\\t0",
        lastActivityAt: `${DAY}T11:59:30.000Z`,
      }),
    ]);
    expect(timeLine("t0")).toBe("now");
    expect(vi.getTimerCount()).toBe(1);
    setHidden(true);
    expect(vi.getTimerCount()).toBe(0);
    expect(await appTimerCount()).toBe(0);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10 * 60_000);
    });
    expect(timeLine("t0")).toBe("now");
    expect(intervals.mock.calls).toHaveLength(1);
    setHidden(false);
    expect(timeLine("t0")).toBe("10m");
    expect(intervals.mock.calls).toHaveLength(2);
    expect(intervals.mock.calls[1]?.[1]).toBe(60_000);
    expect(vi.getTimerCount()).toBe(1);
    expect(await appTimerCount()).toBe(0);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60_000);
    });
    expect(timeLine("t0")).toBe("11m");
    setHidden(false);
    expect(vi.getTimerCount()).toBe(1);
  });

  test("T-P1.6-217 a state change with a newer lastActivityAt moves the chat and its group up without a reload; a stale one changes nothing", async () => {
    const s = await sidebarOf();
    const lists = s.fr.requests("chat.list").length;
    await push(s, [stateWithActivity("b1", 7, `${DAY}T10:45:00.000Z`)]);
    expect(headers()).toEqual(["gamma", "beta", "alpha"]);
    expect(s.store.getSnapshot().sidebar.b1?.info.lastActivityAt).toBe(
      `${DAY}T10:45:00.000Z`,
    );
    await push(s, [stateWithActivity("b1", 5, `${DAY}T11:45:00.000Z`)]);
    expect(s.store.getSnapshot().sidebar.b1?.info.lastActivityAt).toBe(
      `${DAY}T10:45:00.000Z`,
    );
    await push(s, [stateWithActivity("b1", 9)]);
    expect(s.store.getSnapshot().sidebar.b1?.info.lastActivityAt).toBe(
      `${DAY}T10:45:00.000Z`,
    );
    await push(s, [stateWithActivity("a1", 10, `${DAY}T11:50:00.000Z`)]);
    expect(headers()).toEqual(["alpha", "gamma", "beta"]);
    expect(rowsIn("pa")).toEqual(["a1", "a2"]);
    expect(s.fr.requests("chat.list")).toHaveLength(lists);
  });

  test("T-P1.6-218 Up and Down move across group names and rows, skipping a collapsed group's rows (B2 TB2)", async () => {
    await sidebarOf();
    const focusRow = (id: string) => {
      act(() => {
        rowOf(id).focus();
      });
    };
    const key = async (k: string) => {
      fireEvent.keyDown(must(document.activeElement), { key: k });
      await settle();
    };
    const focused = () =>
      document.activeElement
        ?.closest(".chat-item")
        ?.getAttribute("data-chat") ??
      document.activeElement
        ?.closest(".chat-group")
        ?.getAttribute("data-project");
    focusRow("c1");
    const seen: (string | null | undefined)[] = [];
    for (let i = 0; i < 5; i += 1) {
      await key("ArrowDown");
      seen.push(focused());
    }
    expect(seen).toEqual(["pa", "a2", "a1", "pb", "b1"]);
    await key("ArrowDown");
    expect(focused()).toBe("b1");
    await click(toggleOf("pa"));
    focusRow("c1");
    await key("ArrowDown");
    expect(focused()).toBe("pa");
    await key("ArrowDown");
    expect(focused()).toBe("pb");
    await key("ArrowUp");
    await key("ArrowUp");
    expect(focused()).toBe("c1");
  });

  test("T-P1.6-219 the rules notice names the project like its header", async () => {
    const s = await sidebarOf();
    const rules = (projectId: string): BatchItem =>
      note("rules.status", {
        projectId,
        state: "changedOutside",
        hash: "h1",
        file: `C:\\h\\rules\\${projectId}.toml`,
        changes: [],
        ignoredRuleIds: [],
      });
    await push(s, [rules("pa"), rules("pc")]);
    const lines = Array.from(document.querySelectorAll(".notice.rules")).map(
      (e) => e.textContent.replace(/\s+/g, " "),
    );
    expect(lines).toHaveLength(2);
    expect(lines.some((l) => l.includes("rules for alpha were"))).toBe(true);
    expect(lines.some((l) => l.includes("alpha-wt"))).toBe(false);
    expect(lines.some((l) => l.includes("rules for gamma were"))).toBe(true);
  });
});

describe("a new chat's title during the session (PR 144 review)", () => {
  function stateNote(params: Record<string, unknown>): BatchItem {
    return note("chat.stateChanged", { pendingAsk: false, ...params });
  }

  test("T-P1.6-221 the first message's stateChanged titles a new chat's row without a list reload", async () => {
    const s = await setup((fr) => {
      fr.chats = [];
      fr.on("chat.create", (p) => {
        fr.chats = [
          info("n1", {
            projectId: "pn",
            folder: String(p.folder),
            lastSeq: 0,
            title: null,
          }),
        ];
        return { chatId: "n1", projectId: "pn" };
      });
    });
    fireEvent.click(
      within(nav()).getByRole("button", { name: /^New chat Ctrl\+N$/ }),
    );
    await settle();
    expect(s.store.getSnapshot().openChatId).toBe("n1");
    expect(titleOf("n1")).toBe("picked");
    const el = composer();
    typeText(el, "fix the bug");
    fireEvent.keyDown(el, { key: "Enter" });
    await settle();
    expect(s.fr.requests("chat.send")).toHaveLength(1);
    const lists = s.fr.requests("chat.list").length;
    await push(s, [
      stateNote({
        chatId: "n1",
        state: "running",
        lastSeq: 1,
        title: "fix the bug",
      }),
      ev("n1", 1, {
        type: "userMessage",
        messageId: "u1",
        spans: [{ text: "fix the bug", origin: "typed" }],
      }),
    ]);
    expect(titleOf("n1")).toBe("fix the bug");
    await push(s, [stateNote({ chatId: "n1", state: "idle", lastSeq: 3 })]);
    expect(titleOf("n1")).toBe("fix the bug");
    expect(s.fr.requests("chat.list")).toHaveLength(lists);
  });

  test("T-P1.6-222 a list at the same seq fills the title, project path and activity a notification lacked; the notification's state still wins the tie", async () => {
    const s = await sidebarOf([
      info("n1", {
        projectId: "pn",
        folder: "C:\\work\\repo",
        lastSeq: 0,
        title: null,
      }),
    ]);
    await push(s, [stateNote({ chatId: "n1", state: "running", lastSeq: 1 })]);
    expect(titleOf("n1")).toBe("repo");
    const later = `${DAY}T11:00:00.000Z`;
    s.fr.chats = [
      info("n1", {
        projectId: "pn",
        folder: "C:\\work\\repo",
        projectPath: "C:\\work\\main",
        lastSeq: 1,
        state: "idle",
        title: "fix the bug",
        lastActivityAt: later,
      }),
    ];
    await act(async () => {
      await s.store.loadList(false);
    });
    expect(titleOf("n1")).toBe("fix the bug");
    expect(headers()).toEqual(["main"]);
    expect(whereOf("n1")).toBe("repo");
    const held = s.store.getSnapshot().sidebar.n1?.info;
    expect(held?.lastActivityAt).toBe(later);
    expect(held?.state).toBe("running");
    s.fr.chats = [
      info("n1", {
        projectId: "pn",
        folder: "C:\\work\\repo",
        lastSeq: 1,
        title: "something else",
      }),
    ];
    await act(async () => {
      await s.store.loadList(false);
    });
    expect(titleOf("n1")).toBe("fix the bug");
    expect(headers()).toEqual(["main"]);
  });
});
