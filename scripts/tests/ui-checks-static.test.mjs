// UI-4's [S] cases (docs/specs/ui4-limits-and-checks-tests.md): what the files say, with no browser; static.ps1 runs it, so every CI run does.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { STATES } from "../../app/preview/states.ts";
import {
  colourFaults,
  colourList,
  exceptionFaults,
  exceptionList,
  themesOf,
} from "./ui-access.mjs";

const REPO = resolve(import.meta.dirname, "../..");
const CHECKER = "scripts/tests/ui-checks.mjs";
const PARTS = "scripts/tests/ui-parts.mjs";
const ACCESS = "scripts/tests/ui-access.mjs";
const KEYBOARD = "scripts/tests/ui-keyboard.mjs";
const TOKENS = "app/src/tokens.css";
const COLOUR_TEST = "app/src/tests/ui1-colour.test.tsx";
const SHOTS = "scripts/tests/ui-shots.mjs";
const PREVIEW = "app/preview/preview.tsx";
const MEMORY = "app/preview/memory.ts";
const CI = "scripts/ci.ps1";
const YML = ".github/workflows/ci.yml";
const NAMES = Object.keys(STATES);
const PACKAGES = /playwright-core|axe-core/;

const FILES = spawnSync(
  "git",
  ["-C", REPO, "ls-files", "-z", "-co", "--exclude-standard"],
  { encoding: "utf8", maxBuffer: 1e8 },
)
  .stdout.split("\0")
  .filter((f) => f !== "" && existsSync(join(REPO, f)));
const readRepo = (path) =>
  readFileSync(join(REPO, path), "utf8").replaceAll("\r\n", "\n");

// The repo as read, with a fault put into one file; the text it replaces must be there once.
const plant = (path, from, to) => (asked) => {
  const text = readRepo(asked);
  if (asked !== path) {
    return text;
  }
  assert.equal(text.split(from).length, 2, `${path} has no single "${from}"`);
  return text.replace(from, () => to);
};
const extra = (path, text) => (asked) =>
  asked === path ? `${readRepo(asked)}\n${text}\n` : readRepo(asked);

// The rule finds nothing in the repo, and finds each planted fault by its words.
function holds(rule, faults) {
  assert.deepEqual(rule(readRepo), []);
  for (const [what, read, words, ...rest] of faults) {
    const found = rule(read, ...rest).join("\n");
    assert.match(found, words, `${what} isn't caught`);
  }
}
const all = (text, re) => [...text.matchAll(re)].map((m) => m[1]);
const quoted = (text) => all(text, /"([^"]+)"/g);
const missing = (names, list, where) =>
  [...new Set(names)]
    .filter((n) => !list.includes(n))
    .map((n) => `${where} has ${n}, the list doesn't`);

// The states the preview page's own code asks for by name, and the beginnings it asks for.
function previewNames(read) {
  const page = read(PREVIEW);
  const memory = read(MEMORY);
  const steps = memory.slice(memory.indexOf("switch (name)"));
  return {
    names: [
      ...all(page, /\bscenario [!=]==\s*"([^"]+)"/g),
      ...all(page, /\[([^[\]]*)\]\s*\.includes\(\s*scenario,?\s*\)/g).flatMap(
        quoted,
      ),
      ...all(memory, /\b(?:s|scenario) [!=]==\s*"([^"]+)"/g),
      ...all(steps, /\b(?:case|name ===) "([^"]+)"/g).map((n) => `memory-${n}`),
    ],
    starts: all(
      `${page}${memory}`,
      /\b(?:s|scenario)\.startsWith\("([^"]+)"\)/g,
    ),
  };
}

// The states a script opens; `name-${x}` is read with the list that x runs through, just before it.
function openedNames(text) {
  const plain = [
    ...all(text, /\bs: "([^"]+)"/g),
    ...all(text, /\bs=([a-z][a-z0-9-]*)[`"&]/g),
    ...all(text, /\bgoTo\(\s*page,\s*"([^"]+)"/g),
    ...all(text, /\beachState\(\s*page,\s*\[([^\]]*)\]/g).flatMap(quoted),
  ];
  const made = text.matchAll(
    /(?:\bs: |\bgoTo\(\s*page,\s*)`([a-z0-9-]+)\$\{(\w+)\}`/g,
  );
  const spelled = [...made].flatMap(({ 1: start, 2: name, index }) => {
    const runs = new RegExp(
      `const ${name} of \\[([^\\]]*)\\]|\\[([^\\[\\]]*)\\]\\.(?:flatM|m)ap\\(\\(${name}\\)`,
      "g",
    );
    const last = [...text.slice(0, index).matchAll(runs)].at(-1);
    const rows = new RegExp(
      `const \\[${name},[^\\]]*\\] of (\\[[\\s\\S]*?\\n *\\])\\)`,
      "g",
    );
    const table = [...text.slice(0, index).matchAll(rows)].at(-1);
    const nearer = (table?.index ?? -1) > (last?.index ?? -1);
    const values = nearer
      ? all(table[1], /\[\s*"([\w-]+)"/g)
      : (last?.[1] ?? last?.[2] ?? "").match(/[\w-]+/g);
    return (values ?? ["(unread)"]).map((v) => start + v);
  });
  return [...plain, ...spelled];
}

test("U4-17 the preview page and the checker share one list", () => {
  const rule = (read, list = NAMES) => {
    const { names, starts } = previewNames(read);
    return [
      ...(/import \{ STATES \} from "\.\/states"/.test(read(PREVIEW))
        ? []
        : ["the preview page doesn't import the list"]),
      ...(read(CHECKER).includes('import("../../app/preview/states.ts")')
        ? []
        : ["the checker doesn't import the list"]),
      ...(names.length > 60 ? [] : [`only ${names.length} names were read`]),
      ...missing(names, list, "the preview page"),
      ...starts
        .filter((s) => !list.some((n) => n.startsWith(s)))
        .map((s) => `no state begins with ${s}`),
    ];
  };
  holds(rule, [
    [
      "a state only the page knows",
      extra(PREVIEW, 'if (scenario === "brand-new") {}'),
      /has brand-new/,
    ],
    [
      "a memory state only the page knows",
      plant(MEMORY, 'case "add":', 'case "brand-new":\n      case "add":'),
      /has memory-brand-new/,
    ],
    [
      "a name taken out of the list",
      readRepo,
      /has stopped/,
      NAMES.filter((n) => n !== "stopped"),
    ],
    [
      "a list of the page's own",
      plant(PREVIEW, 'from "./states"', 'from "./mine"'),
      /doesn't import the list/,
    ],
  ]);
});

test("U4-17 every state that ui-shots.mjs opens is in the list", () => {
  const rule = (read, list = NAMES) =>
    [SHOTS, PARTS].flatMap((f) => missing(openedNames(read(f)), list, f));
  holds(rule, [
    ["a shot", extra(SHOTS, 'x({ s: "brand-new" });'), /has brand-new/],
    [
      "a name put together",
      extra(
        SHOTS,
        'for (const q of ["2", "7"]) goTo(page, `settings-held-${q}`);',
      ),
      /has settings-held-7/,
    ],
    [
      "a name taken out of the list",
      readRepo,
      /has shell/,
      NAMES.filter((n) => n !== "shell"),
    ],
  ]);
});

const command = (text) => text.slice(text.indexOf("if (import.meta.main)"));

test("U4-30 nothing outside the checker changes its limits", () => {
  const rule = (read) => {
    const text = read(CHECKER);
    const main = command(text);
    const options = all(main, /^ {6}(\w+): \{/gm);
    const reads = all(text, /process\.env\.?(\w*|\[[^\]]*\])/g);
    return [
      ...(/^ {2}readyMs = 15_000,\n {2}deadlineMs = 1_500_000,$/m.test(text)
        ? []
        : ["the limits aren't 15 s and 25 minutes"]),
      ...(options.join() === "only,out" ? [] : [`options: ${options}`]),
      ...(/deadlineMs|readyMs/.test(main) ? ["the command sets a limit"] : []),
      ...reads
        .filter(
          (n) =>
            !["NODE_ENV", "RUNNER_TEMP", "GITHUB_STEP_SUMMARY"].includes(n),
        )
        .map((n) => `the checker reads the variable ${n}`),
      ...(/\{ & node scripts\/tests\/ui-checks\.mjs \}/.test(read(CI))
        ? []
        : ["ci.ps1 gives the checker something"]),
    ];
  };
  holds(rule, [
    [
      "a limit from a variable",
      plant(CHECKER, "= 1_500_000", "= Number(process.env.UI_LIMIT)"),
      /variable UI_LIMIT/,
    ],
    [
      "an option",
      plant(
        CHECKER,
        '      only: { type: "string" },',
        '      only: { type: "string" },\n      limit: { type: "string" },',
      ),
      /options: only,limit,out/,
    ],
    [
      "a limit in the command",
      plant(
        CHECKER,
        "      states: STATES,",
        "      states: STATES,\n      deadlineMs: 1e9,",
      ),
      /command sets a limit/,
    ],
    [
      "an argument in ci.ps1",
      plant(CI, "ui-checks.mjs }", "ui-checks.mjs --only chat }"),
      /ci\.ps1 gives/,
    ],
  ]);
});

const importsOf = (text) =>
  all(text, /(?:\bfrom|\bimport|\bimport\()\s*["']([^"']+)["']/g);

test("U4-42 no picture is kept or compared", () => {
  const rule = (read, files = FILES) => {
    const text = `${read(CHECKER)}${read(PARTS)}`;
    const shots = text.split(".screenshot(").length - 1;
    const alone = all(text, /^\s*(await \w+\s*\.screenshot\()/gm).length;
    return [
      ...files
        .filter((f) => /^scripts\/.*\.(png|jpe?g|webp|gif|bmp)$/i.test(f))
        .map((f) => `${f} is a picture`),
      ...(shots > 0 && shots === alone ? [] : ["a shot is used, not kept"]),
      ...(/pixelmatch|pngjs|looks-same|toHaveScreenshot|createHash/.test(text)
        ? ["the checker compares pictures"]
        : []),
    ];
  };
  holds(rule, [
    ["a picture", readRepo, /old\.png is a picture/, ["scripts/tests/old.png"]],
    [
      "a shot that is read",
      extra(CHECKER, "const got = await page.screenshot();"),
      /a shot is used/,
    ],
    [
      "a comparison",
      extra(CHECKER, 'import pixelmatch from "pixelmatch";'),
      /compares pictures/,
    ],
  ]);
});

const code = (text) => text.replace(/^\s*#.*$/gm, "");

test("U4-43 one step, reached through full mode alone", () => {
  const rule = (read) => {
    const ci = code(read(CI));
    const runs = ci.split("ui-checks.mjs").length - 1;
    const plans = all(ci, /\$plan\['ui'\] = (.*)$/gm);
    const step =
      /^if \(Select-Step \$plan 'ui' '[^']+'\) \{\n {4}Invoke-Step '[^']+' \{ & node scripts\/tests\/ui-checks\.mjs[^}]*\}\n\}$/m;
    return [
      ...(runs === 1 ? [] : [`ci.ps1 runs the checker ${runs} times`]),
      ...(step.test(ci) ? [] : ["the step isn't under its own plan switch"]),
      ...(plans.length === 1 &&
      plans[0].startsWith("@{ Run = ($Mode -eq 'full'); ")
        ? []
        : [`the plan is ${plans.join(" and ")}`]),
      ...FILES.filter((f) => f.startsWith(".github/workflows/"))
        .filter((f) => code(read(f)).includes("ui-checks.mjs"))
        .map((f) => `${f} runs the checker itself`),
    ];
  };
  holds(rule, [
    [
      "the plan's own switch",
      plant(
        CI,
        "Run = ($Mode -eq 'full'); Why = 'the browser",
        "Run = [bool]$FullWhy; Why = 'the browser",
      ),
      /the plan is/,
    ],
    [
      "a second step",
      extra(CI, "Invoke-Step 'again' { & node scripts/tests/ui-checks.mjs }"),
      /runs the checker 2 times/,
    ],
    [
      "a call in the workflow",
      extra(YML, "      - run: node scripts/tests/ui-checks.mjs"),
      /ci\.yml runs the checker itself/,
    ],
  ]);
});

test("U4-45 the step comes after the caches' go-ahead and stops the run", () => {
  const rule = (read) => {
    const ci = code(read(CI));
    const marks = {
      "the launcher's own mode": "if ($Mode -eq 'launcher') {\n    $paths",
      "the caches' go-ahead": '"build_ok=true`n"',
      "cargo deny": "Invoke-Step 'cargo deny' {",
      "the browser checks": "ui-checks.mjs",
      "the clean tree check": "'==> clean tree'",
    };
    const at = Object.entries(marks).map(([name, m]) => [name, ci.indexOf(m)]);
    const stop = ci.slice(ci.indexOf("function Stop-Ci"));
    const invoke = ci.slice(ci.indexOf("function Invoke-Step"));
    return [
      ...at.filter(([, i]) => i < 0).map(([name]) => `${name} isn't there`),
      ...at
        .slice(1)
        .filter(([, i], n) => i < at[n][1])
        .map(([name], n) => `${name} comes before ${at[n][0]}`),
      ...(/^[^}]*\n {4}exit 1\n\}/.test(stop) ? [] : ["Stop-Ci passes"]),
      ...(/if \(\$code -ne 0\) \{(?:(?!\n {4}\})[\s\S])*\n {8}Stop-Ci /.test(
        invoke.slice(0, invoke.indexOf("\n}\n")),
      )
        ? []
        : ["a failed step doesn't stop the run"]),
      ...(/if \(Select-Step \$plan 'ui'[\s\S]*?\n\}\n/
        .exec(ci)?.[0]
        .includes("-KeepGoing")
        ? ["the browser checks keep going after a failure"]
        : []),
    ];
  };
  const step = /if \(Select-Step \$plan 'ui'[\s\S]*?\n\}\n/.exec(readRepo(CI));
  const moved = (mark) => (path) => {
    const text = readRepo(path);
    return path === CI
      ? text.replace(step[0], "").replace(mark, () => `${step[0]}${mark}`)
      : text;
  };
  holds(rule, [
    [
      "a step before the go-ahead",
      moved(
        "if ($Mode -eq 'full' -and $Machine -le 1 -and $env:GITHUB_OUTPUT)",
      ),
      /comes before/,
    ],
    [
      "a step before the dependency checks",
      moved("if (Select-Step $plan 'audit'"),
      /comes before/,
    ],
    [
      "a failure that passes",
      plant(
        CI,
        "    Write-Summary\n    exit 1\n}",
        "    Write-Summary\n    exit 0\n}",
      ),
      /Stop-Ci passes/,
    ],
    [
      "a failed step that keeps going",
      plant(
        CI,
        '        Stop-Ci "step failed (exit code $code): $Name"',
        '        Write-Host "step failed (exit code $code): $Name"',
      ),
      /a failed step doesn't stop the run/,
    ],
    [
      "the browser checks keep going (C24.27 is for test binaries only)",
      plant(
        CI,
        "Invoke-Step 'browser checks (UI-4)' {",
        "Invoke-Step 'browser checks (UI-4)' -KeepGoing {",
      ),
      /keep going after a failure/,
    ],
  ]);
});

test("U4-47 the workflow keeps the folder the checker writes", () => {
  const rule = (read) => {
    const steps = read(YML)
      .split(/\n(?= {6}- )/)
      .filter((s) => code(s).includes("svapna-ui-checks"));
    const has = (re, what) =>
      steps.length === 1 && re.test(steps[0]) ? [] : [what];
    return [
      ...(steps.length === 1 ? [] : [`${steps.length} steps keep the shots`]),
      ...has(
        /^\s+uses: actions\/upload-artifact@[0-9a-f]{40} # v/m,
        "the action isn't pinned",
      ),
      ...has(
        /^\s+path: \$\{\{ runner\.temp \}\}\/svapna-ui-checks$/m,
        "the workflow keeps another folder",
      ),
      ...(read(CHECKER).includes(
        'default: join(process.env.RUNNER_TEMP ?? tmpdir(), "svapna-ui-checks")',
      )
        ? []
        : ["the checker writes elsewhere"]),
    ];
  };
  holds(rule, [
    [
      "an action by its tag",
      (path) =>
        readRepo(path).replace(
          /upload-artifact@[0-9a-f]{40}/,
          "upload-artifact@v7",
        ),
      /isn't pinned/,
    ],
    [
      "another folder",
      plant(YML, "/svapna-ui-checks", "/svapna-ui-checks-old"),
      /another folder/,
    ],
    [
      "a folder in the work tree",
      plant(CHECKER, "process.env.RUNNER_TEMP ?? tmpdir()", '"."'),
      /writes elsewhere/,
    ],
  ]);
});

const APP_FILES = FILES.filter((f) =>
  /^app\/.*\.(tsx?|m?js|html|css)$/.test(f),
);

test("U4-48 the browser package stays out of the app, and is pinned", () => {
  const rule = (read, files = APP_FILES) => {
    const own = JSON.parse(read("scripts/package.json"));
    const wanted = { ...own.dependencies, ...own.devDependencies };
    const lock = read("scripts/pnpm-lock.yaml");
    const versions = read("docs/versions.md");
    const installs = all(code(read(CI)), /pnpm --dir scripts (install.*)$/gm);
    return [
      ...["app/package.json", "app/pnpm-lock.yaml", ...files]
        .filter((f) => PACKAGES.test(read(f)))
        .map((f) => `${f} names a browser package`),
      ...(wanted["playwright-core"] ? [] : ["playwright-core isn't wanted"]),
      ...Object.entries(wanted).flatMap(([name, version]) => [
        ...(/^\d+\.\d+\.\d+$/.test(version)
          ? []
          : [`${name} ${version} isn't one version`]),
        ...(lock.includes(
          `      ${name}:\n        specifier: ${version}\n        version: ${version}\n`,
        )
          ? []
          : [`the lockfile has another ${name}`]),
        ...(versions.includes(`| ${name} | ${version} |`)
          ? []
          : [`docs/versions.md lacks ${name} ${version}`]),
      ]),
      ...(FILES.includes("scripts/pnpm-lock.yaml") ? [] : ["no lockfile"]),
      ...(installs.length === 1 && /--frozen-lockfile/.test(installs[0])
        ? []
        : ["CI installs without the lockfile"]),
    ];
  };
  holds(rule, [
    [
      "a package in the app",
      plant(
        "app/package.json",
        '"dependencies": {',
        '"dependencies": {\n    "playwright-core": "1.0.0",',
      ),
      /app\/package\.json names/,
    ],
    [
      "an import in the app",
      extra("app/src/main.tsx", 'import "axe-core";'),
      /app\/src\/main\.tsx names/,
    ],
    [
      "a range",
      plant(
        "scripts/package.json",
        '"playwright-core": "',
        '"playwright-core": "^',
      ),
      /isn't one version/,
    ],
    [
      "a version the lockfile and the list lack",
      (path) =>
        readRepo(path).replace(/("playwright-core": ")[^"]+/, "$10.0.1"),
      /another playwright-core[\s\S]*versions\.md lacks/,
    ],
    [
      "an install that may change the lockfile",
      plant(
        CI,
        "pnpm --dir scripts install --frozen-lockfile",
        "pnpm --dir scripts install",
      ),
      /without the lockfile/,
    ],
  ]);
});

test("U4-49 the app's own code knows nothing of the checks", () => {
  const rule = (read) =>
    APP_FILES.filter((f) => !f.startsWith("app/preview/")).flatMap((f) => {
      const text = read(f);
      return [
        ...importsOf(text)
          .filter((i) => /(^|\/)(preview|scripts)\//.test(i))
          .map((i) => `${f} imports ${i}`),
        ...(/data-ready|dataset\.ready|\bpreview\/index\.html/.test(text)
          ? [`${f} knows the preview page`]
          : []),
      ];
    });
  holds(rule, [
    [
      "an import of the list",
      extra("app/src/main.tsx", 'import { STATES } from "../preview/states";'),
      /main\.tsx imports/,
    ],
    [
      "an import of a script",
      extra(
        "app/src/main.tsx",
        'await import("../../scripts/tests/ui-parts.mjs");',
      ),
      /main\.tsx imports/,
    ],
    [
      "the ready mark",
      extra(
        "app/src/main.tsx",
        'document.documentElement.dataset.ready = "yes";',
      ),
      /knows the preview page/,
    ],
    [
      "the page as an entry",
      extra("app/vite.config.ts", 'const input = "preview/index.html";'),
      /vite\.config\.ts knows/,
    ],
  ]);
});

test("U4-50 the checker touches nothing real", () => {
  const rule = (read) => {
    const mine = [CHECKER, PARTS, ACCESS, KEYBOARD];
    const launches = all(read(CHECKER), /\bchromium\s*\.(\w+)\(/g);
    return [
      ...mine.flatMap((f) =>
        importsOf(read(f))
          .filter(
            (i) =>
              !/^node:(fs|fs\/promises|http|module|os|path|url|util)$/.test(
                i,
              ) &&
              ![
                "playwright-core",
                "./ui-parts.mjs",
                "./ui-access.mjs",
                "./ui-keyboard.mjs",
                "../../app/preview/states.ts",
              ].includes(i),
          )
          .map((i) => `${f} imports ${i}`),
      ),
      ...(launches.join() === "launch" ? [] : [`Edge starts by ${launches}`]),
      ...mine
        .filter((f) =>
          /svapna-daemon|svapna\.exe|SVAPNA_|[\\/]\.svapna|user-data-dir|executablePath|_API_KEY|\bAIza/.test(
            read(f),
          ),
        )
        .map((f) => `${f} names something real`),
      ...FILES.filter((f) => f.startsWith("app/preview/"))
        .filter((f) => read(f).includes("@tauri-apps"))
        .map((f) => `${f} reaches the window's bridge`),
    ];
  };
  holds(rule, [
    [
      "a program",
      extra(CHECKER, 'import { spawn } from "node:child_process";'),
      /imports node:child_process/,
    ],
    [
      "a program in the walk",
      extra(KEYBOARD, 'import { spawn } from "node:child_process";'),
      /ui-keyboard\.mjs imports node:child_process/,
    ],
    [
      "a kept profile",
      plant(CHECKER, ".launch(", ".launchPersistentContext("),
      /starts by launchPersistentContext/,
    ],
    [
      "the data folder",
      extra(PARTS, 'const home = join(homedir(), "/.svapna");'),
      /ui-parts\.mjs names something real/,
    ],
    [
      "the window's bridge",
      extra(PREVIEW, 'import { invoke } from "@tauri-apps/api/core";'),
      /preview\.tsx reaches the window's bridge/,
    ],
  ]);
});

const REAL_LIST = await colourList();
const listWith = (change) => {
  const list = structuredClone(REAL_LIST);
  change(list);
  return list;
};
const pairOf = (list, ink) => list.pairs.find((p) => p.ink === ink);

test("U4-57, 60 the real colours pass, with what UI-1 decided", () => {
  const rule = (read, list = REAL_LIST) => {
    const css = read(TOKENS);
    const covers = (ink, least, ...on) =>
      list.pairs.some(
        (p) =>
          p.ink === ink &&
          p.least >= least &&
          on.every((ground) => p.on.includes(ground)),
      );
    const fields = ["--bg", "--panel", "--surface-raised"];
    const ring = /var\((--[\w-]+)\)/.exec(themesOf(css).light["--focus-ring"]);
    return [
      ...colourFaults(css, list),
      ...(covers("--border-field", 3, ...fields) ? [] : ["field edges"]),
      ...(covers("--muted", 4.5, ...fields) ? [] : ["quiet text"]),
      ...(covers("--added", 4.5, "--panel") ? [] : ["added lines"]),
      ...(covers(ring?.[1], 3, ...fields) ? [] : ["the ring has no pair"]),
      ...(list.decoration.map((d) => d.token).join() === "--border,--scrim"
        ? []
        : ["the decoration has changed"]),
    ];
  };
  holds(rule, [
    [
      "a ring in a decoration's colour",
      plant(
        TOKENS,
        "--focus-ring: 2px solid var(--text)",
        "--focus-ring: 2px solid var(--border)",
      ),
      /the ring has no pair/,
    ],
    [
      "a faint colour called decoration",
      readRepo,
      /quiet text[\s\S]*the decoration has changed/,
      listWith((list) => {
        list.pairs = list.pairs.filter((p) => p.ink !== "--muted");
        list.decoration.push({ token: "--muted", why: "quiet" });
      }),
    ],
    [
      "an edge that may be fainter",
      readRepo,
      /quiet text/,
      listWith((list) => {
        pairOf(list, "--muted").least = 3;
      }),
    ],
    [
      "a faint colour",
      plant(TOKENS, "--muted: #6b6862", "--muted: #b4b4b4"),
      /--muted on --bg in light is 2\.07:1, not 4\.5:1/,
    ],
  ]);
});

// A small tokens.css and its list: one ink on one ground, and whatever a row adds.
const sheet = (light, dark = "") =>
  `:root { ${light} }\n@media (prefers-color-scheme: dark) { :root { ${dark} } }`;
const pair = (ink, on, least = 4.5) => ({ ink, on, least, for: "text" });
const faultsOf = (light, dark, pairs, decoration = []) =>
  colourFaults(sheet(light, dark), { pairs, decoration });

test("U4-58 a pair that is too faint", () => {
  const rows = [
    ["#b4b4b4", "2.07", true, true],
    ["#777777", "4.47", true, false],
    ["#767676", "4.54", false, false],
    ["#959595", "2.99", true, true],
    ["#949494", "3.03", false, false],
  ];
  for (const [ink, ratio, at45, at3] of rows) {
    const least45 = ["#959595", "#949494"].includes(ink) ? 3 : 4.5;
    for (const [least, fails] of [
      [least45, at45],
      [3, at3],
    ]) {
      const found = faultsOf(`--a: ${ink}; --b: #fff;`, "", [
        pair("--a", ["--b"], least),
      ]);
      const said = (theme) =>
        `--a on --b in ${theme} is ${ratio}:1, not ${least}:1`;
      assert.deepEqual(
        found,
        fails ? [said("light"), said("dark")] : [],
        `${ink} at ${least}`,
      );
    }
  }
});

test("U4-58 one theme, one ground, and every fault", () => {
  const one = [pair("--a", ["--b"])];
  const themes = (found) => found.map((f) => / in (\w+) is /.exec(f)?.[1]);
  const faint = "--a: #b4b4b4;";
  const good = "--a: #000; --b: #fff;";
  assert.deepEqual(themes(faultsOf(`${faint} --b: #fff;`, "--a: #000;", one)), [
    "light",
  ]);
  assert.deepEqual(themes(faultsOf(good, faint, one)), ["dark"]);
  assert.deepEqual(themes(faultsOf(good, "--b: #111;", one)), ["dark"]);
  const grounds = faultsOf(
    "--a: #595959; --b: #fff; --c: #eee; --d: #777; --e: #f6f6f6;",
    "",
    [pair("--a", ["--b", "--c", "--d", "--e"])],
  );
  assert.equal(grounds.length, 2, grounds.join("\n"));
  assert.ok(grounds.every((f) => f.startsWith("--a on --d ")));
  const two = faultsOf("--a: #b4b4b4; --c: #aaa; --b: #fff;", "", [
    pair("--a", ["--b"]),
    pair("--c", ["--b"]),
  ]);
  assert.match(two.join("\n"), /--a on --b[\s\S]*--c on --b/);
});

test("U4-59 every colour token is listed", () => {
  const base = "--a: #000; --b: #fff;";
  const one = [pair("--a", ["--b"])];
  assert.deepEqual(faultsOf(base, "", one), []);
  for (const value of [
    "#c96442",
    "#c96",
    "rgb(1 2 3)",
    "rgba(1, 2, 3, 0.5)",
    "hsl(10 20% 30%)",
    "rebeccapurple",
    "oklch(0.5 0.1 20)",
    "var(--a)",
  ]) {
    const unlisted = ["--new is in neither a pair nor decoration"];
    const both = faultsOf(`${base} --new: ${value};`, "", one);
    assert.deepEqual(both, unlisted, value);
    const dark = faultsOf(base, `--new: ${value};`, one);
    assert.deepEqual(dark, unlisted, `${value} in dark`);
  }
  const rest = [
    "--focus-ring: 2px solid var(--a);",
    "--shadow-card: 0 8px 24px rgb(0 0 0 / 16%);",
    "--space: 4px; --time: 120ms; --size: var(--space);",
    '--font: "Segoe UI", system-ui, sans-serif;',
    "/* --old: #123456; */",
  ];
  assert.deepEqual(faultsOf(`${base} ${rest.join(" ")}`, "", one), []);
  const gone = (name) => `${name} is listed, but tokens.css has no such colour`;
  assert.deepEqual(faultsOf(base, "", [...one, pair("--x", ["--b"])]), [
    gone("--x"),
  ]);
  assert.deepEqual(faultsOf(base, "", [pair("--a", ["--b", "--y"])]), [
    gone("--y"),
  ]);
  const drawn = [{ token: "--z", why: "a line" }];
  assert.deepEqual(faultsOf(base, "", one, drawn), [gone("--z")]);
});

test("U4-60 decoration needs a reason", () => {
  const css = "--a: #000; --b: #fff; --c: #ddd;";
  const one = [pair("--a", ["--b"])];
  const because = [{ token: "--c", why: "a line between rows" }];
  assert.deepEqual(faultsOf(css, "", one, because), []);
  for (const why of [undefined, "", "  "]) {
    assert.deepEqual(faultsOf(css, "", one, [{ token: "--c", why }]), [
      "--c is decoration without a reason",
    ]);
  }
  const both = [...because, { token: "--a", why: "a line" }];
  assert.deepEqual(faultsOf(css, "", one, both), [
    "--a is both an ink and decoration",
  ]);
});

test("U4-61, 62 a list that checks nothing, and colours that can't be read", () => {
  const css = "--a: #000; --b: #fff;";
  const rows = [
    [css, [pair("--a", []), pair("--a", ["--b"])], /--a is on no ground/],
    [css, [{ ink: "--a", on: ["--b"], for: "text" }], /has a least of undef/],
    [css, [pair("--a", ["--b"], 2)], /has a least of 2, not 3 or 4\.5/],
    [css, [pair("--a", ["--b"], "4.5")], /has a least of "4\.5", not/],
    [css, [{ ...pair("--a", ["--b"]), for: " " }], /doesn't say what it is/],
    ["--a: 2px;", [pair("--a", ["--b"])], /no colour token/],
    [
      "--a: rgb(0 0 0 / 50%); --b: #fff;",
      [pair("--a", ["--b"])],
      /is (3\.9\d|4\.0\d):1, not 4\.5:1/,
    ],
    [
      "--a: #000; --b: rgb(255 255 255 / 50%);",
      [pair("--a", ["--b"])],
      /--b is see-through in light, so not a ground/,
    ],
    [
      "--a: oklch(0.2 0.1 20); --b: #fff;",
      [pair("--a", ["--b"])],
      /--a is oklch\(0\.2 0\.1 20\) in light, which can't be read/,
    ],
  ];
  for (const [light, pairs, words] of rows) {
    assert.match(faultsOf(light, "", pairs).join("\n"), words);
  }
  assert.deepEqual(
    faultsOf("--a: rgb(0 0 0 / 50%); --b: #fff;", "", [
      pair("--a", ["--b"], 3),
    ]),
    [],
  );
});

test("U4-63 UI-1's own colour test uses the same list", () => {
  const rule = (read) => {
    const text = read(COLOUR_TEST);
    return [
      ...(text.includes("scripts/tests/ui-colours.json")
        ? []
        : ["the test has pairs of its own"]),
      ...importsOf(read(ACCESS))
        .filter((i) => !i.startsWith("node:"))
        .map((i) => `the colour rule needs ${i}, which CI may lack`),
      ...all(text, /\b(4\.5|3(?=\s*(?:\]| as const|:1)))/g).map(
        (n) => `the test has a ratio of its own, ${n}`,
      ),
    ];
  };
  holds(rule, [
    [
      "pairs of its own",
      plant(COLOUR_TEST, "scripts/tests/ui-colours.json", "mine.json"),
      /pairs of its own/,
    ],
    [
      "a ratio of its own",
      extra(COLOUR_TEST, 'const more = ["--muted", "--bg", 4.5] as const;'),
      /a ratio of its own, 4\.5/,
    ],
    [
      "a package in the colour rule",
      extra(ACCESS, 'import axe from "axe-core";'),
      /needs axe-core/,
    ],
  ]);
});

test("U4-90, 93 the exceptions file, and entries that are wrong", async () => {
  const real = await exceptionList();
  assert.deepEqual(exceptionFaults(real, NAMES), []);
  const entry = { state: "chat", rule: "button-name", reason: "24 Dec, why" };
  assert.deepEqual(exceptionFaults([entry], NAMES), []);
  const rows = [
    [{ reason: undefined }, /no reason$/],
    [{ reason: "" }, /no reason$/],
    [{ reason: "  " }, /no reason$/],
    [{ rule: undefined }, /no rule$/],
    [{ state: undefined }, /no state$/],
    [{ state: undefined, rule: "", reason: " " }, /no state, no rule, no rea/],
    [{ state: "nosuch" }, /"nosuch".*no such state$/],
    [{ state: "*" }, /no such state$/],
  ];
  for (const [change, words] of rows) {
    const [fault = "", ...more] = exceptionFaults(
      [{ ...entry, ...change }, entry],
      NAMES,
    );
    assert.match(fault, words);
    assert.deepEqual(more, []);
  }
  assert.deepEqual(exceptionFaults({}, NAMES), [
    "the exceptions are not a list",
  ]);
});
