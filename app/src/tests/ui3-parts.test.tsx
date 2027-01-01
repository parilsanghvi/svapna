// @vitest-environment jsdom
// UI-3 step 1 on the settings page and the draft form: buttons, fields, entries (ui3-shared-parts-tests.md U3-04, U3-09, U3-10, U3-14, U3-16, U3-17).
import {
  act,
  cleanup,
  fireEvent,
  screen,
  within,
} from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ProjectConfigProposal } from "../generated/ProjectConfigProposal";
import { must, unescaped } from "./a4-fixtures";
import {
  CANARY_KEY,
  n3Sweep,
  push,
  rpcError,
  settle,
  setup,
  stateChanged,
} from "./harness";
import {
  CFG_A,
  COPY,
  HS,
  HS_NAME,
  HS_NAME_SHOWN,
  HS_SHOWN,
  type Opts,
  PROP,
  RL,
  type Setup9,
  asking,
  button,
  buttons,
  cfgStatus,
  chatPane,
  check,
  choices,
  click,
  drafted,
  field,
  fill,
  group,
  lastConfig,
  lineAt,
  nothingWritten,
  o1Info,
  o9Info,
  open9,
  openPage,
  page,
  retries,
  ruleView,
  save,
  sent,
  status,
  text,
  useO9Env,
} from "./o9-fixtures";
import { w } from "./d10b-copy";

useO9Env(["set_key"]);

const [TESTS] = COPY.S7;
const [NAME, COMMAND, , MINUTES] = COPY.S8;
const [TEST_FILES] = COPY.S13;
const [EDIT, REMOVE, OWN] = COPY.F3;

async function draftForm(
  proposal: ProjectConfigProposal = PROP,
  o: Opts = {},
  info: Parameters<typeof o1Info>[0] = {},
): Promise<Setup9> {
  const s = await open9({
    chats: [o9Info("c1", info), o9Info("c3"), o1Info(info)],
    stored: { o1: drafted(proposal) },
    open: "o1",
    ...o,
  });
  await click(button(chatPane(), COPY.B5));
  return s;
}

// A key press as the browser does it: the character goes in at the caret, and the caret follows.
function press(el: HTMLInputElement | HTMLTextAreaElement, c: string): void {
  const proto = Object.getPrototypeOf(el) as object;
  const set = must(
    Object.getOwnPropertyDescriptor(proto, "value")?.set?.bind(el),
  );
  const at = el.type === "number" ? null : el.selectionStart;
  const cut = at ?? el.value.length;
  act(() => {
    set(el.value.slice(0, cut) + c + el.value.slice(cut));
    if (at !== null) {
      el.setSelectionRange(cut + 1, cut + 1);
    }
    fireEvent.input(el, { data: c, inputType: "insertText" });
  });
}

const TWENTY = "abcdefghijklmnopqrst";

describe("U3-04 typing survives the move (SP4, N1)", () => {
  const onSettings = async () => {
    const s = await open9();
    await openPage("beta");
    return s;
  };
  const onForm = async () => {
    const s = await draftForm();
    await click(button(group(TEST_FILES), EDIT));
    await click(button(group(TESTS), OWN));
    return s;
  };

  test.each([
    ["a check's name", onSettings, () => field(NAME, group(TESTS))],
    ["a check's command", onSettings, () => field(COMMAND, group(TESTS))],
    ["the criteria", onSettings, () => field(COPY.S10)],
    ["the install command", onSettings, () => field(COPY.S27)],
    ["a glob", onSettings, () => field(TEST_FILES, group(TEST_FILES))],
    ["the form's criteria", onForm, () => field(COPY.S10)],
    [
      "a suggested glob on the form",
      onForm,
      () => field(TEST_FILES, group(TEST_FILES)),
    ],
    ["an own check on the form", onForm, () => field(NAME, group(TESTS))],
  ])("%s", async (_, open, find) => {
    for (const composing of [false, true]) {
      const s = await open();
      const el = find();
      act(() => {
        el.focus();
      });
      const middle = Math.floor(el.value.length / 2);
      el.setSelectionRange(middle, middle);
      const [head, tail] = [el.value.slice(0, middle), el.value.slice(middle)];
      if (composing) {
        fireEvent.compositionStart(el);
      }
      for (const [i, c] of Array.from(TWENTY).entries()) {
        press(el, c);
        expect(find()).toBe(el);
        expect(document.activeElement).toBe(el);
        expect(el.selectionStart).toBe(middle + i + 1);
        if (i === 9) {
          await push(s, [
            cfgStatus("p2", "ok"),
            stateChanged("c3", "running", 17),
          ]);
        }
      }
      if (composing) {
        fireEvent.compositionEnd(el);
      }
      await settle();
      expect(find()).toBe(el);
      expect(document.activeElement).toBe(el);
      expect(el.value).toBe(head + TWENTY + tail);
      expect(el.selectionStart).toBe(middle + TWENTY.length);
      nothingWritten(s);
      cleanup();
    }
  });

  test("the time limit", async () => {
    const s = await onSettings();
    const el = field(MINUTES, group(TESTS));
    act(() => {
      el.focus();
    });
    await fill(el, "");
    press(el, "4");
    await push(s, [cfgStatus("p2", "ok")]);
    press(el, "5");
    expect(field(MINUTES, group(TESTS))).toBe(el);
    expect(document.activeElement).toBe(el);
    expect(el.value).toBe("45");
    await click(save());
    expect(lastConfig(s).test[0]?.timeoutMinutes).toBe(45);
  });
});

const KINDS = ["primary", "ghost", "danger", "accent", "link"];

function kindOf(b: Element): string {
  const named = KINDS.filter((k) => b.classList.contains(k));
  expect(named.length, text(b)).toBeLessThan(2);
  return named[0] ?? "secondary";
}

const BOX = ".dream-box";

// A form's own buttons; the preferences box has its own Save, which is looked at by itself.
function kinds(root: ParentNode = page()): Record<string, string> {
  const all: Record<string, string> = {};
  for (const b of root.querySelectorAll("button")) {
    if (root === page() && b.closest(BOX) !== null) {
      continue;
    }
    expect(b.type, text(b)).toBe("button");
    const name = b.getAttribute("aria-label") ?? text(b);
    const kind = kindOf(b);
    expect(all[name] ?? kind, name).toBe(kind);
    all[name] = kind;
  }
  return all;
}

describe("U3-09 each button's kind (SP1, N1, N2)", () => {
  const onePrimary = (name: string) => {
    expect(kinds(must(page().querySelector(BOX)))).toEqual({
      [w("RU3.save")]: "secondary",
    });
    expect(
      Array.from(page().querySelectorAll("button.primary")).map(text),
    ).toEqual([name]);
  };

  test("the settings page", async () => {
    const s = await open9({
      p1: { ...CFG_A, defaultMode: "auto" },
      chats: [o9Info("c1", { autoNoticeVersion: null })],
    });
    await openPage("alpha");
    await retries(3);
    const found = kinds();
    delete found.Copy;
    expect(found).toEqual({
      [COPY.SP1]: "ghost",
      [COPY.S3]: "link",
      [COPY.S4]: "link",
      [COPY.S5]: "link",
      [w("PB1.link")]: "link",
      "MCP servers": "link",
      "Open MCP servers": "secondary",
      [COPY.S6]: "link",
      [COPY.S9[0]]: "secondary",
      [COPY.S9[1]]: "ghost",
      [COPY.S9[2]]: "ghost",
      [COPY.S9[3]]: "ghost",
      [COPY.S33]: "secondary",
      [COPY.S43]: "secondary",
      [COPY.S34[0]]: "primary",
      [COPY.S34[1]]: "ghost",
    });
    onePrimary(COPY.S34[0]);
    nothingWritten(s);
  });

  test("the draft form", async () => {
    await draftForm();
    await click(button(group(TESTS), OWN));
    expect(kinds()).toEqual({
      [EDIT]: "ghost",
      [REMOVE]: "ghost",
      [OWN]: "secondary",
      [COPY.DF1]: "ghost",
      [COPY.F6]: "ghost",
      [COPY.F9[0]]: "primary",
      [COPY.F9[1]]: "ghost",
    });
    onePrimary(COPY.F9[0]);
  });

  test("a rule's Remove, and its confirmation", async () => {
    await open9();
    await openPage("alpha");
    await click(must(buttons(must(page().querySelector("table")), REMOVE)[0]));
    expect(kinds(must(asking()))).toEqual({
      [COPY.R8[0]]: "danger",
      [COPY.R8[1]]: "ghost",
    });
  });

  test("Enter in a one-line field presses nothing", async () => {
    const s = await open9();
    await openPage("beta");
    await retries(3);
    for (const el of [
      field(NAME, group(TESTS)),
      field(TEST_FILES, group(TEST_FILES)),
      field(COPY.S27),
      field(COPY.S23),
    ]) {
      act(() => {
        el.focus();
      });
      const value = el.value;
      fireEvent.keyDown(el, { key: "Enter" });
      await settle();
      expect(document.activeElement).toBe(el);
      expect(el.value).toBe(value);
    }
    nothingWritten(s);
  });
});

describe("U3-10 a field's words (SP1, SP4, N1)", () => {
  const fieldOf = (el: Element) => must(el.closest(".field"));

  test("the name is the label, and only an error is the description", async () => {
    await open9();
    await openPage("beta");
    const boxes = [
      field(NAME, group(TESTS)),
      field(COMMAND, group(TESTS)),
      field(MINUTES, group(TESTS)),
      field(TEST_FILES, group(TEST_FILES)),
      field(COPY.S10),
      field(COPY.S23),
      field(COPY.S27),
    ];
    for (const el of boxes) {
      expect(el.getAttribute("aria-invalid")).toBe("false");
      expect(lineAt(el)).toBeNull();
    }
    expect(text(fieldOf(field(COPY.S10)))).toContain(COPY.S11);
    expect(text(fieldOf(field(COPY.S23)))).toContain(COPY.S24);
    expect(text(fieldOf(field(COPY.S27)))).toContain(COPY.S28);
    for (const [knob, help] of [
      [COPY.S18, COPY.S20],
      [COPY.S21, null],
      [COPY.S25, null],
    ] as const) {
      expect(group(knob).tagName).toBe("FIELDSET");
      expect(new Set(choices(knob).map((r) => r.name)).size).toBe(1);
      expect(choices(knob).filter((r) => r.checked)).toHaveLength(1);
      expect(group(knob).getAttribute("aria-describedby")).toBeNull();
      if (help !== null) {
        expect(text(group(knob))).toContain(help);
      }
    }
  });

  test("an error comes and goes with its mark; the count and the hidden characters aren't tied", async () => {
    await open9();
    await openPage("beta");
    const criteria = field(COPY.S10);
    await fill(criteria, "\u202E".repeat(1001));
    expect(criteria.getAttribute("aria-invalid")).toBe("true");
    expect(lineAt(criteria)).toBe(COPY.S39.tooLong("1,000"));
    const under = text(fieldOf(criteria));
    expect(under).toContain(COPY.S12("1,001"));
    expect(under).toContain(COPY.S48.trim());
    await fill(criteria, "short");
    expect(criteria.getAttribute("aria-invalid")).toBe("false");
    expect(lineAt(criteria)).toBeNull();
    expect(text(fieldOf(criteria))).toContain(COPY.S12("5"));

    const minutes = field(MINUTES, group(TESTS));
    await fill(minutes, "61");
    expect(minutes.getAttribute("aria-invalid")).toBe("true");
    expect(lineAt(minutes)).toBe(COPY.S39.minutes);
    await fill(minutes, "60");
    expect(lineAt(minutes)).toBeNull();
  });

  test("a label reaches its own box, and a tick flips once", async () => {
    await draftForm();
    const labels = Array.from(page().querySelectorAll("label"));
    expect(labels.length).toBeGreaterThan(5);
    for (const label of labels) {
      expect(label.control, text(label)).not.toBeNull();
    }
    expect(new Set(labels.map((l) => l.control)).size).toBe(labels.length);
    const asked = field(COPY.F4) as HTMLInputElement;
    expect(asked.checked).toBe(false);
    await click(must(asked.closest("label")));
    expect((field(COPY.F4) as HTMLInputElement).checked).toBe(true);
    await click(must(asked.closest("label")));
    expect((field(COPY.F4) as HTMLInputElement).checked).toBe(false);
  });
});

describe("U3-14 a list entry (SP1, N1)", () => {
  const LONG = `src/${"a".repeat(196)}`;

  test("Remove on the 137th of 200 globs takes that one and focuses the next", async () => {
    const globs = Array.from({ length: 200 }, (_, i) => `part-${String(i)}/**`);
    const s = await open9({ p2: { ...CFG_A, testFiles: globs } });
    await openPage("beta");
    const removes = buttons(group(TEST_FILES), REMOVE);
    expect(removes).toHaveLength(200);
    act(() => {
      must(removes[136]).focus();
    });
    await click(must(removes[136]));
    expect(document.activeElement).toBe(
      buttons(group(TEST_FILES), REMOVE)[136],
    );
    await click(save());
    expect(lastConfig(s).testFiles).toEqual(globs.filter((_, i) => i !== 136));
  });

  test("a rule's Remove takes that rule", async () => {
    const rules = Array.from({ length: 60 }, (_, i) =>
      ruleView({ ruleId: `r${String(i)}`, display: `allow tool-${String(i)}` }),
    );
    const s = await open9({
      configure: (_, srv) => {
        srv.rules.p1 = { ...RL, rules };
      },
    });
    await openPage("alpha");
    const table = must(page().querySelector("table"));
    expect(buttons(table, REMOVE)).toHaveLength(60);
    await click(button(table, REMOVE, 41));
    await click(button(must(asking()), COPY.R8[0]));
    expect(sent(s, "rules.remove")).toHaveLength(1);
    expect(sent(s, "rules.remove")[0]).toMatchObject({ ruleId: "r41" });
  });

  test("a draft item's text is whole and escaped, and each action is its own", async () => {
    await draftForm({ ...PROP, testFiles: [LONG, HS, "tests/**"] });
    const entries = Array.from(group(TEST_FILES).querySelectorAll(".entry"));
    expect(entries.map((e) => text(e.querySelector("code")))).toEqual([
      LONG,
      HS_SHOWN,
      "tests/**",
    ]);
    const second = must(entries[1]);
    await click(must(second.querySelector("input[type=checkbox]")));
    await click(button(second, EDIT));
    const ticked = Array.from(
      group(TEST_FILES).querySelectorAll<HTMLInputElement>(
        "input[type=checkbox]",
      ),
      (b) => b.checked,
    );
    expect(ticked).toEqual([false, true, false]);
    expect(
      buttons(group(TEST_FILES), EDIT).map((b) =>
        b.getAttribute("aria-expanded"),
      ),
    ).toEqual(["false", "true", "false"]);
    expect(field(TEST_FILES, group(TEST_FILES)).value).toBe(HS);
  });
});

// Nothing outside a box holds a raw hidden character, and no element was made from wire text.
function escapedOnly(root: Element): void {
  const copy = root.cloneNode(true) as Element;
  for (const box of copy.querySelectorAll("textarea, input")) {
    box.remove();
  }
  expect(copy.textContent).not.toMatch(/[\u202E\u200B]/);
  expect(copy.querySelectorAll("a, b, img, script")).toHaveLength(0);
  for (const el of root.querySelectorAll("*")) {
    for (const { name, value } of Array.from(el.attributes)) {
      expect(value, name).not.toMatch(/[\u202E\u200B]/);
    }
  }
}

describe("U3-16 escaping through a part (N1)", () => {
  const folder = `C:\\work\\${HS_NAME}`;
  const mine = { folder, projectPath: folder };

  test("the settings page", async () => {
    const s = await open9({
      chats: [o9Info("c1", mine)],
      p1: {
        ...CFG_A,
        test: [check(HS, HS, HS)],
        criteria: HS,
        testFiles: [HS],
        install: HS,
      },
      configure: (_, srv) => {
        srv.rules.p1 = {
          ...RL,
          rules: [ruleView({ display: HS, interpreter: HS })],
        };
      },
    });
    const o = { file: HS, unknownKeys: [HS] };
    s.srv.configs.p1 = {
      ...must(s.srv.configs.p1),
      status: status("p1", "ok", o),
    };
    await push(s, [cfgStatus("p1", "ok", o)]);
    await openPage(HS_NAME_SHOWN);
    const main = page();
    expect(text(main.querySelector("h1"))).toBe(COPY.S1(HS_NAME_SHOWN));
    const shown = text(main);
    expect(shown.split(COPY.S48.trim() + " " + HS_SHOWN)).toHaveLength(7);
    expect(text(must(main.querySelector("table")))).toContain(HS_SHOWN);
    expect(shown).toContain(COPY.S42 + HS_SHOWN);
    expect(shown).toContain(COPY.S41 + HS_SHOWN);
    escapedOnly(main);
  });

  test("the draft form", async () => {
    await draftForm(
      {
        ...PROP,
        test: [{ name: HS, command: HS }],
        testFiles: [HS],
        install: HS,
      },
      {},
      mine,
    );
    const main = page();
    expect(text(main.querySelector("h1"))).toBe(COPY.F1(HS_NAME_SHOWN));
    for (const list of [TESTS, TEST_FILES, COPY.S27]) {
      const code = must(group(list).querySelector("code"));
      expect(unescaped(code)).toBe(HS);
    }
    for (const b of buttons(main, EDIT)) {
      await click(b);
    }
    escapedOnly(page());
  });
});

describe("U3-17 the provider key (N1, P1.6 S8, N3)", () => {
  test("only the box holds it, before a save and after a failed one", async () => {
    const s = await setup((fr) => {
      fr.hasKey = false;
      fr.setKey = () => Promise.reject(rpcError(-32603, "store"));
    });
    const box = () =>
      within(screen.getByRole("dialog")).getByLabelText<HTMLInputElement>(
        "Gemini API key",
      );
    expect(box().type).toBe("password");
    expect(box().getAttribute("autocomplete")).toBe("off");
    fireEvent.change(box(), { target: { value: CANARY_KEY } });
    await push(s, [stateChanged("c9", "running", 1)]);
    expect(box().value).toBe(CANARY_KEY);
    expect(document.documentElement.outerHTML).not.toContain(CANARY_KEY);
    expect(JSON.stringify(s.store.getSnapshot())).not.toContain(CANARY_KEY);
    fireEvent.click(screen.getByRole("button", { name: "Save key" }));
    expect(box().value).toBe("");
    await settle();
    n3Sweep(s.store, CANARY_KEY);
  });
});
