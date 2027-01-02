// @vitest-environment jsdom
// Claude's window work joined with the palette, find and Resume (claude5-window-tests.md T-C5-33 to 35), written by the test agent.
import { waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import {
  choose,
  findCount,
  findNow,
  findWords,
  focusBox,
  group,
  nameOf,
  openPalette,
  palette,
  rows,
  useLayout,
} from "./b2-fixtures";
import { c } from "./claude5-copy";
import {
  KEY_C,
  OPUS,
  SONNET,
  START,
  type Opts,
  type Win,
  be,
  button,
  buttons,
  card,
  cardTitle,
  changed,
  click,
  declined,
  drop,
  expectBox,
  fillBox,
  focused,
  key,
  message,
  must,
  noKey,
  pick,
  picksSent,
  reconnect,
  saveKey,
  stopped,
  tell,
  text,
  theCard,
  ways,
  win,
} from "./claude5-fixtures";
import { composer, foldLines, useComponentEnv } from "./harness";

useComponentEnv();
const marks = useLayout();

const KEYS = "API keys";
const END: ChatEvent = { type: "taskState", taskId: "t1", state: "waiting" };

describe("T-C5-33 API keys in the palette (K2, PA2, PA3, PA7)", () => {
  test("after Dreams and before the sidebar; it opens the card, sends nothing, and the focus comes back", async () => {
    const s = await win({ dreams: { enabled: true, agreed: ["gemini"] } });
    const box = fillBox(s);
    await openPalette();
    const actions = group("Actions");
    const at = actions.indexOf(KEYS);
    expect(actions.slice(at - 2, at + 2)).toEqual([
      "Dreams",
      "Usage",
      KEYS,
      "Show or hide the sidebar",
    ]);
    await key("Escape");
    await choose(KEYS);
    expect(palette()).toBeNull();
    expect(cardTitle()).toBe(c("keys.title"));
    expect(theCard().contains(focused())).toBe(true);
    await key("Escape");
    expect(card()).toBeNull();
    expect(focused()).toBe(composer());
    expectBox(s, box);
    expect(picksSent(s.fr)).toEqual([]);
  });

  test("a key replaced on the way: back to the list, then to the message box", async () => {
    const s = await win({ keys: ["claude"], model: OPUS });
    focusBox();
    await choose(KEYS);
    await click(button(c("keys.replace"), theCard()));
    await saveKey(KEY_C);
    expect(cardTitle()).toBe(c("keys.title"));
    await key("Escape");
    expect(card()).toBeNull();
    expect(focused()).toBe(composer());
    expect(picksSent(s.fr)).toEqual(["set_key"]);
  });

  test("grey while not connected: Enter and a click open nothing, also once it is back", async () => {
    const s = await win();
    await drop(s);
    await openPalette();
    const row = () => must(rows().find((r) => nameOf(r) === KEYS));
    expect(row().getAttribute("aria-disabled")).toBe("true");
    await click(row());
    await key("Escape");
    await choose(KEYS);
    expect(palette()).not.toBeNull();
    await reconnect(s);
    expect(row().getAttribute("aria-disabled")).toBeNull();
    await key("Escape");
    expect(card()).toBeNull();
  });
});

describe("T-C5-34 find in a chat on Claude (FC2, FC4)", () => {
  const chat = (events: ChatEvent[], o: Opts = {}): Promise<Win> =>
    win({
      model: OPUS,
      ...o,
      events: [...START, ...events],
      configure: (fr) => {
        fr.on("chat.find", () => ({ hits: [], cut: false }));
      },
    });
  const lands = (words: string): Promise<void> =>
    waitFor(
      () => {
        expect(findNow(marks)?.row).toContain(words);
      },
      { timeout: 4000 },
    );

  test.each(["note", "text"] as const)(
    "a small line (%s) in closed tool lines: counted once, and find opens them",
    async (kind) => {
      await chat([
        ...message({ call: "read_file" }),
        ...message({ [kind]: "Who else calls zebra?", call: "search" }),
        ...message({ text: "All done." }),
        END,
      ]);
      expect(foldLines()).toHaveLength(1);
      expect(document.querySelector(".agent-note")).toBeNull();
      await findWords("zebra", "1 of 1");
      await lands("Who else calls zebra?");
      expect(document.querySelectorAll(".agent-note")).toHaveLength(1);
    },
  );

  test("a command below a remark, in the same closed tool lines", async () => {
    const shell = (command: string) => ({
      call: "run_shell",
      args: { command },
    });
    await chat([
      ...message(shell("echo one")),
      ...message({ text: "Now the other one.", ...shell("echo zebra") }),
      ...message({ text: "All done." }),
      END,
    ]);
    expect(foldLines()).toHaveLength(1);
    await findWords("zebra", "1 of 1");
    await lands("echo zebra");
  });

  test("Claude's reason for a decline", async () => {
    await chat(declined({ explanation: "It asks for a zebra." }), {
      info: { state: "stopped" },
    });
    await findWords("zebra", "1 of 1");
    await lands("It asks for a zebra.");
  });

  test("a stop that svapna words anew: its words on screen, not the daemon's", async () => {
    await chat(noKey("claude"), {
      info: { state: "stopped" },
      keys: ["gemini"],
    });
    await key("Escape");
    await findWords("Add one to go on", "1 of 1");
    await lands("Add one to go on");
    await findWords("own words", "0 of 0");
  });

  test("the line of ways below a change of model", async () => {
    await chat([...declined(), changed(SONNET, OPUS)], {
      model: SONNET,
      info: { state: "stopped" },
    });
    await findWords("won't get this message again", "1 of 1");
    await lands("won't get this message again");
  });
});

test("T-C5-35 after a restart a chat on Claude shows Resume once, also after a change of model (CE4, C4 S5)", async () => {
  const s = await win({
    model: OPUS,
    info: { state: "stopped" },
    events: [
      ...START,
      ...message({ call: "read_file" }),
      ...stopped("interruptedByRestart"),
    ],
  });
  const going = () =>
    buttons()
      .map(text)
      .filter((name) => ["Resume", "Try again", "Continue"].includes(name));
  expect(going()).toEqual(["Resume"]);
  await pick(c("menu.sonnet"));
  expect(going()).toEqual(["Resume"]);
  expect(ways()).toEqual([]);
  await click(button("Resume"));
  expect(s.fr.requests("chat.resume")).toEqual([{ chatId: "c1" }]);
  await tell(s, [
    { type: "resumed", taskId: "t1" },
    { type: "taskState", taskId: "t1", state: "running" },
  ]);
  await be(s, "running");
  expect(going()).toEqual([]);
  expect(findCount()).toBe("");
});
