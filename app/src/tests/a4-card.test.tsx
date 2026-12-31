// @vitest-environment jsdom
/// <reference types="vite/client" />
// A4 the Auto prompt card, scripts on the card, buttons, folded lines and the rules line (a4-auto-app-tests.md T-A4-22 to 43).
import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { PromptStop } from "../generated/PromptStop";
import type { ScriptView } from "../generated/ScriptView";
import {
  AO,
  ASKO,
  type AskA,
  CL,
  CLU,
  CONNECTED,
  FULL,
  FULL_MINUS,
  HS,
  I2,
  SC_BASE,
  SC_BIN,
  SC_CUT,
  SC_CUTD,
  SC_NEW,
  SC_PIN,
  SC_UH,
  a4Info,
  askedA,
  before,
  callOf,
  card,
  cardButton,
  cardButtons,
  clear,
  click,
  findText,
  ind,
  key,
  must,
  neutral,
  noMarkup,
  notice,
  paHead,
  paa,
  reasonTexts,
  rulesStatus,
  sent,
  setCardRect,
  stab,
  unescaped,
  useA4Env,
  win,
} from "./a4-fixtures";
import {
  type Setup,
  composer,
  conn,
  disconnected,
  ev,
  foldLines,
  push,
  rpcError,
  settle,
} from "./harness";
import { lessAllowRules } from "./d10b-copy";

useA4Env();

const GIT_LINE =
  "Auto keeps your git login off, so a fetch or push you allow here can't sign in.";
const RULE_IN_AUTO =
  "In Auto, the judge sees it as evidence; it doesn't skip the judge.";
const SHELL_DEFAULT = "svapna asks before running a command no rule allows.";

// PAA (c3 in Auto) by default; `chat` picks c4 for PAK, or patches the chat.
async function prompt(
  o: AskA = {},
  chat: { id?: string; patch?: Partial<ChatInfo>; head?: ChatEvent[] } = {},
): Promise<Setup> {
  const id = chat.id ?? "c3";
  const events = [...(chat.head ?? paHead()), askedA(o)];
  return win({
    chats: [
      a4Info(id, {
        state: "running",
        pendingAsk: true,
        lastSeq: events.length,
        ...chat.patch,
      }),
    ],
    events,
  });
}

function scriptEl(i = 0): HTMLElement {
  return must(
    must(card()).querySelectorAll<HTMLElement>(".ask-script")[i] ?? null,
  );
}

function scriptButton(name: string, i = 0): HTMLButtonElement {
  return must(
    Array.from(scriptEl(i).querySelectorAll("button")).find(
      (b) => b.textContent.trim() === name,
    ),
  );
}

function preLines(el: Element): string[] {
  return unescaped(must(el.querySelector("pre"))).split("\n");
}

function answers(s: Setup): unknown[] {
  return sent(s.fr, "permission.answer").map((p) => p.answer);
}

function openAll(): void {
  for (let i = 0; i < 100; i += 1) {
    const b = document.querySelector<HTMLButtonElement>(
      '.tool-group .fold[aria-expanded="false"]',
    );
    if (b === null) {
      return;
    }
    act(() => {
      b.click();
    });
  }
}

function folded(): string[] {
  openAll();
  return Array.from(document.querySelectorAll(".ask-folded")).map((e) =>
    e.textContent.replace(/\s+/g, " ").trim(),
  );
}

describe("C: the Auto prompt card", () => {
  test("T-A4-22 one order, top to bottom, in every mode; the card is the only accented element", async () => {
    await prompt({
      stop: {
        kind: "judge",
        class: CL("machineState"),
        stage: "strong",
        askAlways: false,
      },
      gitLoginOff: true,
      description: "pushes the branch",
      scripts: [SC_NEW],
      offers: FULL,
    });
    const c = must(card());
    const parts = [
      must(c.querySelector(".ask-command")),
      findText(c, "The judge wants your answer on this: Zq-machineState."),
      findText(c, GIT_LINE),
      must(c.querySelector(".ask-says")),
      must(c.querySelector(".ask-script-head")),
      must(c.querySelector(".ask-rule")),
      must(c.querySelector(".actions")),
    ];
    for (let i = 1; i < parts.length; i += 1) {
      expect(before(must(parts[i - 1]), must(parts[i])), String(i)).toBe(true);
    }
    expect(cardButtons()).toEqual([
      "Allow once",
      "Allow for this task",
      "Allow and remember",
      "Deny",
    ]);
    for (const el of Array.from(document.querySelectorAll(".accent"))) {
      expect(c.contains(el)).toBe(true);
    }
    clear();

    await prompt(
      { offers: ASKO, reasons: ["defaultAsk"], description: "pushes it" },
      { id: "c4" },
    );
    const k = must(card());
    const reason = findText(k, SHELL_DEFAULT);
    expect(before(reason, must(k.querySelector(".ask-says")))).toBe(true);
    expect(
      before(
        must(k.querySelector(".ask-says")),
        must(k.querySelector(".ask-rule")),
      ),
    ).toBe(true);
  });

  test("T-A4-23 structural lines: P2.6 P2's order with unpinnedRun and hardLink; no reasons has its own line", async () => {
    const rows: [string, AskA["reasons"], string][] = [
      [
        "run_shell",
        ["unpinnedRun", "alwaysAsk"],
        "This command involves svapna's own data folder, so svapna always asks.",
      ],
      [
        "run_shell",
        ["userAsk", "unpinnedRun"],
        "This runs a file that wasn't in the chat's starting copy and that you haven't allowed, so svapna asks.",
      ],
      [
        "run_shell",
        ["defaultAsk", "hardLink"],
        "This file has another hard link, so a change to it could reach a file outside this chat's private copy. svapna asks.",
      ],
      [
        "run_shell",
        ["hardLink", "gitFolder"],
        "This command uses the repo's .git folder.",
      ],
      [
        "run_shell",
        ["notFullyParsed"],
        "This command couldn't be fully read, so svapna asks.",
      ],
      ["run_shell", ["someNewKind" as never], SHELL_DEFAULT],
    ];
    for (const [tool, reasons, line] of rows) {
      await prompt({
        tool,
        ...(reasons === undefined ? {} : { reasons }),
        stop: { kind: "structural", reasons: reasons ?? [] },
        scripts: [SC_NEW],
        offers: AO,
      });
      expect(reasonTexts(), JSON.stringify(reasons)).toEqual([line]);
      clear();
    }
    await prompt(
      {
        tool: "read_file",
        summary: "C:\\victim\\notes.txt",
        reasons: ["outsideWorkspace"],
        stop: { kind: "structural", reasons: ["outsideWorkspace"] },
        alwaysAllow: null,
        offers: AO,
      },
      {
        head: paHead(
          callOf("k2", "read_file", { path: "C:\\victim\\notes.txt" }),
        ),
      },
    );
    expect(reasonTexts()).toEqual([
      "This reads outside the chat's copy of your repo.",
    ]);
    expect(reasonTexts().join(" ")).not.toMatch(/writes/);
    clear();
    await prompt({
      reasons: [],
      stop: { kind: "structural", reasons: [] },
      offers: AO,
    });
    expect(reasonTexts()).toEqual([
      "svapna couldn't check this action, so it asks.",
    ]);
    expect(cardButtons()).toEqual(["Allow once", "Deny"]);
  });

  test("T-A4-24 the unpinnedRun and hardLink lines, one per script in order, equal lines once", async () => {
    const rows: [ScriptView, string][] = [
      [
        SC_UH("missing"),
        "This runs a file that doesn't exist yet, so svapna can't show it or hold it while it runs. svapna asks.",
      ],
      [
        SC_UH("link"),
        "svapna can't hold this file still while it runs (it's a link), so it could change after you allow it. svapna asks every time.",
      ],
      [
        SC_UH("multiLink"),
        "svapna can't hold this file still while it runs (it has more than one hard link), so it could change after you allow it. svapna asks every time.",
      ],
      [
        SC_UH("tooLarge"),
        "svapna can't hold this file still while it runs (it's over 64 MB), so it could change after you allow it. svapna asks every time.",
      ],
      [
        SC_UH("folder"),
        "svapna can't hold this file still while it runs (it's a folder), so it could change after you allow it. svapna asks every time.",
      ],
      [
        SC_PIN,
        "This script changed since you allowed it, so svapna asks again.",
      ],
      [
        SC_BASE,
        "This script changed since the chat's starting copy and you haven't allowed it, so svapna asks.",
      ],
      [
        SC_NEW,
        "This runs a file that wasn't in the chat's starting copy and that you haven't allowed, so svapna asks.",
      ],
    ];
    for (const [script, line] of rows) {
      await prompt({
        reasons: ["unpinnedRun"],
        stop: { kind: "structural", reasons: ["unpinnedRun"] },
        scripts: [script],
        offers: AO,
      });
      expect(reasonTexts()).toEqual([line]);
      clear();
    }
    await prompt({
      reasons: ["hardLink"],
      stop: { kind: "structural", reasons: ["hardLink"] },
      offers: AO,
    });
    expect(reasonTexts()).toEqual([
      "This file has another hard link, so a change to it could reach a file outside this chat's private copy. svapna asks.",
    ]);
    clear();
    await prompt({
      reasons: ["unpinnedRun"],
      stop: { kind: "structural", reasons: ["unpinnedRun"] },
      scripts: [SC_UH("missing"), SC_PIN, { ...SC_PIN, path: "tools/y.py" }],
      offers: AO,
    });
    expect(reasonTexts()).toEqual([
      "This runs a file that doesn't exist yet, so svapna can't show it or hold it while it runs. svapna asks.",
      "This script changed since you allowed it, so svapna asks again.",
    ]);
  });

  test("T-A4-25 MCP, sticky denials and sticky blocks, in every mode", async () => {
    const lines: [PromptStop, string][] = [
      [
        { kind: "mcpNoEvidence" },
        "This calls an MCP server that no rule of yours allows, so svapna asks.",
      ],
      [
        { kind: "deniedInTask" },
        "You denied this exact action earlier in this task, so svapna asks again.",
      ],
      [
        { kind: "blockedInTask" },
        "The judge blocked this exact action earlier in this task, so svapna asks before it runs.",
      ],
    ];
    for (const [stop, line] of lines) {
      await prompt({ stop, offers: AO });
      expect(reasonTexts()).toEqual([line]);
      clear();
    }
    for (const [stop, line] of lines.slice(1)) {
      for (const chat of [
        { id: "c3" },
        { id: "c4" },
        { id: "c4", patch: { mode: "acceptEdits" as const } },
      ]) {
        const s = await prompt({ stop, offers: AO }, chat);
        expect(reasonTexts()).toEqual([line]);
        expect(cardButtons()).toEqual(["Allow once", "Deny"]);
        await key("t");
        await key("a");
        expect(answers(s)).toEqual([]);
        expect(must(card()).textContent).not.toContain(RULE_IN_AUTO);
        expect(must(card()).textContent).not.toContain(GIT_LINE);
        clear();
      }
    }
  });

  test("T-A4-26 the judge failed on this action: each cause, any other drops the parentheses", async () => {
    const rows: [string, string][] = [
      ["inputTooLarge", "(it's too long for the judge to read)"],
      ["requestTooLarge", "(the request was too large)"],
      ["malformedVerdict", "(its answer couldn't be read)"],
      ["blocked", "(its provider refused the request)"],
      ["invalidRequest", "(its provider rejected the request)"],
    ];
    for (const [cause, why] of rows) {
      await prompt({
        stop: { kind: "judgeFailed", cause } as PromptStop,
        offers: AO,
      });
      expect(reasonTexts()).toEqual([
        `The judge couldn't decide this ${why}, so svapna asks.`,
      ]);
      clear();
    }
    for (const cause of ["timeout", "newCause"]) {
      await prompt({
        stop: { kind: "judgeFailed", cause } as PromptStop,
        offers: AO,
      });
      expect(reasonTexts()).toEqual([
        "The judge couldn't decide this, so svapna asks.",
      ]);
      clear();
    }
  });

  test("T-A4-27 a judge ask shows the daemon's label; the app infers nothing from the id", async () => {
    const rows: [string, boolean, string][] = [
      [
        "publishing",
        true,
        "Zq-publishing: svapna always asks for this in Auto.",
      ],
      [
        "machineState",
        false,
        "The judge wants your answer on this: Zq-machineState.",
      ],
      [
        "publishing",
        false,
        "The judge wants your answer on this: Zq-publishing.",
      ],
      [
        "ordinaryDevelopment",
        true,
        "Zq-ordinaryDevelopment: svapna always asks for this in Auto.",
      ],
    ];
    for (const [id, askAlways, line] of rows) {
      await prompt({
        stop: { kind: "judge", class: CL(id), stage: "strong", askAlways },
        offers: AO,
      });
      expect(reasonTexts()).toEqual([line]);
      clear();
    }
    await prompt({
      stop: {
        kind: "judge",
        class: { id: "zz9", label: HS },
        stage: "light",
        askAlways: false,
      },
      offers: AO,
    });
    const r = must(must(card()).querySelector(".ask-reason"));
    expect(unescaped(r)).toBe(`The judge wants your answer on this: ${HS}.`);
    noMarkup(r);
    expect(document.body.textContent).not.toContain("zz9");
    clear();
    await prompt({
      stop: { kind: "judge", class: CLU, stage: "strong", askAlways: false },
      offers: AO,
    });
    expect(reasonTexts()).toEqual([
      "The judge wants your answer on this: Unknown class.",
    ]);
    expect(cardButtons()).toEqual(["Allow once", "Deny"]);
  });

  test("T-A4-28 the third block lists every block in order; summaries cut at 200 scalar values", async () => {
    const ids = ["publishing", "sendingDataOut", "elevation", "machineState"];
    for (const n of [3, 4]) {
      await prompt({
        stop: {
          kind: "thirdBlock",
          class: CL("sendingDataOut"),
          stage: "strong",
          blocks: ids.slice(0, n).map((id, i) => ({
            callId: `b${String(i)}`,
            class: CL(id),
            summary: `cmd ${String(i)}`,
          })),
        },
        offers: AO,
      });
      const c = must(card());
      expect(reasonTexts()[0]).toBe(
        `The judge has blocked ${String(n)} actions in this task, so svapna asks before going on:`,
      );
      const items = Array.from(c.querySelectorAll(".ask-blocks li"));
      expect(items.map((li) => li.firstChild?.textContent)).toEqual(
        ids.slice(0, n).map((id) => `Blocked: Zq-${id}`),
      );
      expect(
        items.map((li) => must(li.querySelector(".mono")).textContent),
      ).toEqual(ids.slice(0, n).map((_, i) => `cmd ${String(i)}`));
      expect(
        before(
          must(c.querySelector(".ask-reason")),
          must(c.querySelector(".ask-blocks")),
        ),
      ).toBe(true);
      clear();
    }
    const s200 = "x".repeat(200);
    const s201 = "y".repeat(201);
    const emoji = "\u{1F642}".repeat(150);
    await prompt({
      stop: {
        kind: "thirdBlock",
        class: CL("publishing"),
        stage: "strong",
        blocks: [s200, s201, emoji, HS].map((summary, i) => ({
          callId: `b${String(i)}`,
          class: CL("publishing"),
          summary,
        })),
      },
      offers: AO,
    });
    const shown = Array.from(
      must(card()).querySelectorAll(".ask-blocks .mono"),
    );
    expect(unescaped(must(shown[0]))).toBe(s200);
    expect(unescaped(must(shown[1]))).toBe(`${"y".repeat(199)}…`);
    expect(unescaped(must(shown[2]))).toBe(emoji);
    expect(unescaped(must(shown[3]))).toBe(HS);
    noMarkup(must(card()));
  });

  test("T-A4-29 the judge couldn't run: each cause, then the Ask reason line; the indicator stays Auto", async () => {
    const rows: [string, string][] = [
      ["transient", " (its provider didn't answer)"],
      ["timeout", " (it took too long)"],
      ["quotaExhausted", " (your quota for the judge model is used up)"],
      ["rateLimited", " (its per-minute limit was reached)"],
      ["authFailed", " (its API key was refused)"],
      ["modelNotFound", " (its model wasn't found)"],
      ["malformedVerdict", ""],
      ["newCause", ""],
    ];
    for (const [cause, why] of rows) {
      await prompt({
        stop: { kind: "judgeUnavailable", cause } as PromptStop,
        reasons: ["defaultAsk"],
        offers: ASKO,
      });
      expect(reasonTexts()).toEqual([
        `The judge couldn't run${why}, so svapna asks, as it would in Ask mode.`,
        SHELL_DEFAULT,
      ]);
      expect(cardButtons()).toEqual([
        "Allow once",
        "Allow and remember",
        "Deny",
      ]);
      expect(ind().textContent).toBe("Auto");
      clear();
    }
  });

  test("T-A4-30 degraded prompts name the lasting cause first by I2's order", async () => {
    for (const [causes, first] of [
      [["elevated", "noClone"], "noClone"],
      [["noticeChanged"], "noticeChanged"],
    ] as const) {
      await prompt({
        stop: { kind: "degraded", causes: [...causes] },
        reasons: ["defaultAsk"],
        offers: ASKO,
      });
      expect(reasonTexts()).toEqual([
        `Auto is acting as Ask: ${must(I2[first]).title}`,
        SHELL_DEFAULT,
      ]);
      clear();
    }
  });

  test("T-A4-31 the git login line follows the flag only, last among the why-it-stopped lines", async () => {
    const stops: PromptStop[] = [
      { kind: "judgeUnavailable", cause: "transient" },
      { kind: "degraded", causes: ["noClone"] },
      { kind: "structural", reasons: ["defaultAsk"] },
      { kind: "deniedInTask" },
      { kind: "blockedInTask" },
      { kind: "mcpNoEvidence" },
      { kind: "judgeFailed", cause: "blocked" },
      {
        kind: "thirdBlock",
        class: CL("publishing"),
        stage: "strong",
        blocks: [
          { callId: "b1", class: CL("publishing"), summary: "git push" },
        ],
      },
      {
        kind: "judge",
        class: CL("loggedInAuthority"),
        stage: "strong",
        askAlways: false,
      },
    ];
    for (const stop of stops) {
      await prompt({
        stop,
        gitLoginOff: true,
        description: "pushes",
        offers: AO,
      });
      const c = must(card());
      const lines = reasonTexts();
      expect(lines.at(-1), stop.kind).toBe(GIT_LINE);
      expect(lines.filter((l) => l === GIT_LINE)).toHaveLength(1);
      const git = findText(c, GIT_LINE);
      expect(before(git, must(c.querySelector(".ask-says")))).toBe(true);
      const blocks = c.querySelector(".ask-blocks");
      if (blocks !== null) {
        expect(before(blocks, git)).toBe(true);
      }
      clear();
    }
    for (const [stop, summary] of [
      [
        {
          kind: "judge",
          class: CL("publishing"),
          stage: "strong",
          askAlways: true,
        },
        "git push origin main",
      ],
      [{ kind: "structural", reasons: ["defaultAsk"] }, "git fetch"],
      [{ kind: "degraded", causes: ["noClone"] }, "git -c x=y push"],
    ] as [PromptStop, string][]) {
      await prompt({ stop, summary, offers: AO });
      expect(must(card()).textContent).not.toContain(GIT_LINE);
      clear();
    }
  });

  test("T-A4-32 the agent's why: plain text, cut at 200 scalar values, LF as a space, CR escaped, below the harness's lines", async () => {
    const head =
      "**bold** [x](https://e.example) ![i](https://e.example/i.png) https://e.example \u202Eevil";
    const long = head + "f".repeat(300 - Array.from(head).length);
    await prompt({ description: long, offers: AO, gitLoginOff: true });
    const c = must(card());
    const says = must(c.querySelector(".ask-says"));
    expect(must(says.firstElementChild).textContent).toBe("The agent says:");
    const d = must(says.querySelector(".ask-description"));
    noMarkup(says);
    expect(d.querySelector(".esc")?.textContent).toBe("<U+202E>");
    expect(unescaped(d)).toBe(`${Array.from(long).slice(0, 199).join("")}…`);
    expect(Array.from(unescaped(d))).toHaveLength(200);
    for (const el of [
      must(c.querySelector(".ask-command")),
      ...Array.from(c.querySelectorAll(".ask-reason")),
    ]) {
      expect(before(el, says)).toBe(true);
    }
    clear();
    const exact = "e".repeat(199) + "\u{1F642}";
    await prompt({ description: exact, offers: AO });
    expect(
      unescaped(must(must(card()).querySelector(".ask-description"))),
    ).toBe(exact);
    clear();
    await prompt({ description: "line1\nline2", offers: AO });
    expect(
      must(must(card()).querySelector(".ask-description")).textContent,
    ).toBe("line1 line2");
    clear();
    await prompt({ description: "a\r\nb", offers: AO });
    expect(
      must(must(card()).querySelector(".ask-description")).textContent,
    ).toBe("a<U+000D> b");
    clear();
    await prompt({ offers: AO });
    expect(must(card()).textContent).not.toContain("The agent says:");
    clear();
    const tools: [string, Record<string, string>, string][] = [
      ["read_file", { path: "a.txt" }, "C:\\w\\a.txt"],
      ["list", { path: "." }, "C:\\w"],
      ["search", { pattern: "x" }, "C:\\w"],
      [
        "edit_file",
        { path: "a.txt", oldString: "a", newString: "b" },
        "C:\\w\\a.txt",
      ],
      ["write_file", { path: "b.txt", content: "hi" }, "C:\\w\\b.txt"],
    ];
    for (const [tool, args, summary] of tools) {
      await prompt(
        {
          tool,
          summary,
          description: `why ${tool}`,
          offers: AO,
          alwaysAllow: null,
        },
        { head: paHead(callOf("k2", tool, args)) },
      );
      const k = must(card());
      const s = must(k.querySelector(".ask-says"));
      expect(s.textContent, tool).toContain(`why ${tool}`);
      expect(before(must(k.querySelector(".ask-reason")), s)).toBe(true);
      clear();
    }
  });

  test("T-A4-33 the rule line: Allow and remember, the Auto sentence by the mode at the ask's seq, only when offered", async () => {
    await prompt({ offers: FULL });
    const rule = must(must(card()).querySelector(".ask-rule"));
    expect(rule.textContent).toBe(
      `Allow and remember adds this rule: git push origin main ${RULE_IN_AUTO}`,
    );
    expect(must(rule.querySelector("code")).textContent).toBe(
      "git push origin main",
    );
    clear();
    await prompt({ offers: ASKO }, { id: "c4" });
    expect(must(must(card()).querySelector(".ask-rule")).textContent).toBe(
      "Allow and remember adds this rule: git push origin main",
    );
    clear();

    const raisedInAuto: ChatEvent[] = [
      { type: "modeChanged", mode: "auto" },
      ...paHead(),
      askedA({ offers: FULL }),
      { type: "modeChanged", mode: "ask" },
    ];
    await win({
      chats: [
        a4Info("c3", {
          mode: "ask",
          state: "running",
          pendingAsk: true,
          lastSeq: raisedInAuto.length,
        }),
      ],
      events: raisedInAuto,
    });
    expect(must(card()).textContent).toContain(RULE_IN_AUTO);
    clear();
    const raisedInAsk: ChatEvent[] = [
      ...paHead(),
      askedA({ offers: FULL }),
      { type: "modeChanged", mode: "auto" },
    ];
    await win({
      chats: [
        a4Info("c3", {
          state: "running",
          pendingAsk: true,
          lastSeq: raisedInAsk.length,
        }),
      ],
      events: raisedInAsk,
    });
    expect(must(card()).querySelector(".ask-rule")).not.toBeNull();
    expect(must(card()).textContent).not.toContain(RULE_IN_AUTO);
    clear();

    await prompt({ offers: FULL_MINUS });
    expect(must(card()).querySelector(".ask-rule")).toBeNull();
    expect(cardButtons()).not.toContain("Allow and remember");
    clear();
    await prompt({
      tool: "edit_file",
      callId: "k9",
      summary: "C:\\w\\a.txt",
      alwaysAllow: "write a.txt",
      offers: FULL,
    });
    expect(cardButtons()).toEqual(["Deny"]);
  });
});

describe("S: scripts on the card", () => {
  test("T-A4-34 script headers: path, line count, order; unheld shows only its path and line", async () => {
    await prompt({ scripts: [SC_NEW], offers: AO });
    const head = must(scriptEl().querySelector(".ask-script-head"));
    expect(head.textContent).toBe("Script: tools/x.py · 300 lines");
    expect(must(head.querySelector("code")).textContent).toBe("tools/x.py");
    clear();
    for (const list of [
      [SC_NEW, SC_BIN],
      [SC_BIN, SC_NEW],
    ]) {
      await prompt({ scripts: list, offers: AO });
      expect(
        Array.from(must(card()).querySelectorAll(".ask-script-head code")).map(
          (c) => c.textContent,
        ),
      ).toEqual(list.map((x) => x.path));
      clear();
    }
    await prompt({ scripts: [SC_UH("missing")], offers: AO });
    const u = scriptEl();
    expect(u.textContent).toBe(
      "Script: w.shsvapna can't show or hold this file.",
    );
    expect(u.querySelector("pre")).toBeNull();
    expect(u.querySelector("button")).toBeNull();
    clear();
    const path = "tools/a\u202Eb <img src=x>.py";
    await prompt({ scripts: [{ ...SC_NEW, path }], offers: AO });
    const code = must(scriptEl().querySelector(".ask-script-head code"));
    expect(unescaped(code)).toBe(path);
    noMarkup(code);
  });

  test("T-A4-35 content: 40 lines, the truncation line, Show all and Show less send nothing", async () => {
    const s = await prompt({ scripts: [SC_NEW], offers: AO });
    const want = (n: number) =>
      Array.from({ length: n }, (_, i) => `line ${String(i + 1)}`);
    expect(preLines(scriptEl())).toEqual(want(40));
    expect(scriptEl().textContent).toContain(
      "Showing the first 40 of 300 lines.",
    );
    await click(scriptButton("Show all"));
    expect(preLines(scriptEl())).toEqual(want(300));
    await click(scriptButton("Show less"));
    expect(preLines(scriptEl())).toEqual(want(40));
    expect(sent(s.fr, "permission.scriptText")).toEqual([]);
    clear();
    for (const n of [40, 41]) {
      const content = want(n).join("\n");
      await prompt({
        scripts: [{ ...SC_NEW, content, lines: n }],
        offers: AO,
      });
      expect(preLines(scriptEl())).toEqual(want(40));
      if (n === 40) {
        expect(scriptEl().textContent).not.toContain("Showing the first");
        expect(scriptEl().querySelector("button")).toBeNull();
      } else {
        expect(scriptEl().textContent).toContain(
          "Showing the first 40 of 41 lines.",
        );
      }
      clear();
    }
    const wide = Array.from({ length: 10 }, (_, i) =>
      String(i).repeat(600),
    ).join("\n");
    await prompt({
      scripts: [{ ...SC_NEW, content: wide, lines: 10 }],
      offers: AO,
    });
    const shown = preLines(scriptEl());
    expect(Array.from(shown.join("")).length).toBeLessThanOrEqual(4000);
    expect(scriptEl().textContent).toContain(
      `Showing the first ${String(shown.length)} of 10 lines.`,
    );
    clear();
    const hostile = "\u001B[31m red\u0007 \u200B \u202E <script>x</script>";
    await prompt({
      scripts: [{ ...SC_NEW, content: hostile, lines: 1 }],
      offers: AO,
    });
    const pre = must(scriptEl().querySelector("pre"));
    expect(unescaped(pre)).toBe(hostile);
    expect(pre.querySelectorAll(".esc").length).toBeGreaterThanOrEqual(4);
    expect(pre.querySelector("script")).toBeNull();
  });

  test("T-A4-36 diffs: heading by diffAgainst, rows, 40-row and 4,000-character caps over the diff's rows, only line endings", async () => {
    for (const [script, heading] of [
      [SC_PIN, "Changes since you last allowed it:"],
      [SC_BASE, "Changes since the chat's starting copy:"],
    ] as const) {
      await prompt({ scripts: [script], offers: AO });
      expect(scriptEl().textContent).toContain(heading);
      expect(
        Array.from(scriptEl().querySelectorAll("pre > span")).map(
          (e) => e.textContent,
        ),
      ).toEqual(["a", "b", "c", "- old", "+ new", "… 12 unchanged lines", "z"]);
      clear();
    }
    const diff60 = Array.from({ length: 60 }, (_, i) => ({
      op: "add" as const,
      text: `n${String(i)}`,
    }));
    const s = await prompt({
      scripts: [{ ...SC_PIN, diff: diff60 }],
      offers: AO,
    });
    const rows = () => scriptEl().querySelectorAll("pre > span").length;
    expect(rows()).toBe(40);
    expect(scriptEl().textContent).toContain(
      "Showing the first 40 of 60 lines.",
    );
    await click(scriptButton("Show all"));
    expect(rows()).toBe(60);
    expect(sent(s.fr, "permission.scriptText")).toEqual([]);
    clear();
    // PR 163 review, a495e53: a collapsed diff keeps S2's 4,000-character cap, one long row or several.
    const rowTexts = () =>
      Array.from(scriptEl().querySelectorAll("pre > span"), (e) =>
        unescaped(e).replace(/^[+-] /, ""),
      );
    const long = "q".repeat(5000);
    const one = await prompt({
      scripts: [{ ...SC_PIN, diff: [{ op: "add", text: long }] }],
      offers: AO,
    });
    expect(rowTexts()).toEqual(["q".repeat(4000)]);
    expect(scriptEl().textContent).toContain("Showing the first 1 of 1 lines.");
    await click(scriptButton("Show all"));
    expect(rowTexts()).toEqual([long]);
    expect(sent(one.fr, "permission.scriptText")).toEqual([]);
    clear();
    const wideRows = ["a", "b", "c", "d"].map((c) => c.repeat(1500));
    await prompt({
      scripts: [
        {
          ...SC_PIN,
          diff: [
            { op: "same", text: must(wideRows[0]) },
            { op: "del", text: must(wideRows[1]) },
            { op: "add", text: must(wideRows[2]) },
            { op: "same", text: must(wideRows[3]) },
          ],
        },
      ],
      offers: AO,
    });
    expect(rowTexts()).toEqual([wideRows[0], wideRows[1], "c".repeat(1000)]);
    expect(rowTexts().join("").length).toBe(4000);
    expect(scriptEl().textContent).toContain("Showing the first 3 of 4 lines.");
    expect(scriptButton("Show all")).toBeTruthy();
    await click(scriptButton("Show all"));
    expect(rowTexts()).toEqual(wideRows);
    clear();
    await prompt({
      scripts: [
        {
          ...SC_PIN,
          diff: [
            { op: "del", text: "+x\u202E" },
            { op: "add", text: "<b>y</b>" },
          ],
        },
      ],
      offers: AO,
    });
    const spans = Array.from(scriptEl().querySelectorAll("pre > span"));
    expect(unescaped(must(spans[0]))).toBe("- +x\u202E");
    expect(unescaped(must(spans[1]))).toBe("+ <b>y</b>");
    noMarkup(scriptEl());
    clear();
    await prompt({
      scripts: [
        {
          ...SC_PIN,
          diff: [
            { op: "same", text: "a" },
            { op: "skip", count: 3 },
          ],
        },
      ],
      offers: AO,
    });
    expect(scriptEl().textContent).toContain("Only line endings changed.");
    expect(scriptEl().querySelector("pre")).toBeNull();
  });

  test("T-A4-37 cut by the daemon: Show all fetches the whole text once and shows it in place", async () => {
    const whole = Array.from({ length: 1000 }, (_, i) =>
      i === 499 ? "line 500 \u202E" : `line ${String(i + 1)}`,
    ).join("\n");
    const s = await prompt({ scripts: [SC_CUT], offers: FULL });
    s.fr.on("permission.scriptText", () => ({ content: whole }));
    const buttonsBefore = cardButtons();
    await click(scriptButton("Show all"));
    expect(sent(s.fr, "permission.scriptText")).toEqual([
      { chatId: "c3", askId: "a1", path: "tools/x.py" },
    ]);
    expect(unescaped(must(scriptEl().querySelector("pre")))).toBe(whole);
    await click(scriptButton("Show less"));
    await click(scriptButton("Show all"));
    expect(sent(s.fr, "permission.scriptText")).toHaveLength(1);
    expect(cardButtons()).toEqual(buttonsBefore);
    clear();

    const d = await prompt({ scripts: [SC_CUTD], offers: FULL });
    const held = d.fr.hold("permission.scriptText");
    const offered = cardButtons();
    await click(scriptButton("Show all"));
    expect(cardButtons()).toEqual(offered);
    held.resolve({ content: "whole\nfile" });
    await settle();
    expect(cardButtons()).toEqual(offered);
    const el = scriptEl();
    const diffPre = must(el.querySelector("pre.ask-diff"));
    const label = findText(el, "The whole file:");
    expect(before(diffPre, label)).toBe(true);
    const pres = Array.from(el.querySelectorAll("pre"));
    expect(unescaped(must(pres.at(-1)))).toBe("whole\nfile");
    clear();

    for (const err of [rpcError(-32602, "unknownScript"), disconnected()]) {
      const e = await prompt({ scripts: [SC_CUT], offers: AO });
      e.fr.on("permission.scriptText", () => {
        throw err;
      });
      await click(scriptButton("Show all"));
      expect(scriptEl().textContent).toContain(
        "svapna couldn't load the whole file.",
      );
      neutral();
      await key("y");
      expect(answers(e)).toEqual(["allowOnce"]);
      clear();
    }
    const again = await prompt({ scripts: [SC_CUT], offers: AO });
    let calls = 0;
    again.fr.on("permission.scriptText", () => {
      calls += 1;
      if (calls === 1) {
        throw rpcError(-32602, "unknownScript");
      }
      return { content: "ok" };
    });
    await click(scriptButton("Show all"));
    await click(scriptButton("Show less"));
    await click(scriptButton("Show all"));
    expect(sent(again.fr, "permission.scriptText")).toHaveLength(2);
    expect(unescaped(must(scriptEl().querySelector("pre")))).toBe("ok");
    clear();

    const off = await prompt({ scripts: [SC_CUT], offers: AO });
    await push(off, [conn("reconnecting")]);
    await click(scriptButton("Show all"));
    expect(sent(off.fr, "permission.scriptText")).toEqual([]);
    expect(scriptEl().textContent).toContain(
      "svapna couldn't load the whole file.",
    );
    await push(off, [CONNECTED]);
    clear();

    const two = await prompt({
      scripts: [SC_CUT, { ...SC_CUT, path: "tools/y.py" }],
      offers: AO,
    });
    two.fr.on("permission.scriptText", () => ({ content: "y" }));
    await click(scriptButton("Show all", 1));
    expect(sent(two.fr, "permission.scriptText")).toEqual([
      { chatId: "c3", askId: "a1", path: "tools/y.py" },
    ]);
  });

  test("T-A4-38 binary scripts: path, size and hash only", async () => {
    await prompt({ scripts: [SC_BIN], offers: AO });
    const el = scriptEl();
    expect(el.textContent).toContain("Binary file");
    expect(el.textContent).toContain("1.5 KB");
    expect(must(el.querySelector("code")).textContent).toBe("tools/t.exe");
    expect(must(el.querySelector(".mono")).textContent).toBe("4b825dc6…");
    expect(el.querySelector("pre")).toBeNull();
    expect(el.querySelector("button")).toBeNull();
    expect(el.textContent).not.toMatch(/\blines?\b/);
    clear();
    await prompt({ scripts: [{ ...SC_BIN, size: 3670016 }], offers: AO });
    expect(scriptEl().textContent).toContain("3.5 MB");
  });
});

describe("B: buttons and folded lines", () => {
  test("T-A4-39 the card shows exactly offers, in B1's order; the daemon decides", async () => {
    const rows: [PermissionAnswer[], string[]][] = [
      [AO, ["Allow once", "Deny"]],
      [
        FULL,
        ["Allow once", "Allow for this task", "Allow and remember", "Deny"],
      ],
      [FULL_MINUS, ["Allow once", "Allow for this task", "Deny"]],
      [ASKO, ["Allow once", "Allow and remember", "Deny"]],
      [
        ["deny", "alwaysAllow", "allowOnce", "allowForTask"],
        ["Allow once", "Allow for this task", "Allow and remember", "Deny"],
      ],
    ];
    for (const [offers, want] of rows) {
      await prompt({ offers });
      expect(cardButtons()).toEqual(want);
      clear();
    }
    for (const [stop, offers, n] of [
      [{ kind: "structural", reasons: ["defaultAsk"] }, FULL, 4],
      [
        {
          kind: "judge",
          class: CL("publishing"),
          stage: "strong",
          askAlways: true,
        },
        FULL,
        4,
      ],
      [
        {
          kind: "judge",
          class: CL("machineState"),
          stage: "strong",
          askAlways: false,
        },
        AO,
        2,
      ],
    ] as [PromptStop, PermissionAnswer[], number][]) {
      await prompt({ stop, offers });
      expect(cardButtons()).toHaveLength(n);
      clear();
    }
  });

  test("T-A4-40 keys, including T; nothing on an unoffered key, a modifier, a text field, the notice or out of view", async () => {
    const fresh: [string, KeyboardEventInit, string][] = [
      ["t", {}, "allowForTask"],
      ["T", { shiftKey: true }, "allowForTask"],
      ["е", { code: "KeyT" }, "allowForTask"],
      ["y", {}, "allowOnce"],
      ["a", {}, "alwaysAllow"],
      ["n", {}, "deny"],
    ];
    for (const [k, init, answer] of fresh) {
      const s = await prompt({ offers: FULL });
      await key(k, init);
      expect(sent(s.fr, "permission.answer"), k).toEqual([
        { chatId: "c3", askId: "a1", answer },
      ]);
      clear();
    }
    const ao = await prompt({ offers: AO });
    await key("t");
    await key("a");
    expect(answers(ao)).toEqual([]);
    clear();
    for (const init of [
      { repeat: true },
      { isComposing: true },
      { ctrlKey: true },
      { altKey: true },
      { metaKey: true },
    ]) {
      const s = await prompt({ offers: FULL });
      await key("t", init);
      expect(answers(s), JSON.stringify(init)).toEqual([]);
      clear();
    }
    const inComposer = await prompt({ offers: FULL });
    act(() => {
      composer().focus();
    });
    await key("t");
    expect(answers(inComposer)).toEqual([]);
    clear();
    const out = await prompt({ offers: FULL });
    setCardRect({ top: -500, bottom: -400 });
    await key("t");
    expect(answers(out)).toEqual([]);
    setCardRect({ top: 100, bottom: 200 });
    clear();
    const withNotice = await prompt(
      { offers: FULL },
      { id: "c1", patch: { mode: "acceptEdits" } },
    );
    await stab();
    expect(notice()).not.toBeNull();
    await key("t");
    neutral();
    await key("t", {}, document.body);
    expect(answers(withNotice)).toEqual([]);
    clear();

    const b = await prompt({ offers: FULL });
    const held = b.fr.hold("permission.answer");
    await click(cardButton("Allow for this task"));
    expect(answers(b)).toEqual(["allowForTask"]);
    await key("t");
    await key("y");
    expect(answers(b)).toHaveLength(1);
    held.reject(rpcError(-32602, "notOffered"));
    await settle();
    expect(must(must(card()).querySelector(".ask-error")).textContent).toBe(
      "That choice isn't offered for this.",
    );
    expect(cardButton("Allow for this task").disabled).toBe(false);
  });

  test("T-A4-41 folded lines; evidence in Auto by the ask's mode; Undo; replay", async () => {
    const outcomes: [ChatEvent, string][] = [
      [
        { type: "permissionAnswered", askId: "a1", answer: "allowOnce" },
        "Allowed once",
      ],
      [
        { type: "permissionAnswered", askId: "a1", answer: "allowForTask" },
        "Allowed for this task",
      ],
      [
        {
          type: "permissionAnswered",
          askId: "a1",
          answer: "alwaysAllow",
          ruleId: "r1",
        },
        "Allowed and remembered: git push origin main (evidence in Auto) Undo",
      ],
      [
        { type: "permissionAnswered", askId: "a1", answer: "alwaysAllow" },
        "Allowed once (the rule couldn't be saved)",
      ],
      [{ type: "permissionAnswered", askId: "a1", answer: "deny" }, "Denied"],
      [{ type: "permissionCancelled", askId: "a1" }, "Not answered (stopped)"],
    ];
    for (const [e, line] of outcomes) {
      const s = await prompt({ offers: FULL });
      await push(s, [ev("c3", 9, e)]);
      expect(folded()).toEqual([line]);
      expect(document.querySelector(".ask-undo") !== null).toBe(
        line.endsWith("Undo"),
      );
      clear();
    }
    const k = await prompt({ offers: ASKO }, { id: "c4" });
    await push(k, [
      ev("c4", 9, {
        type: "permissionAnswered",
        askId: "a1",
        answer: "alwaysAllow",
        ruleId: "r1",
      }),
    ]);
    expect(folded()).toEqual([
      "Allowed and remembered: git push origin main Undo",
    ]);
    clear();

    const u = await prompt({ offers: FULL });
    await push(u, [
      ev("c3", 9, {
        type: "permissionAnswered",
        askId: "a1",
        answer: "alwaysAllow",
        ruleId: "r1",
      }),
    ]);
    folded();
    await click(must(document.querySelector(".ask-undo")));
    expect(sent(u.fr, "rules.remove")).toEqual([
      { projectId: "p2", ruleId: "r1", chatId: "c3", askId: "a1" },
    ]);
    expect(folded()).toEqual(["Rule removed"]);
    clear();
    const g = await prompt({ offers: FULL });
    g.fr.on("rules.remove", () => {
      throw rpcError(-32602, "unknownRule");
    });
    await push(g, [
      ev("c3", 9, {
        type: "permissionAnswered",
        askId: "a1",
        answer: "alwaysAllow",
        ruleId: "r1",
      }),
    ]);
    folded();
    await click(must(document.querySelector(".ask-undo")));
    expect(folded()).toEqual(["That rule was already removed."]);
    clear();

    const replay: ChatEvent[] = [
      ...paa({ offers: FULL }),
      {
        type: "permissionAnswered",
        askId: "a1",
        answer: "alwaysAllow",
        ruleId: "r1",
      },
    ];
    const r = await win({
      chats: [a4Info("c3", { state: "running", lastSeq: replay.length })],
      events: replay,
    });
    expect(folded()).toEqual([
      "Allowed and remembered: git push origin main (evidence in Auto) Undo",
    ]);
    expect(foldLines().some((l) => l.includes("1 rule added"))).toBe(true);
    expect(sent(r.fr, "permission.answer")).toEqual([]);
    expect(sent(r.fr, "rules.remove")).toEqual([]);
  });

  test("T-A4-42 the wire answer stays alwaysAllow; no app string says Always allow", async () => {
    const sources = import.meta.glob<string>(
      ["../**/*.ts", "../**/*.tsx", "!../generated/**", "!../tests/**"],
      { query: "?raw", import: "default", eager: true },
    );
    const files = Object.keys(sources);
    expect(files.length).toBeGreaterThan(10);
    for (const f of files) {
      const strings =
        lessAllowRules(sources[f] ?? "").match(
          /"(?:[^"\\\n]|\\.)*"|`(?:[^`\\]|\\.)*`/g,
        ) ?? [];
      for (const str of strings) {
        expect(str, f).not.toMatch(/Always allow/i);
      }
    }
    const s = await prompt({ offers: FULL });
    await click(cardButton("Allow and remember"));
    expect(answers(s)).toEqual(["alwaysAllow"]);
  });

  test("T-A4-43 the rules line notes evidence in Auto after added and changed allow rules, not when Auto is off", async () => {
    const changes = [
      { change: "added" as const, rule: "allow run npm test" },
      { change: "added" as const, rule: "deny run rm" },
      { change: "changed" as const, rule: "allow run cargo" },
      { change: "removed" as const, rule: "allow run git status" },
    ];
    for (const availability of ["on", "dev", "off"]) {
      const s = await win({ chats: [a4Info("c3")], availability });
      await push(s, [rulesStatus("p2", "changedOutside", changes)]);
      const items = Array.from(
        document.querySelectorAll(".notice.rules li"),
      ).map((li) => li.textContent.replace(/\s+/g, " ").trim());
      expect(items).toHaveLength(4);
      const marked = items.map((t) => t.endsWith("(evidence in Auto)"));
      expect(marked, availability).toEqual(
        availability === "off"
          ? [false, false, false, false]
          : [true, false, true, false],
      );
      clear();
    }
  });
});
