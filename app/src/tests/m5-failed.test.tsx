// @vitest-environment jsdom
// A save that failed after its form was left (m5-memory-view-tests.md): T-M5-201 to 203.
import { cleanup } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { MemoryStatus } from "../generated/MemoryStatus";
import type { AllowedMethod } from "../relay/types";
import { RelayFailure } from "./harness";
import { c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  ASSERT,
  H1,
  HELD,
  OK,
  C1,
  C2,
  POLITE,
  PROB,
  type S5,
  UNAV,
  WRITES,
  btn,
  commit,
  dlg,
  drop,
  esc1,
  focus,
  forget,
  h1,
  hold,
  inOrder,
  inside,
  maybe,
  memory,
  must,
  named,
  nameOf,
  openP,
  openRow,
  openUser,
  plain,
  press,
  reconnect,
  refuse,
  rowTitles,
  section,
  sent,
  shows,
  sidebar,
  stat,
  tap,
  text,
  titleOf,
  toggle,
  useM5Env,
} from "./m5-fixtures";
import {
  LABEL,
  type SB,
  T,
  back,
  besideSave,
  discard,
  drafts,
  elsewhere,
  errorAt,
  failed,
  failedLink,
  fill,
  form,
  fromMenu,
  noForm,
  notSaved,
  only,
  openB,
  pick,
  save,
  store,
  summary,
  title,
  toAdd,
  toArrange,
  toDeleted,
  toEdit,
  toGroup,
  toLinks,
  toMemory,
  toMove,
  toRestore,
  type,
  under,
} from "./m5b-fixtures";
import { chatRow } from "./o9-fixtures";

useM5Env(["pick_folder"]);

const EDIT = (id: string): string =>
  notSaved(c("FM-1", { title: titleOf(id) }, 1));
const firstNamed = (name: string): HTMLButtonElement =>
  must(named(form(), name)[0]);
const chat = (id: string): Promise<void> => tap(chatRow(id));
const settings = (): Promise<void> => tap(btn("Settings for alpha", sidebar()));
const newChat = (): Promise<void> =>
  tap(must(sidebar().querySelector(".new-chat")));

const openA2 = async (): Promise<void> => {
  await openP();
  if (!rowTitles().includes(titleOf(A2))) {
    await toggle(titleOf(H1));
  }
  await openRow(titleOf(A2));
};
const editA2 = async (): Promise<void> => {
  await openA2();
  await tap(btn(T("ND-53", 0)));
};

// Saves the open form, goes away, and then the answer is a refusal.
async function fails(
  s: S5,
  method: AllowedMethod = "memory.edit",
  away: () => Promise<void> = () => openP(),
  error: RelayFailure = refuse("busy"),
): Promise<void> {
  const write = hold(s, method);
  await tap(save());
  await away();
  const { status } = (error.data ?? {}) as { status?: MemoryStatus };
  s.w.status = status ?? s.w.status;
  await write.fail(error);
}
async function failedEdit(
  away?: () => Promise<void>,
  error?: RelayFailure,
): Promise<SB> {
  const s = await openB();
  await toEdit(A1);
  await type(title(), "Typed title");
  await fails(s, "memory.edit", away, error);
  return s;
}
const writes = (s: S5): number =>
  WRITES.reduce((n, m) => n + sent(s, m).length, 0);

describe("T-M5-201 The line (FM8, ES9, KB5)", () => {
  const problem = refuse("checkFailed", {
    problems: [PROB("empty", { id: A1, field: "summary" })],
    more: 0,
  });

  it("names the form, and leads to it with its text and problems", async () => {
    const s = await failedEdit(undefined, problem);
    expect(failed()).toEqual([EDIT(A1)]);
    expect(text(failedLink())).toBe(c("FM-1", { title: titleOf(A1) }, 1));
    expect(nameOf(failedLink())).toBe(EDIT(A1));
    expect(text(must(failedLink().querySelector(".memory-name")))).toContain(
      titleOf(A1),
    );
    expect(memory().querySelectorAll(".memory-failed button")).toHaveLength(1);
    await tap(failedLink());
    expect(title().value).toBe("Typed title");
    expect(errorAt(LABEL.summary)).toBe(T("PB-1"));
    expect(failed()).toEqual([]);
    expect(writes(s)).toBe(1);
  });

  it("is on every memory page but the form's own", async () => {
    const s = await failedEdit();
    const once = (...then: string[]) => {
      expect(failed()).toEqual([EDIT(A1)]);
      inOrder(memory(), [T("PG-7"), EDIT(A1), ...then]);
      const line = must(document.querySelector(".memory-failed"));
      const after = line.compareDocumentPosition(h1());
      expect(after & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
      expect(line.closest(".settings-scroll")).not.toBeNull();
    };
    once(titleOf(H1));
    await openP("beta");
    once(T("LD-7"));
    await openUser();
    once();
    await openA2();
    once(T("ND-1", 0));
    await toMemory(A1);
    once(T("ND-1", 0));
    const list = must(section(T("ND-1", 7)).querySelector("ul"));
    await tap(must(list.querySelectorAll("button")[1]));
    once();
    await toDeleted();
    once("An old rule");
    await editA2();
    once(LABEL.title);
    await toLinks(A1);
    once();
    await openUser();
    await stat(s, HELD);
    once(T("HC-1"));
    await openP();
    once(T("SN-3").slice(0, 30));
    await stat(s, UNAV("ioFailed"));
    once(T("SN-4").slice(0, 30));
    await openUser();
    once(T("UN-1"));
    await stat(s, OK(C1));
    await toEdit(A1);
    expect(failed()).toEqual([]);
  });

  it("comes under LD-10", async () => {
    const s = await failedEdit();
    const write = hold(s, "memory.pin");
    await toMemory(H1);
    await tap(btn(T("ND-53", 1)));
    inOrder(memory(), [T("PG-7"), T("LD-10"), EDIT(A1)]);
    await write.release();
    expect(failed()).toEqual([EDIT(A1)]);
  });

  it("shows a stored title as text", async () => {
    const odd = "a\u202Eb\nc<b>d</b>";
    const s = await openB();
    store(s.w, A1, { title: odd });
    await openP();
    await tap(must(document.querySelectorAll(".memory-list, section")[0]));
    const at = rowTitles().findIndex((t) => t.includes("<b>d</b>"));
    await tap(
      must(memory().querySelectorAll('[role="treeitem"] .memory-name')[at]),
    );
    await tap(btn(T("ND-53", 0)));
    await type(summary(), "Typed.");
    await fails(s);
    expect(failed()).toEqual([notSaved(c("FM-1", { title: esc1(odd) }, 1))]);
    expect(nameOf(failedLink())).toContain("<b>d</b>");
    plain(failedLink());
  });

  it("isn't announced, and takes no focus", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(title(), "Typed title");
    const write = hold(s, "memory.edit");
    await tap(save());
    await openP();
    forget();
    focus(h1());
    await write.fail(refuse("busy"));
    expect(ASSERT()).toEqual([T("PB-81")]);
    expect(document.activeElement).toBe(h1());
    forget();
    for (const goes of [
      () => openP("beta"),
      openUser,
      openP,
      () => toMemory(A1),
    ]) {
      await goes();
      expect(failed()).toHaveLength(1);
      expect(document.activeElement).not.toBe(failedLink());
    }
    for (const said of [...POLITE(), ...ASSERT()]) {
      expect(said).not.toContain("Not saved");
      expect(said).not.toContain(T("PB-81"));
    }
  });

  it("isn't there in a window opened anew", async () => {
    await failedEdit();
    expect(failed()).toHaveLength(1);
    cleanup();
    await openB();
    await openP();
    expect(failed()).toEqual([]);
  });
});

describe("T-M5-202 One line for each draft, and when it goes (FM8)", () => {
  const fail = async (
    s: SB,
    opens: () => Promise<void>,
    error = refuse("busy"),
  ): Promise<void> => {
    await opens();
    await type(summary(), `${summary().value}!`);
    await fails(s, "memory.edit", undefined, error);
  };
  const two = async (): Promise<SB> => {
    const s = await openB();
    await editA2();
    await type(summary(), "A2 typed");
    await fail(s, () => toEdit(A1));
    await fail(s, editA2);
    expect(failed()).toEqual([EDIT(A1), EDIT(A2)]);
    return s;
  };

  it("the oldest failure first, and one for each", async () => {
    const s = await two();
    await tap(failedLink());
    expect(failed()).toEqual([EDIT(A2)]);
    await fails(s);
    expect(failed()).toEqual([EDIT(A2), EDIT(A1)]);
    await tap(failedLink(1));
    await fails(s);
    expect(failed()).toEqual([EDIT(A2), EDIT(A1)]);
  });

  it.each<[string, () => Promise<void>]>([
    ["its link", () => tap(failedLink())],
    [
      "TR-16",
      () => tap(must(drafts().find((d) => text(d).includes(titleOf(A1))))),
    ],
    ["Edit", () => toEdit(A1)],
  ])("goes when the form is opened by %s", async (_, opens) => {
    await failedEdit();
    await opens();
    expect(title().value).toBe("Typed title");
    expect(failed()).toEqual([]);
    await back();
    expect(noForm()).toBe(true);
    expect(failed()).toEqual([]);
    await openP("beta");
    expect(failed()).toEqual([]);
  });

  it("goes when a later reading finds the draft was saved", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(summary(), "Typed.");
    hold(s, "memory.edit");
    await tap(save());
    await openP();
    await drop(s);
    await reconnect(s);
    expect(failed()).toEqual([EDIT(A1)]);
    await tap(failedLink());
    const write = hold(s, "memory.edit");
    await tap(save());
    await openP();
    forget();
    s.answer("memory.edit", must(sent(s, "memory.edit").at(-1)));
    await write.fail(refuse("staleBase", { commit: C2 }));
    expect(failed()).toEqual([]);
    expect(drafts()).toEqual([]);
    expect(POLITE().filter((t) => t === T("FM-13"))).toHaveLength(1);
  });

  it("goes with its draft: deleted, or discarded", async () => {
    await two();
    await toMemory(A1);
    await fromMenu(T("ND-53", 7));
    await tap(btn(T("DR-7", 1), must(dlg())));
    expect(failed()).toEqual([EDIT(A2)]);
    await tap(failedLink());
    await tap(discard());
    expect(failed()).toEqual([]);
    await openP();
    expect(failed()).toEqual([]);
  });

  it.each<[string, () => Promise<void>]>([
    ["another chat", () => chat("c2")],
    ["a settings page", settings],
    ["the new-chat view", newChat],
    [
      "Ctrl+N",
      async () => {
        await press("n", { ctrlKey: true }, document.body);
      },
    ],
  ])("goes when the user leaves Memory for %s", async (_, leaves) => {
    const s = await two();
    s.fr.on("chat.create", () => ({ chatId: "c3", projectId: "p1" }));
    await openP();
    expect(failed()).toHaveLength(2);
    await leaves();
    expect(maybe()).toBeNull();
    await openP();
    expect(failed()).toEqual([]);
    expect(drafts()).toHaveLength(2);
  });

  it("stays inside Memory", async () => {
    const s = await failedEdit();
    const there = () => {
      expect(failed()).toEqual([EDIT(A1)]);
    };
    await openUser();
    there();
    await openP();
    there();
    await openRow(titleOf(H1));
    there();
    await back();
    there();
    await elsewhere(s);
    there();
    await stat(s, HELD);
    there();
    await drop(s);
    there();
  });

  it("waits for the first memory page after it", async () => {
    await failedEdit(() => chat("c2"));
    expect(maybe()).toBeNull();
    expect(failed()).toEqual([]);
    await settings();
    expect(failed()).toEqual([]);
    await chat("c2");
    await openP();
    expect(failed()).toEqual([EDIT(A1)]);
    await chat("c2");
    await openP();
    expect(failed()).toEqual([]);
  });
});

describe("T-M5-203 Which failures get the line (FM8, FM9)", () => {
  const ANSWERS: [string, () => RelayFailure][] = [
    [
      "checkFailed",
      () =>
        refuse("checkFailed", {
          problems: [PROB("empty", { id: A1, field: "title" })],
          more: 0,
        }),
    ],
    ["held", () => refuse("held", { status: HELD })],
    ["unavailable", () => refuse("unavailable", { status: UNAV("ioFailed") })],
    ["staleBase", () => refuse("staleBase", { commit: C2 })],
    ["deletedMemory", () => refuse("deletedMemory")],
    ["tooLarge", () => refuse("tooLarge")],
    ["secretsUnavailable", () => refuse("secretsUnavailable")],
    ["busy", () => refuse("busy")],
    ["notReady", () => refuse("notReady")],
    ["somethingNew", () => refuse("somethingNew")],
    ["-32602", () => new RelayFailure(-32602, "LEAK")],
    ["-32603", () => inside()],
  ];

  it.each(ANSWERS)("%s", async (_, error) => {
    await failedEdit(() => Promise.resolve(), error());
    expect(failed()).toEqual([]);
    const today = [text(form()), besideSave()];
    cleanup();
    const s = await failedEdit(undefined, error());
    expect(failed()).toEqual([EDIT(A1)]);
    await tap(failedLink());
    expect(title().value).toBe("Typed title");
    expect([text(form()), besideSave()]).toEqual(today);
    expect(writes(s)).toBe(1);
  });

  it.each(ANSWERS)("%s, with a chat open", async (_, error) => {
    await failedEdit(() => chat("c2"), error());
    await openP();
    expect(failed()).toEqual([EDIT(A1)]);
  });

  it("staleBase, with this memory changed", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(title(), "Typed title");
    const write = hold(s, "memory.edit");
    await tap(save());
    await openP();
    store(s.w, A1, { summary: "Changed there." });
    s.w.status = OK(C2);
    await write.fail(refuse("staleBase", { commit: C2 }));
    expect(failed()).toEqual([EDIT(A1)]);
    await tap(failedLink());
    shows(form(), T("FM-15"));
  });

  const OTHERS: [string, AllowedMethod, () => Promise<void>, string][] = [
    [
      "Add",
      "memory.create",
      async () => {
        await toAdd();
        await fill();
      },
      T("FM-1"),
    ],
    [
      "Restore",
      "memory.restore",
      async () => {
        await toRestore();
        await pick(under(), T("ND-7"));
      },
      "",
    ],
    [
      "Change links",
      "memory.relink",
      async () => {
        await toLinks(H1);
        await tap(firstNamed(T("LN-2", 3)));
      },
      c("LN-1", { title: titleOf(H1) }),
    ],
    [
      "Move",
      "memory.relink",
      async () => {
        await toMove(A1);
        await pick(btn(T("LN-2", 4), form()), titleOf(H1));
      },
      c("LN-1", { title: titleOf(A1) }, 2),
    ],
    [
      "Arrange",
      "memory.relink",
      async () => {
        await toArrange();
        await tap(firstNamed(T("LN-2", 2)));
      },
      T("LN-1", 1),
    ],
    [
      "Group",
      "memory.group",
      async () => {
        await toGroup();
        await fill();
        await tap(must(form().querySelector('input[type="checkbox"]')));
      },
      T("LN-1", 3),
    ],
  ];

  it.each(OTHERS)("%s", async (_, method, opens, heading) => {
    const s = await openB();
    await opens();
    const name = heading === "" ? text(h1()) : heading;
    await fails(s, method);
    expect(failed()).toEqual([notSaved(name)]);
    await tap(failedLink());
    expect(text(h1())).toContain(name);
    expect(failed()).toEqual([]);
  });

  it.each(OTHERS)("none when %s can't tell", async (_, method, opens) => {
    const s = await openB();
    await opens();
    hold(s, method);
    await tap(save());
    await openP();
    await drop(s);
    expect(failed()).toEqual([]);
    await reconnect(s);
    expect(failed()).toEqual([]);
    expect(drafts()).toHaveLength(1);
  });

  it("none for a save that worked, nor for a pin or a delete", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(title(), "Typed title");
    const write = hold(s, "memory.edit");
    await tap(save());
    await openP();
    await write.release();
    expect(failed()).toEqual([]);
    await toMemory(H1);
    const pin = hold(s, "memory.pin");
    await tap(btn(T("ND-53", 1)));
    await openP();
    await pin.fail(refuse("busy"));
    expect(failed()).toEqual([]);
    await toggle(titleOf(H1));
    await openRow(titleOf(A3));
    await fromMenu(T("ND-53", 7));
    const gone = hold(s, "memory.delete");
    await tap(btn(T("DR-7", 1), must(dlg())));
    await gone.fail(refuse("busy"));
    await openP();
    expect(failed()).toEqual([]);
  });

  it("none when the form is open as the answer comes", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(title(), "Typed title");
    const write = hold(s, "memory.edit");
    await tap(save());
    await write.fail(refuse("busy"));
    await openP();
    expect(failed()).toEqual([]);
    await toEdit(A1);
    await fails(s, "memory.edit", async () => {
      await openP();
      await toEdit(A1);
    });
    expect(failed()).toEqual([]);
    await openP();
    expect(failed()).toEqual([]);
  });

  it("none when it was refused open, and Group is opened from it", async () => {
    const s = await openB();
    await toAdd();
    await fill();
    const write = hold(s, "memory.create");
    await tap(save());
    await write.fail(
      refuse("checkFailed", {
        problems: [PROB("rootTooLarge", { id: "root", title: null })],
        more: 0,
      }),
    );
    await tap(firstNamed(T("LN-1", 3)));
    expect(text(h1())).toBe(T("LN-1", 3));
    expect(failed()).toEqual([]);
    await openP();
    expect(failed()).toEqual([]);
  });

  it.each([
    ["the start", "wasn't", false],
    ["the draft", "was", false],
    ["neither", "unsure", false],
    ["the start, its form open again", "wasn't", true],
    ["the draft, its form open again", "was", true],
    ["neither, its form open again", "unsure", true],
  ])("a lost answer: the reading equals %s", async (_, how, again) => {
    const s = await openB();
    await toEdit(A1);
    await type(summary(), "Typed.");
    hold(s, "memory.edit");
    await tap(save());
    await openP();
    if (again) {
      await toEdit(A1);
    }
    await drop(s);
    expect(failed()).toEqual([]);
    if (how === "was") {
      s.answer("memory.edit", only(s, "memory.edit"));
    } else if (how === "unsure") {
      store(s.w, A1, { summary: "Neither." });
      s.w.status = OK(commit("c9"));
    }
    await reconnect(s);
    expect(failed()).toEqual(how === "wasn't" && !again ? [EDIT(A1)] : []);
    if (again) {
      await openP();
      expect(failed()).toEqual([]);
    }
    expect(drafts()).toHaveLength(how === "was" ? 0 : 1);
    if (how === "wasn't" && !again) {
      await tap(failedLink());
      expect(besideSave()).toBe(T("FM-18b"));
      await fails(s);
      expect(failed()).toEqual([EDIT(A1)]);
    }
  });
});
