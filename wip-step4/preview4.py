import re
p='app/preview/preview.tsx'
s=open(p,encoding='utf-8').read()
def r(a,b,cnt=1):
    global s
    assert s.count(a)==cnt,(a,s.count(a)); s=s.replace(a,b)
r('''  "many-notices",
  "long-chat-live",
].includes(scenario);''','''  "many-notices",
  "long-chat-live",
  "waiting-two",
  "waiting-long",
  "status-long",
  "long-content",
].includes(scenario) || scenario.startsWith("ask-tall");''')
r('''            pendingAsk: ["chat", "init"].includes(scenario),''','''            pendingAsk:
              ["chat", "init"].includes(scenario) ||
              scenario.startsWith("ask-tall"),''')
r('''        ...Array.from({ length: scroll ? 40 : 0 }, (_, i) =>''','''        ...Array.from({ length: scroll ? 40 : manyChats ? 60 : 0 }, (_, i) =>''')
r('''const scroll = scenario === "scroll";
''','''const scroll = scenario === "scroll";
const manyChats = scenario === "many-chats";
// UI-3 U3-90: one word of 300 characters, for each place a long word can stand.
const LONG_WORD = "unbroken".repeat(38).slice(0, 300);
''')
r('''// UI-3 U3-43 to U3-48: 200 turns''','''// UI-3 U3-85 to U3-89: a 60-line command with a long reason; its rule is "none", "word" (1,000 characters, no space) or some words.
const TALL_COMMAND = Array.from(
  { length: 60 },
  (_, i) => `node tools/step.mjs --number ${String(i + 1)}`,
).join("\\n");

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
    description: "Run each step in turn. ".repeat(12).trim(),
  };
}

// UI-3 U3-90: what is longer than any column.
const LONG_CONTENT = `A word: ${LONG_WORD}

A path: E:\\\\${"deep-folder\\\\".repeat(28)}

A link: https://example.com/${"part/".repeat(56)}

\\`\\`\\`text
${"code ".repeat(80)}
\\`\\`\\`

| ${Array.from({ length: 12 }, (_, i) => `column ${String(i)}`).join(" | ")} |
| ${Array.from({ length: 12 }, () => "---").join(" | ")} |
| ${Array.from({ length: 12 }, () => "some words here").join(" | ")} |`;

// UI-3 U3-43 to U3-48: 200 turns''')
r('''      text: scenario === "table" ? ALIGNED_TABLE : LONG_MARKDOWN,''','''      text:
        scenario === "table"
          ? ALIGNED_TABLE
          : scenario === "long-content"
            ? LONG_CONTENT
            : LONG_MARKDOWN,''')
r('''          text: "Now also make the backoff honour Retry-After from the response headers please, and add a test.",''','''          text:
            scenario === "long-content"
              ? LONG_WORD
              : "Now also make the backoff honour Retry-After from the response headers please, and add a test.",''')
r('''        : scroll
          ? { name: "run_shell", args: { command: LONG_COMMAND } }''','''        : scroll || scenario.startsWith("ask-tall")
          ? {
              name: "run_shell",
              args: { command: scroll ? LONG_COMMAND : TALL_COMMAND },
            }''')
r('''  if (scenario === "stopped") {
    list.push(''','''  if (scenario.startsWith("ask-tall")) {
    list.push(tallAsk(/^ask-tall-(.+)$/.exec(scenario)?.[1] ?? "80"));
  }
  if (scenario === "stopped") {
    list.push(''')
r('''                oldString:
                  "    let wait = backoff(attempt);\\n    sleep(wait).await;",''','''                oldString:
                  scenario === "long-content"
                    ? "old ".repeat(100)
                    : "    let wait = backoff(attempt);\\n    sleep(wait).await;",''')
r('''  if (scenario === "installed") {
    return {''','''  if (scenario === "read-only") {
    return { state: "readOnly", kind: null, path: null, report: null };
  }
  if (scenario === "installed") {
    return {''')
r('''          pendingAsk: ["chat", "shell", "check-ask", "scroll", "init"].includes(
            scenario,
          ),''','''          pendingAsk:
            ["chat", "shell", "check-ask", "scroll", "init"].includes(
              scenario,
            ) || scenario.startsWith("ask-tall"),''')
r('''        ...(scenario === "running" || longPath || longText
          ? [''','''        ...(scenario.startsWith("waiting-")
          ? [
              note("chat.queueChanged", {
                chatId,
                pending: (scenario === "waiting-long"
                  ? [
                      Array.from(
                        { length: 60 },
                        (_, i) => `queued line ${String(i + 1)}`,
                      ).join("\\n"),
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
          ? [''')
r('''                        text: longText
                          ? LONG_TEXT''','''                        text:
                          scenario === "long-content"
                            ? LONG_WORD
                            : longText
                          ? LONG_TEXT''')
r('''    if (scenario === "held") {
      window''','''    if (scenario === "held" || scenario.startsWith("waiting-")) {
      window''')
r('''          { projectId: "p8", lastKnownPath: "E:\\\\old\\\\notes" },
        ],''','''          { projectId: "p8", lastKnownPath: "E:\\\\old\\\\notes" },
          ...Array.from({ length: manyCandidates ? 18 : 0 }, (_, i) => ({
            projectId: `q${String(i)}`,
            lastKnownPath: `D:\\\\work\\\\${String(i)}-${"notes-folder-".repeat(16)}`.slice(
              0,
              200,
            ),
          })),
        ],''')
s=s.replace('scenario === "project-question"','scenario.startsWith("project-question")')
r('''const LONG_PATH =''','''const manyCandidates = scenario === "project-question-20";
const LONG_PATH =''')
r('''  openChat: (chatId: string) => {
    store.openChat(chatId);
  },
''','''  openChat: (chatId: string) => {
    store.openChat(chatId);
  },
  tallAsk: (rule: string, missed = false) => {
    relay.add([tallAsk(rule)], missed);
  },
''')
r('''      dataFolder: {
        path: "E:\\\\svapna-home-dev",
        isDefault: scenario === "empty",
      },''','''      dataFolder: {
        path:
          scenario === "status-long"
            ? `E:\\\\${HOSTILE.replaceAll("/", "")}`.padEnd(120, "f")
            : "E:\\\\svapna-home-dev",
        isDefault: scenario === "empty",
      },''')
r('''            calls: 184,
            inputTokens: 2_341_000,
            cachedInputTokens: 1_120_000,
            outputTokens: 48_200,''','''            calls: scenario === "status-long" ? 7_654_321 : 184,
            inputTokens: scenario === "status-long" ? 9_876_543 : 2_341_000,
            cachedInputTokens:
              scenario === "status-long" ? 8_765_432 : 1_120_000,
            outputTokens: scenario === "status-long" ? 7_123_456 : 48_200,''')
r('''  return { ...base, text: PATCH, cut: p.path.startsWith("tests/") };''','''  if (scenario === "review-tall") {
    return {
      ...base,
      text: PATCH + "+ added line\\n".repeat(300) + `+${"wide ".repeat(80)}\\n`,
    };
  }
  return { ...base, text: PATCH, cut: p.path.startsWith("tests/") };''')
r('''if (
  [
    "review-open",''','''if (
  [
    "review-tall",
    "review-open",''')
r('''const PASSED_GATE: TaskGate = {''','''// UI-3 U3-83: a judge's reason of 200 lines.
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
      ).join("\\n"),
    },
  });
}

const PASSED_GATE: TaskGate = {''')
open(p,'w',encoding='utf-8',newline='\n').write(s)
