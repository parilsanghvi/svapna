// @vitest-environment jsdom
/// <reference types="vite/client" />
// O9a: text from the repo, a model or a hand-edited file shows escaped, and the copy sweep (o9-app-tests.md T-O9-124, 126, 127).
import { describe, expect, test } from "vitest";
import type { ProjectConfig } from "../generated/ProjectConfig";
import { V, must, notice, noticeButton, rulesStatus } from "./a4-fixtures";
import { note, push } from "./harness";
import {
  CFG_A,
  COPY,
  HB,
  HS,
  HS_NAME,
  HS_NAME_SHOWN,
  HS_SHOWN,
  RL,
  button,
  cfgStatus,
  change,
  check,
  choice,
  click,
  esc,
  gear,
  group,
  held,
  heldLines,
  o9Info,
  open9,
  openPage,
  page,
  plainText,
  ruleView,
  status,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env();

function hidden(): (string | null)[] {
  return Array.from(page().querySelectorAll(".field-hidden")).map(
    (e) => e.textContent,
  );
}

describe("E1: escaped everywhere", () => {
  test("T-O9-124 every config value on the page shows escaped under its input", async () => {
    const one = [HS];
    await open9({
      p2: {
        ...CFG_A,
        test: [check(HS, HS, HS)],
        constraint: [check(`${HS}2`, HS, HS)],
        criteria: HS,
        testFiles: one,
        checkConfig: one,
        criticalPaths: one,
        copyIgnored: one,
        install: HS,
      },
    });
    await openPage("beta");
    const shown = COPY.S48 + HS_SHOWN;
    expect(hidden()).toEqual([
      ...Array<string>(3).fill(shown),
      `${shown}2`,
      ...Array<string>(8).fill(shown),
    ]);
    plainText(page());
  });

  test("T-O9-124 file paths, unknown keys, rules and the problem field show escaped", async () => {
    const path = `C:\\h\\${HS}`;
    const s = await open9({
      configure: (_fr, srv) => {
        srv.configs.p1 = {
          status: status("p1", "unreadable", {
            file: path,
            problem: { kind: "wrongType", field: HS },
            unknownKeys: [HS],
          }),
          config: null,
        };
        srv.rules.p1 = {
          ...RL,
          rules: [ruleView({ display: HS, exact: false, interpreter: HS })],
        };
      },
    });
    await push(s, [
      note("rules.status", {
        projectId: "p1",
        state: "unreadable",
        hash: null,
        file: path,
        ignoredRuleIds: [],
      }),
    ]);
    await openPage("alpha");
    const file = `C:\\h\\${HS_SHOWN}`;
    expect(text(held())).toContain(
      COPY.H7("alpha", file, `${HS_SHOWN} ${COPY.H8.wrongType}`),
    );
    expect(text(page())).toContain(COPY.S42 + file);
    expect(text(page())).toContain(COPY.S41 + HS_SHOWN);
    expect(text(page().querySelector(".notice.rules"))).toContain(file);
    expect(text(page().querySelector("tbody td"))).toBe(
      `${HS_SHOWN} ${COPY.R3}${COPY.R4(HS_SHOWN)}`,
    );
    plainText(page());
    plainText(must(document.querySelector("footer.statusbar")));
  });

  test("T-O9-124 the project's name shows escaped on every O9a surface", async () => {
    const folder = `C:\\work\\${HS_NAME}`;
    const s = await open9({
      chats: [
        o9Info("c1", {
          folder,
          projectPath: folder,
          autoNoticeVersion: V - 1,
        }),
      ],
    });
    expect(gear(HS_NAME_SHOWN).title).toBe(COPY.S1(HS_NAME_SHOWN));
    await openPage(HS_NAME_SHOWN);
    await click(choice(COPY.S21, COPY.S22[2]));
    const d = must(notice());
    expect(text(d.querySelector("h2"))).toBe(
      `Turn on Auto for ${HS_NAME_SHOWN}?`,
    );
    plainText(must(d.querySelector("h2")));
    await click(noticeButton("Not now"));
    s.srv.configs.p1 = {
      status: status("p1", "changedOutside", { hash: HB }),
      config: CFG_A,
    };
    await push(s, [cfgStatus("p1", "changedOutside", { hash: HB })]);
    expect(text(held())).toContain(COPY.H1(HS_NAME_SHOWN));
    expect(text(must(heldLines()[0]))).toBe(
      `${COPY.H9[0](HS_NAME_SHOWN)} ${COPY.H10}`,
    );
    plainText(must(held()));
    s.srv.configs.p1 = {
      status: status("p1", "unreadable", { problem: { kind: "io" } }),
      config: null,
    };
    await push(s, [note("projectConfig.status", s.srv.configs.p1.status)]);
    expect(text(must(heldLines()[0]))).toBe(
      `${COPY.H9[1](HS_NAME_SHOWN)} ${COPY.H10}`,
    );
    plainText(must(heldLines()[0]));
  });

  // mulberry32, a fixed seed.
  function randomStrings(count: number): string[] {
    let seed = 0x09a;
    const next = () => {
      seed = (seed + 0x6d2b79f5) | 0;
      let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    const alphabet = [
      ...Array.from("abz09 <>[]()*_`&\"'/\r\n\t\u200B\u202E\u2066\u00A0\uFEFF"),
      "😀",
      "<b>",
      "](http://x)",
      "<img src=x>",
    ];
    return Array.from({ length: count }, (_, i) =>
      [
        `${String(i)}:`,
        ...Array.from(
          { length: 1 + Math.floor(next() * 12) },
          () => alphabet[Math.floor(next() * alphabet.length)],
        ),
      ].join(""),
    );
  }

  test("T-O9-124 [P] 500 random commands on the held card and globs on the page show exactly as the escaper writes them", async () => {
    const all = randomStrings(500);
    const s = await open9();
    const lists: Partial<ProjectConfig> = {
      testFiles: all.slice(0, 200),
      checkConfig: all.slice(200, 400),
      criticalPaths: all.slice(400),
      copyIgnored: [],
    };
    s.srv.configs.p2 = {
      status: status("p2", "changedOutside", {
        changes: all.map((after) =>
          change({ field: "install", before: "", after }),
        ),
      }),
      config: { ...CFG_A, ...lists },
    };
    await openPage("beta");
    const shown = Array.from(
      must(held()).querySelectorAll(".held-changes > li"),
    ).map((l) => l.querySelectorAll("code")[1]?.textContent);
    expect(shown).toEqual(all.map((c) => esc(c)));
    expect(hidden()).toEqual(
      all.filter((c) => esc(c, true) !== c).map((c) => COPY.S48 + esc(c, true)),
    );
    plainText(page());
    const marks = page().querySelectorAll(".held-changes code *");
    for (const m of marks) {
      expect(m.textContent).toMatch(/^<U\+[0-9A-F]{4,6}>$/);
    }
  });

  test("T-O9-126 criteria keep their line breaks and escape the rest", async () => {
    const s = await open9();
    const HSL = "line1\r\nline2\u202E\nline3";
    s.srv.configs.p2 = {
      status: status("p2", "changedOutside", {
        changes: [change({ field: "criteria", before: "a", after: HSL })],
      }),
      config: { ...CFG_A, criteria: HSL },
    };
    await openPage("beta");
    const want = "line1<U+000D>\nline2<U+202E>\nline3";
    expect(must(held()).querySelectorAll("li code")[1]?.textContent).toBe(want);
    expect(hidden()).toEqual([COPY.S48 + want]);
  });
});

describe("E5: copy", () => {
  test("T-O9-127 no string in the app's copy oversells or says Always allow", () => {
    const copy = must(
      Object.values(
        import.meta.glob<string>("../model/copy.ts", {
          query: "?raw",
          import: "default",
          eager: true,
        }),
      )[0],
    );
    const o9 = copy.slice(copy.indexOf("export const REVIEW_LABEL"));
    expect(o9.length).toBeGreaterThan(5000);
    const install = /export const INSTALL_COPY[\s\S]*?\n};/.exec(copy)?.[0];
    for (const part of [o9, must(install)]) {
      expect(part).not.toMatch(
        /sandbox|guarantee|\bproved\b|Always allow|boundary/i,
      );
    }
  });

  test("T-O9-127 a page with everything open at once shows no raw name", async () => {
    const s = await open9({ p2: { ...CFG_A, defaultMode: "auto" } });
    s.srv.rules.p2 = { ...RL, state: "changedOutside" };
    s.srv.configs.p2 = {
      status: status("p2", "changedOutside", {
        hash: HB,
        changes: [
          change({ field: "escalation", before: "ask", after: "showPlan" }),
          change({
            field: "defaultMode",
            before: "acceptEdits",
            after: "auto",
          }),
        ],
      }),
      config: CFG_A,
    };
    await openPage("beta");
    await push(s, [
      rulesStatus("p2", "changedOutside", [
        { change: "added", rule: "allow npm test" },
      ]),
    ]);
    await click(button(group(COPY.S7[0]), COPY.S9[0]));
    expect(text(page())).not.toMatch(
      /changedOutside|showPlan|acceptEdits|timeoutMinutes|copyIgnored|gateRetries/,
    );
  });
});
