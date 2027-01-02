// @vitest-environment jsdom
// A summary of older messages in the chat, and how full the chat is (b5-long-chats-tests.md T-B5-31, 33), written by the test agent.
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatFullness } from "../generated/ChatFullness";
import {
  HELIUM,
  START,
  be,
  buttons,
  click,
  infoOf,
  key,
  message,
  must,
  reload,
  rowsShown,
  stopped,
  tell,
  text,
  win,
} from "./claude5-fixtures";
import { note, openChat, push, useComponentEnv } from "./harness";

useComponentEnv();

const LINE =
  "Older messages were summarised for the model. Everything is still here.";
const WORKING = "Summarising older messages\u2026";
const SUMMARY = [
  "## What the user wants",
  "A **safe** login, see [the page](https://example.com/login).",
  "![a picture](https://example.com/a.png)",
  "```ts\nconst wide = 1;\n```",
  "- the last point",
].join("\n\n");

const started: ChatEvent = { type: "summaryStarted", taskId: "t1" };
const failed: ChatEvent = {
  type: "summaryFailed",
  taskId: "t1",
  declined: false,
};
const made = (words: string): ChatEvent => ({
  type: "historySummarised",
  taskId: "t1",
  upToSeq: 3,
  text: words,
  model: HELIUM,
});

const working = (): string => text(document.querySelector(".row.working"));
const lines = (): string[] => rowsShown().filter((row) => row.startsWith(LINE));
const shower = (name: string): HTMLButtonElement[] =>
  buttons().filter((b) => text(b) === name);

describe("T-B5-31 the line in the chat (SU9, SU10)", () => {
  test.each<[string, ChatEvent[], number]>([
    ["made", [made(SUMMARY)], 1],
    ["failed", [failed], 0],
    ["stopped", stopped("userStopped"), 0],
  ])("it is said while it is written: %s", async (_, events, count) => {
    const s = await win({ events: START });
    await be(s, "running");
    expect(working()).not.toContain(WORKING);
    await tell(s, [started]);
    expect(working()).toContain(WORKING);
    await tell(s, events);
    expect(working()).not.toContain(WORKING);
    expect(lines()).toHaveLength(count);
  });

  test("each stands at its place, live and replayed, and all before it stays", async () => {
    const events = [
      ...START,
      ...message({ text: "The first step." }),
      started,
      made("One."),
      ...message({ text: "The second step." }),
      started,
      failed,
      started,
      made("Two."),
      ...message({ text: "The third step." }),
    ];
    const s = await win({ events });
    const places = () => {
      const all = rowsShown();
      const at = (words: string) =>
        all.flatMap((row, i) => (row.includes(words) ? [i] : []));
      return [
        "Fix the login redirect",
        "The first step.",
        LINE,
        "The second step.",
        "The third step.",
      ].map(at);
    };
    const live = places();
    expect(live.map((found) => found.length)).toEqual([1, 1, 2, 1, 1]);
    const [user = [], first = [], line = [], second = [], third = []] = live;
    const order = [user[0], first[0], line[0], second[0], line[1], third[0]];
    expect(order).toEqual([...order].sort((a, b) => Number(a) - Number(b)));
    await reload(s, events);
    expect(places()).toEqual(live);
  });

  test("it opens and folds by mouse and by keyboard, and is drawn as an answer", async () => {
    await win({ events: [...START, made(SUMMARY)] });
    expect(document.body.textContent).not.toContain("What the user wants");
    await click(must(shower("Show summary")[0]));
    const shown = must(document.querySelector(".plan-text"));
    expect(text(shown.querySelector("h3, h4, h5"))).toBe("What the user wants");
    expect(text(shown.querySelector("strong"))).toBe("safe");
    expect(text(shown.querySelector("pre"))).toContain("const wide = 1;");
    expect(text(shown.querySelector("li"))).toBe("the last point");
    expect(shown.querySelector("img")).toBeNull();
    expect(text(shown)).toContain("a picture");
    must(shower("Hide summary")[0]).focus();
    await key("Enter");
    expect(document.querySelector(".plan-text")).toBeNull();
    await key("Enter");
    expect(document.querySelector(".plan-text")).not.toBeNull();
  });

  test("the longest summary is shown whole", async () => {
    await win({ events: [...START, made(`${"word ".repeat(4_798)}the end.`)] });
    await click(must(shower("Show summary")[0]));
    expect(text(document.querySelector(".plan-text"))).toMatch(/the end\.$/);
  });
});

const TIP =
  "At 75%, svapna summarises older messages for the model. You still see everything.";
const ENDS =
  "When it is full, this chat stops. Start a new chat for the next task.";

const label = (): [string, string | null] | null => {
  const el = document.querySelector(".status-line .chat-full");
  return el === null ? null : [text(el), el.getAttribute("title")];
};
const told = (chatId: string, fullness: ChatFullness | null) =>
  note("chat.fullness", { chatId, fullness });

describe("T-B5-33 how full the chat is (FL1, FL2)", () => {
  test.each<[number, boolean, string, string]>([
    [60, true, "Chat 60% full", TIP],
    [75, true, "Chat 75% full", TIP],
    [95, true, "Chat 95% full", TIP],
    [60, false, "Chat 60% full", ENDS],
    [89, false, "Chat 89% full", ENDS],
    [90, false, "Chat 90% full. Start a new chat soon.", ENDS],
    [100, false, "Chat 100% full. Start a new chat soon.", ENDS],
  ])("%i, a summary helps: %s", async (percent, canSummarise, shown, tip) => {
    const fullness = { percent, canSummarise };
    const s = await win({ info: { fullness } });
    expect(label()).toEqual([shown, tip]);
    await push(s, [told("c1", null)]);
    expect(label()).toBeNull();
    await push(s, [told("c1", fullness)]);
    expect(label()).toEqual([shown, tip]);
  });

  test("it is the open chat's", async () => {
    const fullness = { percent: 61, canSummarise: true };
    const s = await win({ others: [infoOf("c2", HELIUM, { fullness })] });
    expect(label()).toBeNull();
    await push(s, [told("c2", { percent: 72, canSummarise: true })]);
    expect(label()).toBeNull();
    await openChat(s, "c2");
    expect(label()).toEqual(["Chat 72% full", TIP]);
    await openChat(s, "c1");
    expect(label()).toBeNull();
  });
});
