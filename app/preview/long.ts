// b5: a long chat while svapna summarises it, with its summary, and one that no summary can help any more.
import type { ChatEvent } from "../src/generated/ChatEvent";
import type { ChatFullness } from "../src/generated/ChatFullness";
import type { ChatInfo } from "../src/generated/ChatInfo";
import type { ChatListResult } from "../src/generated/ChatListResult";
import type { JobModel } from "../src/generated/JobModel";

const OPUS = "claude-opus-5-6";
const SONNET = "claude-sonnet-5-6";
const HELIUM = "gemini-helium";

const SUMMARY = [
  "## What the user wants\n\nThe client tries again when the server is busy, and **never** sends an upload twice. See [the guide](https://example.com/guide).",
  ...Array.from(
    { length: 40 },
    (_, i) =>
      `### File ${String(i + 1)}\n\n- \`src/net/module_${String(i + 1)}.rs\` takes the new wait, and its tests pass.\n- ${"The reason is written here in some more words. ".repeat(9)}`,
  ),
  `\`\`\`rust\nlet wide = "${"unbroken".repeat(40)}";\n\`\`\``,
  "unbroken".repeat(30),
  "The next step: run the whole suite.",
].join("\n\n");

const isLong = (scenario: string): boolean => scenario.startsWith("summary-");

export function longEvents(scenario: string): ChatEvent[] | null {
  if (!isLong(scenario)) {
    return null;
  }
  const start: ChatEvent[] = [
    {
      type: "userMessage",
      messageId: "u1",
      spans: [
        {
          text: "Make the client retry when the server is busy.",
          origin: "typed",
        },
      ],
    },
    { type: "taskState", taskId: "t1", state: "running" },
    { type: "messageStarted", messageId: "m1", role: "model" },
    {
      type: "textDelta",
      messageId: "m1",
      partIndex: 0,
      text: "I read the client and its tests, and changed the first forty files.",
    },
    { type: "partEnd", messageId: "m1", partIndex: 0 },
    { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
  ];
  switch (scenario) {
    case "summary-working":
      return [...start, { type: "summaryStarted", taskId: "t1" }];
    case "summary-made":
      return [
        ...start,
        { type: "summaryStarted", taskId: "t1" },
        {
          type: "historySummarised",
          taskId: "t1",
          upToSeq: 3,
          text: SUMMARY,
          model: OPUS,
        },
        { type: "taskState", taskId: "t1", state: "waiting" },
      ];
    default:
      return [...start, { type: "taskState", taskId: "t1", state: "waiting" }];
  }
}

const FULLNESS: Readonly<Record<string, ChatFullness>> = {
  "summary-working": { percent: 78, canSummarise: true },
  "summary-full": { percent: 92, canSummarise: false },
};

export function longInfo(scenario: string): Partial<ChatInfo> {
  if (!isLong(scenario)) {
    return {};
  }
  return {
    model: OPUS,
    provider: "claude",
    thinkingPick: "xhigh",
    fullness: FULLNESS[scenario] ?? null,
  };
}

// What chat.list says of models, which the other scenes leave out.
export function longList(scenario: string): Partial<ChatListResult> {
  if (!isLong(scenario)) {
    return {};
  }
  const job: JobModel = {
    picked: null,
    onGemini: HELIUM,
    onClaude: SONNET,
    offered: [HELIUM],
  };
  return {
    models: {
      autoChecks: job,
      endCheck: job,
      dreams: job,
      keys: ["gemini", "claude"],
    },
    thinking: [
      {
        model: OPUS,
        levels: ["low", "medium", "high", "xhigh", "max"],
        defaultLevel: "medium",
      },
    ],
  };
}
