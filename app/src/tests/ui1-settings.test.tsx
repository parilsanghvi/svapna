// @vitest-environment jsdom
// UI-1 SP1 to SP5: Back, Esc, Ctrl+S and the section links (ui1-app-fixes-tests.md U1-54 to U1-57); where the links scroll to is in scripts/tests/ui-shots.mjs.
import { act, fireEvent, within } from "@testing-library/react";
import { beforeEach, describe, expect, test } from "vitest";
import { must, notice } from "./a4-fixtures";
import { UP } from "./o9-fixtures";
import { conn, note, push, rpcError, settle } from "./harness";
import {
  COPY,
  HB,
  type Setup9,
  button,
  cfgStatus,
  chatPane,
  chatRow,
  choice,
  click,
  composerBox,
  drafted,
  field,
  fill,
  gear,
  lineAt,
  next,
  nothingWritten,
  o1Info,
  o9Info,
  open9,
  openPage,
  page,
  pages,
  save,
  sent,
  status,
  text,
  useO9Env,
} from "./o9-fixtures";
import { w } from "./d10b-copy";

useO9Env(["notify_waiting"]);

beforeEach(() => {
  Element.prototype.scrollIntoView = () => undefined;
});

const NC1 = "Start with a folder";

// One key press, as a browser sends it; says whether its default stayed.
async function press(
  k: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<boolean> {
  const kept = fireEvent.keyDown(target, { key: k, ...init });
  fireEvent.keyUp(target, { key: k, ...init });
  await settle();
  return kept;
}

const ctrlS = (init: KeyboardEventInit = {}, target?: Element) =>
  press("s", { ctrlKey: true, ...init }, target);

function title(): string {
  const all = within(document.body).getAllByRole("heading", { level: 1 });
  expect(all).toHaveLength(1);
  return text(must(all[0]));
}

function back(): HTMLButtonElement {
  return button(page(), COPY.SP1);
}

function openChatId(s: Setup9): string | null {
  return s.store.getSnapshot().openChatId;
}

function withDraft(open: string | null = "o1"): Promise<Setup9> {
  return open9({
    chats: [o9Info("c1"), o9Info("c2"), o9Info("c3"), o1Info()],
    stored: { o1: drafted() },
    open,
  });
}

function tickBox(at = 0): HTMLInputElement {
  return must(
    page().querySelectorAll<HTMLInputElement>(".entry input[type=checkbox]")[
      at
    ],
  );
}

async function openForm(): Promise<void> {
  await click(button(chatPane(), COPY.B5));
  expect(title()).toBe(COPY.F1("alpha"));
}

function focus(el: Element): void {
  act(() => {
    (el as HTMLElement).focus();
  });
}

describe("U1-54 where Back goes (SP1)", () => {
  test("Back is the page's first control, before the heading, and sends no write", async () => {
    const s = await open9({ open: "c2" });
    await openPage("alpha");
    const order = Array.from(page().querySelectorAll("button, a, input, h1"));
    expect(order.slice(0, 2)).toEqual([back(), page().querySelector("h1")]);
    await click(back());
    expect(pages()).toHaveLength(0);
    expect(openChatId(s)).toBe("c2");
    expect(document.activeElement).toBe(composerBox());
    nothingWritten(s);
  });

  test("a chat with a card waiting: the chat, and the composer isn't focused", async () => {
    const s = await open9({ open: "c2" });
    await push(s, [
      note("chat.event", {
        chatId: "c2",
        seq: 17,
        event: {
          type: "permissionAsked",
          askId: "a1",
          callId: "k1",
          tool: "run_shell",
          summary: "npm test",
          reasons: ["defaultAsk"],
          alwaysAllow: null,
          offers: ["allowOnce", "deny"],
        },
      }),
      note("chat.stateChanged", {
        chatId: "c2",
        state: "running",
        lastSeq: 17,
        pendingAsk: true,
      }),
    ]);
    await openPage("alpha");
    await click(back());
    expect(openChatId(s)).toBe("c2");
    expect(document.querySelector("[data-card]")).not.toBeNull();
    expect(document.activeElement).not.toBe(composerBox());
  });

  test("the draft form, with its edits and its heading focused", async () => {
    await withDraft();
    await openForm();
    await click(tickBox());
    await fill(field(COPY.S10), "mine");
    await openPage("beta");
    await click(back());
    expect(title()).toBe(COPY.F1("alpha"));
    expect(tickBox().checked).toBe(true);
    expect(field(COPY.S10).value).toBe("mine");
    expect(document.activeElement).toBe(page().querySelector("h1"));
  });

  test("the start screen, its heading focused", async () => {
    await open9({ open: null });
    await openPage("alpha");
    await click(back());
    expect(title()).toBe(NC1);
    expect(document.activeElement).toBe(document.querySelector("h1"));
  });

  test("from one project's settings to another's: still the chat", async () => {
    const s = await open9({ open: "c2" });
    await openPage("alpha");
    await openPage("beta");
    expect(title()).toBe(COPY.S1("beta"));
    await click(back());
    expect(openChatId(s)).toBe("c2");
    expect(pages()).toHaveLength(0);
  });

  test("from one project's settings to another's: still the form", async () => {
    await withDraft();
    await openForm();
    await openPage("alpha");
    await openPage("beta");
    await click(back());
    expect(title()).toBe(COPY.F1("alpha"));
  });

  test("the chat was deleted meanwhile: the start screen", async () => {
    const s = await open9({ open: "c2" });
    await openPage("alpha");
    await push(s, [note("chat.deleted", { chatId: "c2" })]);
    expect(title()).toBe(COPY.S1("alpha"));
    await click(back());
    expect(title()).toBe(NC1);
    expect(document.activeElement).toBe(document.querySelector("h1"));
  });

  test.each(["o1", "c1"])(
    "the form's draft was deleted meanwhile, opened from %s: the start screen",
    async (from) => {
      const s = await withDraft(from);
      await openForm();
      await openPage("beta");
      await push(s, [note("chat.deleted", { chatId: "o1" })]);
      expect(title()).toBe(COPY.S1("beta"));
      await click(back());
      expect(title()).toBe(NC1);
      nothingWritten(s);
    },
  );

  test("back, then another chat: later pages go back there", async () => {
    const s = await open9({ open: "c2" });
    await openPage("alpha");
    await click(back());
    await click(chatRow("c3"));
    expect(openChatId(s)).toBe("c3");
    await openPage("alpha");
    await click(back());
    expect(openChatId(s)).toBe("c3");
  });

  test("a chat opened from the sidebar over the form: the page goes back to the chat", async () => {
    const s = await withDraft();
    await openForm();
    await click(chatRow("c2"));
    await openPage("alpha");
    await click(back());
    expect(pages()).toHaveLength(0);
    expect(openChatId(s)).toBe("c2");
  });

  test.each(["o1", "c1"])(
    "after Accept: the chat the form came from (%s)",
    async (from) => {
      const s = await withDraft(from);
      await openForm();
      await click(tickBox());
      await click(button(page(), COPY.F9[0]));
      expect(title()).toBe(COPY.S1("alpha"));
      await click(back());
      expect(pages()).toHaveLength(0);
      expect(openChatId(s)).toBe(from);
    },
  );
});

describe("U1-55 Esc (SP2, SP3)", () => {
  async function onPage(): Promise<Setup9> {
    const s = await open9({
      chats: [
        o9Info("c1"),
        o9Info("c2", { state: "running", autoNoticeVersion: null }),
        o9Info("c3"),
      ],
      open: "c2",
    });
    await openPage("alpha");
    return s;
  }
  const stays = () => {
    expect(title()).toBe(COPY.S1("alpha"));
  };
  const left = (s: Setup9) => {
    expect(pages()).toHaveLength(0);
    expect(openChatId(s)).toBe("c2");
    expect(sent(s, "chat.cancel")).toEqual([]);
  };

  test.each<[string, () => Element]>([
    ["the heading", () => must(page().querySelector("h1"))],
    ["a button", () => back()],
    ["a choice", () => choice(COPY.S18, COPY.S19[1])],
    ["the window's body", () => document.body],
  ])("from %s: as Back, and the answer runs on", async (_, el) => {
    const s = await onPage();
    const at = el();
    focus(at);
    await press("Escape", {}, at);
    left(s);
    for (let i = 0; i < 3; i += 1) {
      await press("Escape", { repeat: true });
    }
    expect(sent(s, "chat.cancel")).toEqual([]);
  });

  test("a repeat and a modified Esc stay", async () => {
    const s = await onPage();
    for (const init of [
      { repeat: true },
      { ctrlKey: true },
      { altKey: true },
      { shiftKey: true },
    ]) {
      await press("Escape", init);
      stays();
    }
    expect(sent(s, "chat.cancel")).toEqual([]);
  });

  test("in a text or number field, and ending a composition, it stays and the text is kept", async () => {
    const s = await onPage();
    for (const [label, value] of [
      [COPY.S10, "some words"],
      [COPY.S23, "7"],
      [COPY.S27, "npm ci"],
    ] as const) {
      const el = field(label);
      await fill(el, value);
      focus(el);
      await press("Escape");
      stays();
      expect(field(label).value).toBe(value);
    }
    focus(must(page().querySelector("h1")));
    await press("Escape", { isComposing: true });
    stays();
    expect(sent(s, "chat.cancel")).toEqual([]);
  });

  test("a check's one-line name field", async () => {
    await onPage();
    await click(button(page(), COPY.S9[0]));
    focus(field(COPY.S8[0]));
    await press("Escape");
    stays();
  });

  test("a rule's Remove confirmation: only that closes, the next one goes back", async () => {
    const s = await onPage();
    await click(must(page().querySelector(".rules-table button")));
    expect(document.querySelector('[role="alertdialog"]')).not.toBeNull();
    await press("Escape");
    expect(document.querySelector('[role="alertdialog"]')).toBeNull();
    stays();
    await press("Escape");
    left(s);
    expect(sent(s, "rules.remove")).toEqual([]);
  });

  test("the Auto notice: only that closes, the next one goes back", async () => {
    const s = await onPage();
    await click(choice(COPY.S21, COPY.S22[2]));
    expect(notice()).not.toBeNull();
    await press("Escape");
    expect(notice()).toBeNull();
    stays();
    focus(must(page().querySelector("h1")));
    await press("Escape");
    left(s);
    expect(sent(s, "autoNotice.acknowledge")).toEqual([]);
  });

  test("a chat's menu in the sidebar: only that closes", async () => {
    await onPage();
    fireEvent.contextMenu(chatRow("c3"));
    await settle();
    expect(document.querySelector('[role="menu"]')).not.toBeNull();
    await press("Escape");
    expect(document.querySelector('[role="menu"]')).toBeNull();
    stays();
  });

  test("an unsaved edit: no question, and the page shows it again", async () => {
    const s = await onPage();
    await fill(field(COPY.S10), "unsaved words");
    focus(must(page().querySelector("h1")));
    await press("Escape");
    left(s);
    expect(document.querySelector('[role="alertdialog"]')).toBeNull();
    await openPage("alpha");
    expect(field(COPY.S10).value).toBe("unsaved words");
    expect(text(page())).toContain(COPY.S35);
    nothingWritten(s);
  });
});

describe("U1-56 Ctrl+S (SP4)", () => {
  const sets = (s: Setup9) => sent(s, "projectConfig.set");

  // Ctrl+S counts as the user's act; the fixtures flag any other write.
  async function saves(target?: Element): Promise<boolean> {
    let kept = true;
    const el = target ?? document.activeElement ?? document.body;
    const once = (e: Event) => {
      e.stopPropagation();
      kept = fireEvent.keyDown(el, { key: "s", ctrlKey: true });
    };
    const carrier = document.createElement("i");
    document.body.append(carrier);
    carrier.addEventListener("click", once);
    await click(carrier);
    carrier.remove();
    return kept;
  }

  test.each(["in its field", "elsewhere"])(
    "a valid edit, focus %s: the same one write as Save's",
    async (where) => {
      const byButton = await open9();
      await openPage("beta");
      await fill(field(COPY.S10), "new words");
      await click(save());
      const want = sets(byButton);
      expect(want).toHaveLength(1);
      next();
      const s = await open9();
      await openPage("beta");
      await fill(field(COPY.S10), "new words");
      focus(
        where === "elsewhere"
          ? must(page().querySelector("h1"))
          : field(COPY.S10),
      );
      expect(await saves()).toBe(false);
      expect(sets(s)).toEqual(want);
    },
  );

  test("an empty check name: nothing sent, the line at the field, focus on it", async () => {
    const s = await open9();
    await openPage("beta");
    await fill(field(COPY.S8[0]), "");
    focus(must(page().querySelector("h1")));
    expect(await saves()).toBe(false);
    expect(sets(s)).toEqual([]);
    const name = field(COPY.S8[0]);
    expect(lineAt(name)).toBe(COPY.S39.noName);
    expect(document.activeElement).toBe(name);
  });

  test("no change, a repeat, held, disconnected and the notice open: nothing sent", async () => {
    const s = await open9({
      chats: [o9Info("c1", { autoNoticeVersion: null }), o9Info("c3")],
    });
    await openPage("alpha");
    expect(await saves()).toBe(false);
    expect(sets(s)).toEqual([]);
    await fill(field(COPY.S10), "new words");
    expect(await ctrlS({ repeat: true })).toBe(false);
    await click(choice(COPY.S21, COPY.S22[2]));
    expect(notice()).not.toBeNull();
    expect(await saves()).toBe(false);
    await press("Escape");
    expect(notice()).toBeNull();
    await push(s, [conn("reconnecting")]);
    expect(await saves()).toBe(false);
    await push(s, [UP]);
    s.srv.configs.p1 = {
      ...must(s.srv.configs.p1),
      status: status("p1", "changedOutside", { hash: HB }),
    };
    await push(s, [cfgStatus("p1", "changedOutside", { hash: HB })]);
    expect(await saves()).toBe(false);
    expect(sets(s)).toEqual([]);
  });

  test("a save in flight: one write", async () => {
    const s = await open9();
    await openPage("beta");
    await fill(field(COPY.S10), "new words");
    const d = s.fr.hold("projectConfig.set");
    await saves();
    expect(await saves()).toBe(false);
    expect(sets(s)).toHaveLength(1);
    d.reject(rpcError(-32602, "io"));
    await settle();
    expect(sets(s)).toHaveLength(1);
  });

  test("the draft form with ticks, a chat and the start screen: nothing sent", async () => {
    const s = await withDraft();
    await openForm();
    await click(tickBox());
    expect(await saves()).toBe(false);
    expect(title()).toBe(COPY.F1("alpha"));
    await click(chatRow("c2"));
    expect(await saves()).toBe(false);
    expect(await saves(must(composerBox()))).toBe(false);
    nothingWritten(s);
    next();
    const start = await open9({ open: null });
    expect(await saves()).toBe(false);
    nothingWritten(start);
  });
});

describe("U1-57 the section links (SP5)", () => {
  const links = () =>
    within(
      within(must(page().querySelector("header"))).getByRole("navigation"),
    ).getAllByRole("link");
  const ALL = [
    COPY.S3,
    COPY.S4,
    COPY.S5,
    w("PB1.link"),
    "MCP servers",
    COPY.S6,
  ];
  // One link is shorter than its heading (V2.5 D10b).
  const headingOf = (link: string) =>
    link === w("PB1.link") ? w("PB1.title") : link;

  test("the shown sections in order, none for Run onboarding again", async () => {
    await open9();
    await openPage("beta");
    expect(links().map((l) => text(l))).toEqual(ALL);
    const shown = within(page())
      .getAllByRole("heading", { level: 2 })
      .map((h) => text(h));
    expect(shown.filter((h) => h !== COPY.S43)).toEqual(ALL.map(headingOf));
  });

  test("while unreadable only what is on the page has a link", async () => {
    const s = await open9();
    await openPage("beta");
    s.srv.configs.p2 = {
      status: status("p2", "unreadable", {
        hash: null,
        problem: { kind: "syntax" },
      }),
      config: null,
    };
    await push(s, [note("projectConfig.status", s.srv.configs.p2.status)]);
    expect(links().map((l) => headingOf(text(l)))).toEqual(
      within(page())
        .getAllByRole("heading", { level: 2 })
        .map((h) => text(h))
        .filter((h) => ALL.map(headingOf).includes(h)),
    );
    expect(links()).toHaveLength(3);
  });

  test("a press focuses that section's heading and sends nothing", async () => {
    const s = await open9();
    await openPage("beta");
    const calls = s.fr.calls.length;
    for (const l of links()) {
      await click(l);
      const at = must(document.activeElement);
      expect(at.tagName).toBe("H2");
      expect(text(at)).toBe(headingOf(text(l)));
    }
    expect(s.fr.calls).toHaveLength(calls);
    expect(gear("beta").isConnected).toBe(true);
  });
});
