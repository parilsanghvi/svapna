// @vitest-environment jsdom
// "How do you like to work?" in the setup and in the settings (d10b-dream-screens-tests.md T-D10b-17 to 19, 62).
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import { w } from "./d10b-copy";
import {
  type SD,
  SET_OFF,
  answered,
  box,
  boxPart,
  button,
  failNext,
  focused,
  hides,
  into,
  must,
  nameOf,
  off,
  openD,
  openSettings,
  pch,
  prefs,
  press,
  refuseD,
  refuseP,
  seeded,
  sent,
  shows,
  tap,
  text,
  useD10bEnv,
  user,
  why,
  writes,
  hold,
} from "./d10b-fixtures";
import {
  backspace,
  caret,
  disconnected,
  edit,
  paste,
  select,
  sentMessage,
  spans,
  type,
} from "./harness";
import {
  ASSERT,
  POLITE,
  drop,
  forget,
  inside,
  reconnect,
  working,
} from "./m5-fixtures";
import {
  button as named,
  chatPane,
  click,
  drafted,
  o1Info,
} from "./o9-fixtures";

useD10bEnv();

const THREE = "Use pnpm, not npm.\nShort answers.\nRun clippy first.";
const save = (): HTMLButtonElement => button(w("RU3.save"), boxPart());
const saves = (s: SD) => sent(s, "project.setPreferences");
const stored = (all: UserMessageSpan[]) => ({
  world: { boxes: new Map([["p1", all]]) },
});
const line = (n: number): string => w("PB1.line", n);
const lineMark = (n: number): Element =>
  must(
    Array.from(boxPart().querySelectorAll('[role="img"]')).find((e) =>
      nameOf(e).startsWith(line(n)),
    ),
  );

async function openSetup(s: SD): Promise<void> {
  await user(() => click(named(chatPane(), "Review the draft")));
  expect(sent(s, "project.preferences").length).toBeGreaterThan(0);
}

describe("T-D10b-17 the box, saved", () => {
  test("in the settings and in the setup, with the same text", async () => {
    const s = await openD({
      ...stored(spans([THREE, "typed"])),
      chats: [o1Info()],
      stored: { o1: drafted() },
      open: "o1",
    });
    await openSetup(s);
    expect(prefs().value).toBe(THREE);
    shows(boxPart(), w("PB1.help"));
    expect(hasSave()).toBe(true);
    await openSettings();
    expect(prefs().value).toBe(THREE);
    shows(boxPart(), w("PB1.help"));
    expect(sent(s, "project.preferences")).toEqual([
      { projectId: "p1" },
      { projectId: "p1" },
    ]);
    for (const n of [1, 2, 3]) {
      expect(lineMark(n)).toBeDefined();
    }
    expect(text(boxPart()).split("Short answers.").length).toBeLessThan(3);
  });

  const hasSave = (): boolean =>
    Array.from(boxPart().querySelectorAll("button")).some(
      (b) => text(b) === w("RU3.save"),
    );

  test("the settings' links at the top lead to it", async () => {
    await openD();
    await openSettings();
    await tap(button(w("PB1.link")));
    expect(boxPart().contains(focused())).toBe(true);
  });

  test("three typed lines, one save of its own", async () => {
    const s = await openD();
    await openSettings();
    expect(off(save())).toBe(true);
    await into(prefs(), (el) => {
      type(el, THREE);
    });
    shows(boxPart(), w("PB1.unsaved"));
    forget();
    await tap(save());
    expect(saves(s)).toEqual([
      { projectId: "p1", spans: spans([THREE, "typed"]) },
    ]);
    expect(writes(s)).toEqual(["project.setPreferences"]);
    expect(sent(s, "projectConfig.set")).toEqual([]);
    expect(sent(s, "onboarding.start")).toEqual([]);
    expect(POLITE().filter((t) => t === w("PB1.saved"))).toHaveLength(1);
    hides(boxPart(), w("PB1.unsaved"));
    expect(focused()).toBe(save());
    expect(off(save())).toBe(true);
    await into(prefs(), (el) => {
      caret(el, el.value.length);
      type(el, "!");
    });
    expect(off(save())).toBe(false);
  });

  test("a pasted line is named before and after the save, and until it is typed", async () => {
    const s = await openD(stored(spans([THREE, "typed"])));
    await openSettings();
    await into(prefs(), (el) => {
      caret(el, el.value.length);
      type(el, "\n");
      paste(el, "Always squash.");
    });
    shows(boxPart(), w("PB1.pasted", 4));
    expect(prefs().getAttribute("aria-invalid")).not.toBe("true");
    expect(off(save())).toBe(false);
    await tap(save());
    shows(boxPart(), w("PB1.pasted", 4));
    expect(prefs().getAttribute("aria-invalid")).not.toBe("true");
    expect(prefs().value).toBe(`${THREE}\nAlways squash.`);
    expect(saves(s)[0]?.spans).toEqual(
      spans([`${THREE}\n`, "typed"], ["Always squash.", "pasted"]),
    );
    await openSettings("beta");
    await openSettings();
    shows(boxPart(), w("PB1.pasted", 4));
    await into(prefs(), (el) => {
      select(el, THREE.length + 1, el.value.length);
      backspace(el);
      type(el, "Always squash.");
    });
    await tap(save());
    hides(boxPart(), w("PB1.pasted", 4));
    expect(saves(s).at(-1)?.spans).toEqual(
      spans([`${THREE}\nAlways squash.`, "typed"]),
    );
  });

  test("a quoted line counts as pasted, an empty one doesn't", async () => {
    await openD();
    await openSettings();
    await into(prefs(), (el) => {
      type(el, "One.\n\n> quoted");
    });
    shows(boxPart(), w("PB1.pasted", 3));
    hides(boxPart(), w("PB1.pasted", 2), w("PB1.pasted", 1));
  });

  test("with dreams off a line says so", async () => {
    await openD({ world: { settings: SET_OFF } });
    await openSettings();
    await into(prefs(), (el) => {
      type(el, "One.");
    });
    await tap(save());
    shows(boxPart(), w("CP2.dreamsOff"));
  });

  test("an empty box is saved without a dialog", async () => {
    const s = await openD(stored(spans([THREE, "typed"])));
    await openSettings();
    await into(prefs(), (el) => {
      select(el, 0, el.value.length);
      backspace(el);
    });
    await tap(save());
    expect(document.querySelector("dialog[open]")).toBeNull();
    expect(saves(s)).toEqual([{ projectId: "p1", spans: [] }]);
  });
});

describe("T-D10b-18 the box, refused", () => {
  const FIVE = "One.\nTwo.\nThree.\nFour.\nFive.";
  const AT3: [string, object, string][] = [
    ["tooLong", {}, w("PB2.tooLong", 3)],
    ["badText", { codePoint: 0x202e }, w("PB2.badText", 3, "<U+202E>")],
    ["secret", { name: "GEMINI" }, w("PB2.secret", 3, "GEMINI")],
    ["listFull", {}, w("CP2.listFull")],
  ];
  const typed = async (): Promise<void> => {
    await openSettings();
    await into(prefs(), (el) => {
      type(el, FIVE);
      caret(el, 7);
    });
  };

  test.each(AT3)("%s names line 3", async (reason, extra, said) => {
    const s = await openD();
    await typed();
    failNext(
      s,
      "project.setPreferences",
      refuseP(reason, { line: 3, ...extra }),
    );
    forget();
    await tap(save());
    expect(prefs().value).toBe(FIVE);
    expect(prefs().selectionStart).toBe(7);
    shows(boxPart(), said);
    expect(prefs().getAttribute("aria-invalid")).toBe("true");
    expect(why(prefs())).toContain(said);
    expect(ASSERT().filter((t) => t.includes(said))).toHaveLength(1);
    await into(prefs(), (el) => {
      caret(el, 0);
      type(el, "Zero.\n");
    });
    if (reason !== "listFull") {
      shows(boxPart(), said.replace("Line 3", "Line 4"));
    }
    await into(prefs(), (el) => {
      const at = el.value.indexOf("Three.");
      caret(el, at + 5);
      type(el, "!");
    });
    hides(boxPart(), said, said.replace("Line 3", "Line 4"));
    await tap(save());
    expect(saves(s).at(-1)?.spans).toEqual(
      spans(["Zero.\nOne.\nTwo.\nThree!.\nFour.\nFive.", "typed"]),
    );
  });

  test.each([
    ["dreamStateBusy", refuseD("dreamStateBusy"), w("RU3.busy")],
    ["secretsUnavailable", refuseP("secretsUnavailable"), w("PB2.other")],
    ["no reason", inside(), w("PB2.other")],
  ])("%s stands at Save", async (_, error, said) => {
    const s = await openD();
    await typed();
    failNext(s, "project.setPreferences", error);
    await tap(save());
    expect(prefs().value).toBe(FIVE);
    expect(why(save())).toContain(said);
    shows(boxPart(), said);
    await tap(save());
    expect(saves(s)).toHaveLength(2);
  });
});

describe("T-D10b-19 the box, while things move", () => {
  const OTHER = "From the other window.";
  const elsewhere = (s: SD): Promise<void> => {
    s.d.boxes.set("p1", spans([OTHER, "typed"]));
    return pch(s);
  };

  test("unsaved text stays, and the stored one can be loaded", async () => {
    const s = await openD(stored(spans([THREE, "typed"])));
    await openSettings();
    await into(prefs(), (el) => {
      caret(el, el.value.length);
      type(el, " Mine.");
    });
    await elsewhere(s);
    expect(prefs().value).toBe(`${THREE} Mine.`);
    shows(boxPart(), w("PB1.changedElsewhere"));
    await tap(button(w("PB1.load"), boxPart()));
    expect(prefs().value).toBe(OTHER);
    hides(boxPart(), w("PB1.changedElsewhere"));
  });

  test("without unsaved text the new one shows by itself", async () => {
    const s = await openD(stored(spans([THREE, "typed"])));
    await openSettings();
    await elsewhere(s);
    expect(prefs().value).toBe(OTHER);
    hides(boxPart(), w("PB1.changedElsewhere"));
  });

  test("its own save's push is no change from elsewhere, nor one with other origins missed", async () => {
    const s = await openD();
    await openSettings();
    await into(prefs(), (el) => {
      type(el, "Mine.");
    });
    const answer = hold(s, "project.setPreferences");
    await tap(save());
    s.d.boxes.set("p1", spans(["Mine.", "typed"]));
    await pch(s);
    hides(boxPart(), w("PB1.changedElsewhere"));
    await answer.release();
    hides(boxPart(), w("PB1.changedElsewhere"), w("PB1.unsaved"));
    await into(prefs(), (el) => {
      type(el, " More");
    });
    s.d.boxes.set("p1", spans(["Mine. More", "pasted"]));
    await pch(s);
    shows(boxPart(), w("PB1.changedElsewhere"));
  });

  test("unsaved text is there on return", async () => {
    await openD();
    await openSettings();
    await into(prefs(), (el) => {
      type(el, "Half a tho");
    });
    await openSettings("beta");
    expect(prefs().value).toBe("");
    await openSettings();
    expect(prefs().value).toBe("Half a tho");
    shows(boxPart(), w("PB1.unsaved"));
  });

  test("a file that can't be read is never shown as an empty box", async () => {
    await openD({ before: (d) => (d.fault = { why: "damaged" }) });
    await openSettings();
    shows(boxPart(), w("PB.unreadable"));
    expect(boxPart().querySelector("textarea")).toBeNull();
    expect(
      Array.from(boxPart().querySelectorAll("button")).map(text),
    ).not.toContain(w("RU3.save"));
  });

  test("loading: the box is off", async () => {
    const s = await openD(stored(spans([THREE, "typed"])));
    const read = hold(s, "project.preferences");
    await openSettings();
    shows(boxPart(), w("RU3.loading"));
    const el = boxPart().querySelector("textarea");
    expect(el === null || el.disabled || el.readOnly).toBe(true);
    await read.release();
    expect(prefs().value).toBe(THREE);
  });

  test("the connection goes during a save", async () => {
    const s = await openD();
    await openSettings();
    await into(prefs(), (el) => {
      type(el, "Mine.");
    });
    const answer = hold(s, "project.setPreferences");
    await tap(save());
    expect(saves(s)).toHaveLength(1);
    await drop(s);
    await answer.fail(disconnected());
    expect(prefs().value).toBe("Mine.");
    const reads = sent(s, "project.preferences").length;
    s.d.boxes.set("p1", spans(["Mine.", "typed"]));
    working(s, "project.preferences");
    await reconnect(s);
    expect(sent(s, "project.preferences")).toHaveLength(reads + 1);
    expect(saves(s)).toHaveLength(1);
    hides(boxPart(), w("PB1.unsaved"), w("PB1.changedElsewhere"));
  });
});

type Act = (el: HTMLTextAreaElement) => void;
const ACTS: [string, Act][] = [
  [
    "typing",
    (el) => {
      type(el, "abc");
    },
  ],
  [
    "a paste",
    (el) => {
      paste(el, "XY");
    },
  ],
  [
    "a drop",
    (el) => {
      edit(el, "DD", "insertFromDrop");
    },
  ],
  [
    "undo and redo of typing",
    (el) => {
      type(el, "abc");
      edit(el, "", "historyUndo", [1, 3]);
      edit(el, "bc", "historyRedo", [1, 1]);
    },
  ],
  [
    "undo and redo of a paste",
    (el) => {
      type(el, "ab");
      paste(el, "XY");
      edit(el, "", "historyUndo", [2, 4]);
      edit(el, "XY", "historyRedo", [2, 2]);
    },
  ],
  [
    "a paste in the middle of a typed line",
    (el) => {
      type(el, "abcd");
      caret(el, 2);
      paste(el, "X");
    },
  ],
  [
    "typing inside a pasted line",
    (el) => {
      paste(el, "ABCD");
      caret(el, 2);
      type(el, "x");
    },
  ],
  [
    "composition",
    (el) => {
      fireEvent.compositionStart(el);
      edit(el, "\u65E5\u672C", "insertCompositionText");
      fireEvent.compositionEnd(el, { data: "\u65E5\u672C" });
    },
  ],
  [
    "an unknown origin",
    (el) => {
      edit(el, "Q", "insertFromFuture");
    },
  ],
];

describe("T-D10b-62 whose words the box holds", () => {
  test.each(ACTS)("%s gives the message box's spans", async (_, does) => {
    const s = await openD();
    await into(box(), does);
    await press("Enter", {}, box());
    const want = sentMessage(s.fr);
    await answered(s);
    await openSettings();
    await into(prefs(), does);
    await tap(save());
    expect(saves(s).at(-1)?.spans).toEqual(want);
  });

  test("a stored paste stays one", async () => {
    const s = await openD(
      stored(spans(["Mine.\n", "typed"], ["Theirs.", "pasted"])),
    );
    await openSettings();
    shows(boxPart(), w("PB1.pasted", 2));
    await into(prefs(), (el) => {
      caret(el, 5);
      type(el, " Yes.");
    });
    await tap(save());
    expect(saves(s).at(-1)?.spans).toEqual(
      spans(["Mine. Yes.\n", "typed"], ["Theirs.", "pasted"]),
    );
  });

  test("a line break belongs to neither line", async () => {
    await openD();
    await openSettings();
    await into(prefs(), (el) => {
      paste(el, "Theirs.\n");
      type(el, "Mine.");
    });
    shows(boxPart(), w("PB1.pasted", 1));
    hides(boxPart(), w("PB1.pasted", 2));
  });

  test("300 random runs: what goes out as typed was typed", async () => {
    const s = await openD();
    await openSettings();
    const next = seeded(62);
    for (let run = 0; run < 300; run += 1) {
      await into(prefs(), (el) => {
        select(el, 0, el.value.length);
        backspace(el);
        for (let i = 0; i < 6; i += 1) {
          const from = next(el.value.length + 1);
          const to = Math.min(el.value.length, from + next(3));
          select(el, from, to);
          const kind = next(6);
          if (kind < 2) {
            type(el, "abcde\n".charAt(next(6)));
          } else if (kind === 2) {
            paste(el, "VWXYZ".slice(next(4)));
          } else if (kind === 3) {
            edit(el, "KL", "insertFromDrop");
          } else if (kind === 4) {
            edit(el, el.value.slice(0, 2).toUpperCase(), "historyUndo");
          } else {
            backspace(el);
          }
        }
        type(el, "e");
      });
      await tap(save());
      const got = must(saves(s).at(-1)).spans as UserMessageSpan[];
      expect(got.map((x) => x.text).join("")).toBe(prefs().value);
      for (const span of got.filter((x) => x.origin === "typed")) {
        expect(span.text, `run ${String(run)}`).toMatch(/^[a-e\n]*$/);
      }
    }
  }, 60_000);

  test("the caret stays where the user put it while a push comes", async () => {
    const s = await openD();
    await openSettings();
    await into(prefs(), (el) => {
      type(el, "One line.");
      caret(el, 3);
    });
    act(() => {
      s.d.boxes.set("p1", []);
    });
    await pch(s);
    expect(prefs().selectionStart).toBe(3);
    expect(focused()).toBe(prefs());
  });
});
