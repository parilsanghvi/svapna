// UI-4 SP3 (#252): the app against a relay that answers at once, with chats made here; scripts/tests/ui-speed.mjs drives it. Never built or shipped.
import { createRoot } from "react-dom/client";
import type { ChatEvent } from "../src/generated/ChatEvent";
import type { ChatInfo } from "../src/generated/ChatInfo";
import { AppStore } from "../src/model/store";
import type {
  AllowedMethod,
  BatchItem,
  DaemonStatus,
  EventBatch,
  Relay,
} from "../src/relay/types";
import { App } from "../src/ui/App";
import "../src/styles.css";

const SMALL = 100;
const TURNS = { long: 200, short: 10 };
const DIFF_LINES = 5000;
const HELLO = {
  protocolVersion: 4,
  daemonVersion: { semver: "0.1.0", buildId: "e0b0976c1f2a" },
  runningTasks: 0,
};
const CODE = `Here is the new version:

\`\`\`rust
fn backoff(attempt: u32, retry_after: Option<Duration>) -> Duration {
    let wait = Duration::from_millis(250 * 2u64.pow(attempt.min(6)));
    retry_after.unwrap_or(wait).max(wait)
}
\`\`\``;
const TABLE = `| File | Lines | Change |
| --- | --- | --- |
| model.rs | 120-164 | honour **Retry-After** |
| stream.rs | 40-52 | surface errors |`;
const TEXT =
  "I read the retry loop in `model.rs` and the **backoff** ignores it.";

const chat = (chatId: string, folder: string, day: number): ChatInfo => ({
  chatId,
  projectId: `p-${folder}`,
  folder,
  kind: "chat",
  state: chatId === "long" ? "running" : "idle",
  createdAt: new Date(Date.UTC(2026, 10, 30) - day * 3_600_000).toISOString(),
  lastSeq: 0,
  mode: "ask",
  pendingAsk: false,
  openTask: false,
  autoNoticeVersion: null,
  autoDegraded: [],
  workspaceState: "ready",
  model: "gemini-helium",
  provider: "gemini",
  pendingReviewId: chatId === "long" ? null : `r-${chatId}`,
});
const chats = [
  chat("long", "D:\\work\\long", 0),
  ...Array.from({ length: SMALL }, (_, i) =>
    chat(`s${String(i)}`, `D:\\work\\repo-${String(i)}`, i + 1),
  ),
];

function message(id: string, text: string, tool: string | null): ChatEvent[] {
  return [
    { type: "messageStarted", messageId: id, role: "model" },
    { type: "textDelta", messageId: id, partIndex: 0, text },
    { type: "partEnd", messageId: id, partIndex: 0 },
    ...(tool === null
      ? []
      : [
          {
            type: "toolCall" as const,
            messageId: id,
            partIndex: 1,
            callId: `k${id}`,
            name: "read_file",
            args: { path: tool },
          },
        ]),
    { type: "messageEnded", messageId: id, finishReason: "STOP" },
    ...(tool === null
      ? []
      : [
          {
            type: "toolResult" as const,
            callId: `k${id}`,
            name: "read_file",
            outcome: "ok" as const,
            display: `read ${tool} (12 lines)`,
          },
        ]),
  ];
}

// Ten rows a turn: the question, four answers with a tool line each, and the last answer.
function turn(chatId: string, i: number, last: boolean): ChatEvent[] {
  const id = `${chatId}-${String(i)}`;
  const texts = [TEXT, CODE, TEXT, TABLE];
  return [
    {
      type: "userMessage",
      messageId: `u${id}`,
      spans: [{ text: `Question ${String(i)}`, origin: "typed" }],
    },
    { type: "taskState", taskId: `t${id}`, state: "running" },
    ...texts.flatMap((text, part) =>
      message(`m${id}-${String(part)}`, text, `src/file-${String(part)}.rs`),
    ),
    ...message(`m${id}-end`, last ? `The end of ${chatId}.` : TEXT, null),
    {
      type: "taskFinished",
      taskId: `t${id}`,
      by: "agent",
      closedAs: "done",
      commit: "9f3c2a1b7e",
      filesChanged: 2,
      checks: "ran",
      flags: [],
    },
  ];
}

const review = (chatId: string, task: string): ChatEvent => ({
  type: "reviewCard",
  cardId: `r-${chatId}`,
  taskIds: [task],
  baseCommit: "e0b0976c1f",
  headCommit: "9f3c2a1b7e",
  mode: "ask",
  level: "approve",
  reasons: [{ row: "agent", level: "approve", detail: "approve" }],
  tasks: [
    {
      taskId: task,
      level: "approve",
      summary: "The backoff now honours Retry-After.",
      agentReview: null,
    },
  ],
  sections: [
    {
      id: "rest",
      kind: "rest",
      flagged: false,
      paths: Array.from({ length: chatId === "long" ? 1 : 12 }, (_, i) => ({
        path: `src/file-${String(i)}.rs`,
        status: "modified" as const,
      })),
      omitted: 0,
    },
  ],
});

function eventsOf(chatId: string): ChatEvent[] {
  const turns = chatId === "long" ? TURNS.long : TURNS.short;
  return [
    ...Array.from({ length: turns }, (_, i) =>
      turn(chatId, i, i === turns - 1),
    ).flat(),
    review(chatId, `t${chatId}-${String(turns - 1)}`),
  ];
}

const note = (method: string, params: unknown): BatchItem => ({
  kind: "notification",
  method,
  params,
});

class SpeedRelay implements Relay {
  private onBatch: ((batch: EventBatch) => void) | null = null;
  private batchId = 1;
  private readonly logs = new Map<string, ChatEvent[]>();

  private log(chatId: string): ChatEvent[] {
    const log = this.logs.get(chatId) ?? eventsOf(chatId);
    this.logs.set(chatId, log);
    return log;
  }

  add(chatId: string, list: ChatEvent[]): void {
    const log = this.log(chatId);
    const from = log.length;
    log.push(...list);
    this.push(
      list.map((event, i) =>
        note("chat.event", { chatId, seq: from + i + 1, event }),
      ),
    );
  }

  private push(items: BatchItem[]): void {
    this.onBatch?.({ batchId: this.batchId++, items });
  }

  daemonRequest(method: AllowedMethod, params: object): Promise<unknown> {
    switch (method) {
      case "chat.list":
        return Promise.resolve({
          chats,
          autoAvailability: "on",
          shell: "gitBash",
        });
      case "provider.hasKey":
        return Promise.resolve({ hasKey: true });
      case "chat.subscribe":
        return Promise.resolve(
          this.subscribe(params as { chatId: string; afterSeq?: number }),
        );
      case "review.diff": {
        const { cardId, path } = params as { cardId: string; path: string };
        const lines = cardId === "r-long" ? DIFF_LINES : 40;
        return Promise.resolve({
          path,
          status: "modified",
          binary: false,
          secret: false,
          cut: false,
          text: `@@ -1,0 +1,${String(lines)} @@\n${"+    let wait = backoff(attempt, retry_after);\n".repeat(lines)}`,
        });
      }
      default:
        return Promise.resolve({});
    }
  }

  private subscribe({
    chatId,
    afterSeq = 0,
  }: {
    chatId: string;
    afterSeq?: number;
  }): { lastSeq: number } {
    const list = this.log(chatId);
    queueMicrotask(() => {
      this.push([
        ...list
          .slice(afterSeq)
          .map((event, i) =>
            note("chat.event", { chatId, seq: afterSeq + i + 1, event }),
          ),
        note("chat.stateChanged", {
          chatId,
          state: chatId === "long" ? "running" : "idle",
          lastSeq: list.length,
          pendingAsk: false,
          pendingReviewId: chatId === "long" ? null : `r-${chatId}`,
          pendingGateCardId: null,
        }),
      ]);
    });
    return { lastSeq: list.length };
  }

  attachEvents(onBatch: (batch: EventBatch) => void): Promise<void> {
    this.onBatch = onBatch;
    return Promise.resolve();
  }

  daemonStatus(): Promise<DaemonStatus> {
    return Promise.resolve({
      connection: {
        state: "connected",
        detail: { daemon: HELLO, notice: null },
      },
      daemon: HELLO,
      dataFolder: { path: "E:\\svapna-home", isDefault: true },
      configWarning: null,
      usage: null,
      notices: [],
    });
  }

  setKey = () => Promise.resolve();
  ackEvents = () => Promise.resolve();
  daemonRestart = () => this.daemonStatus();
  quitOldDaemon = () => this.daemonStatus();
  openDiagnosticsLog = () => Promise.resolve();
  pickFolder = () => Promise.resolve(null);
  openUrl = () => Promise.resolve();
  notifyWaiting = () => Promise.resolve();
  holdClose = () => Promise.resolve();
  pickPictures = () => Promise.resolve(null);
  addDroppedPicture = () => Promise.reject(new Error("no pictures here"));
}

const root = document.getElementById("root");
if (root === null) {
  throw new Error("preview/speed.html has no #root element");
}
const relay = new SpeedRelay();
let streaming = 0;
Object.assign(window, {
  // An answer in the long chat, so many pieces a second.
  startStream: (perSecond: number) => {
    const messageId = "m-live";
    relay.add("long", [
      { type: "taskState", taskId: "t-live", state: "running" },
      { type: "messageStarted", messageId, role: "model" },
    ]);
    streaming = window.setInterval(() => {
      relay.add("long", [
        { type: "textDelta", messageId, partIndex: 0, text: "and then more " },
      ]);
    }, 1000 / perSecond);
  },
  stopStream: () => {
    window.clearInterval(streaming);
  },
});
createRoot(root).render(<App store={new AppStore(relay)} />);
