// b7: a chat in Plan with a plan that waits, a long one, and two that are answered.
import type { ChatEvent } from "../src/generated/ChatEvent";

const PLAN = `## Retry with a growing wait

The client gives up after the first failed request. I would let it try three more times.

1. Add \`Backoff\` in \`src/net/backoff.rs\`: the waits 200 ms, 400 ms and 800 ms, each with up to 20% added at random.
2. Use it in \`src/net/client.rs\`, for answers 429 and 503 and for a connection that breaks. Every other error ends at once, as today.
3. Add four tests: the three waits, a success on the second try, no retry for 404, and the last error after three.

\`\`\`rust
pub struct Backoff {
    tries: u32,
    first: Duration,
}
\`\`\`

**Not sure:** whether an upload may be sent twice. I would leave uploads out, unless you say otherwise.`;

const LONG = [
  PLAN,
  ...Array.from(
    { length: 14 },
    (_, i) =>
      `### Step ${String(i + 1)}\n\nChange \`src/module_${String(i + 1)}/mod.rs\` so that it takes the new client, press Accept in its settings, and run its tests. See [the guide](https://example.com/guide-${String(i + 1)}).`,
  ),
  "unbroken".repeat(30),
].join("\n\n");

export function planEvents(scenario: string): ChatEvent[] | null {
  if (scenario !== "plan" && !scenario.startsWith("plan-")) {
    return null;
  }
  const asked = (text: string): ChatEvent => ({
    type: "userMessage",
    messageId: text,
    spans: [{ text, origin: "typed" }],
  });
  const run: ChatEvent = { type: "taskState", taskId: "t1", state: "running" };
  const proposed = (planId: string, text: string): ChatEvent[] => [
    { type: "planProposed", taskId: "t1", planId, text },
    { type: "taskState", taskId: "t1", state: "waiting" },
  ];
  const start: ChatEvent[] = [
    { type: "modeChanged", mode: "acceptEdits" },
    { type: "modeChanged", mode: "plan" },
    asked("Make the client retry when the server is busy."),
    run,
  ];
  if (scenario === "plan-answered") {
    return [
      ...start,
      ...proposed("plan1", PLAN),
      asked("Leave the uploads out, and use two tries."),
      run,
      ...proposed("plan2", PLAN),
      { type: "planAccepted", planId: "plan2", mode: "ask" },
      run,
      { type: "taskState", taskId: "t1", state: "waiting" },
    ];
  }
  return [
    ...start,
    ...proposed("plan1", scenario === "plan-long" ? LONG : PLAN),
  ];
}
