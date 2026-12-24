// UI-4 step 3's cases with no browser (docs/specs/ui4-speed-tests.md U4-117 to U4-119): the speed check's sums, and that nothing runs or ships it; static.ps1 runs it, so every CI run does.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "node:test";

const REPO = resolve(import.meta.dirname, "../..");
const SPEED = "scripts/tests/ui-speed.mjs";
const OWN = [
  SPEED,
  "scripts/tests/ui-speed.ps1",
  "scripts/tests/ui-speed-static.test.mjs",
  "scripts/tests/static.ps1",
];
const FILES = spawnSync(
  "git",
  ["-C", REPO, "ls-files", "-z", "-co", "--exclude-standard"],
  { encoding: "utf8", maxBuffer: 1e8 },
)
  .stdout.split("\0")
  .filter((f) => f !== "" && existsSync(join(REPO, f)));
const readRepo = (path) =>
  readFileSync(join(REPO, path), "utf8").replaceAll("\r\n", "\n");

// The script's own sums, without its packages, which this run doesn't have.
async function sums(change = (text) => text) {
  const [top, ...rest] = readRepo(SPEED).split("\nif (import.meta.url");
  assert.equal(rest.length, 1);
  const text = change(top.replaceAll(/^import .*$/gm, ""));
  return import(`data:text/javascript,${encodeURIComponent(text)}`);
}
const upTo = (n) => Array.from({ length: n }, (_, i) => i + 1);
const slow = (n) => [...Array(n).fill(500), ...Array(100 - n).fill(20)];

test("U4-117 the percentile and the median", async () => {
  const { percentile } = await sums();
  const mixed = upTo(100).map((i) => ((i * 37) % 101) + 0);
  const copy = [...mixed];
  assert.equal(percentile(mixed, 0.95), 95);
  assert.deepEqual(mixed, copy);
  assert.equal(percentile([7], 0.95), 7);
  assert.equal(percentile([7], 0.5), 7);
  assert.equal(percentile(Array(100).fill(12), 0.95), 12);
  assert.equal(percentile([5, 100, 9, 30, 10], 0.5), 10);
  assert.equal(percentile(slow(5), 0.95), 20);
  assert.equal(percentile(slow(6), 0.95), 500);
});

const LIMITS = {
  typing: 50,
  toolLine: 100,
  section: 100,
  shortChat: 100,
  longChat: 1000,
};
const timesOf = (by, only) =>
  Object.fromEntries(
    Object.entries(LIMITS).map(([kind, ms]) => [
      kind,
      Array(kind === "longChat" ? 5 : 100).fill(
        only === undefined || kind === only ? ms + by : 1,
      ),
    ]),
  );

test("U4-118 the verdict", async () => {
  const { LIMITS: own, verdict } = await sums();
  assert.deepEqual(
    Object.fromEntries(Object.entries(own).map(([k, l]) => [k, l.ms])),
    LIMITS,
  );
  const oks = (times) => verdict(times).map((r) => r.ok);
  assert.deepEqual(oks(timesOf(-1)), Array(5).fill(true));
  assert.deepEqual(oks(timesOf(0)), Array(5).fill(true));
  assert.deepEqual(oks(timesOf(0.1)), Array(5).fill(false));
  for (const kind of Object.keys(LIMITS)) {
    const missed = verdict(timesOf(0.1, kind)).filter((r) => !r.ok);
    assert.equal(missed.length, 1, kind);
    assert.equal(missed[0].kind, kind);
    assert.equal(missed[0].limit, LIMITS[kind]);
    assert.equal(missed[0].got, LIMITS[kind] + 0.1);
  }
  const typing = (n) => ({ ...timesOf(-1), typing: slow(n) });
  assert.equal(oks(typing(5))[0], true);
  assert.equal(oks(typing(6))[0], false);
  const opens = (list) => ({ ...timesOf(-1), longChat: list });
  assert.equal(oks(opens([5000, 900, 5000, 900, 900]))[4], true);
  assert.equal(oks(opens([5000, 900, 5000, 900, 5000]))[4], false);
  assert.ok(oks(opens([])).includes(false), "no times at all is no pass");
});

// Who names the speed check or its page, apart from its own files and the docs.
function namers(read) {
  return FILES.filter(
    (f) =>
      !OWN.includes(f) &&
      !/^(docs|app\/preview)\//.test(f) &&
      /\.(tsx?|jsx?|mjs|cjs|ps1|sh|ya?ml|json|html|toml|rs)$|^\.githooks\//.test(
        f,
      ),
  ).filter((f) => /ui-speed|preview[\\/]+speed|speed\.html/.test(read(f)));
}

test("U4-119 not in CI, not in the app", () => {
  assert.deepEqual(namers(readRepo), []);
  const planted = {
    "scripts/ci.ps1": "& node scripts/tests/ui-speed.mjs",
    ".github/workflows/ci.yml": "      - run: scripts/tests/ui-speed.ps1",
    "app/src/main.tsx": 'import "../preview/speed";',
    "app/vite.config.ts": 'const input = "preview/speed.html";',
    "scripts/package.json": '"speed": "node tests/ui-speed.mjs"',
  };
  for (const [path, line] of Object.entries(planted)) {
    assert.ok(FILES.includes(path), path);
    const read = (f) => (f === path ? `${readRepo(f)}\n${line}` : readRepo(f));
    assert.deepEqual(namers(read), [path]);
  }
  assert.ok(
    !/ui-speed/.test(
      readRepo("scripts/tests/static.ps1").replaceAll(
        "ui-speed-static.test.mjs",
        "",
      ),
    ),
    "static.ps1 runs the speed check itself",
  );
});
