// T-D11-04 [R], by hand on the PC with the real chats: `node scripts/tests/golden-real-chats.mjs <svapna home>` lists every run of 8 equal words between the golden set and those chats by its place in the set, never by its words; it only reads.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const RUN = 8;
const SET = fileURLToPath(
  new URL("../../crates/daemon/golden/set/", import.meta.url),
);

const wordsOf = (text) => text.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];

function* strings(value, path = "") {
  if (typeof value === "string") yield [path, value];
  else if (Array.isArray(value))
    for (const [n, own] of value.entries())
      yield* strings(own, `${path}[${n}]`);
  else if (value && typeof value === "object")
    for (const [key, own] of Object.entries(value))
      yield* strings(own, path ? `${path}.${key}` : key);
}

const runsOf = (words) =>
  words.slice(RUN - 1).map((_, at) => words.slice(at, at + RUN).join(" "));

function* filesBelow(folder, end) {
  for (const name of readdirSync(folder).sort()) {
    const path = join(folder, name);
    if (statSync(path).isDirectory()) yield* filesBelow(path, end);
    else if (name.endsWith(end)) yield path;
  }
}

function setRuns(folder) {
  const known = new Map();
  let texts = 0;
  for (const file of filesBelow(folder, ".json")) {
    for (const [path, text] of strings(
      JSON.parse(readFileSync(file, "utf8")),
    )) {
      texts += 1;
      for (const [at, run] of runsOf(wordsOf(text)).entries()) {
        if (!known.has(run)) known.set(run, []);
        known
          .get(run)
          .push({
            file: file.slice(folder.length).replaceAll("\\", "/"),
            path,
            at,
          });
      }
    }
  }
  return { known, texts };
}

function compare(known, home) {
  const found = new Map();
  const seen = { chats: 0, runs: 0, unread: 0 };
  const chats = join(home, "chats");
  if (!existsSync(chats)) return { found, seen };
  for (const chat of readdirSync(chats)) {
    const file = join(chats, chat, "messages.jsonl");
    if (!existsSync(file)) continue;
    seen.chats += 1;
    for (const line of readFileSync(file, "utf8").split("\n").filter(Boolean)) {
      let record;
      try {
        record = JSON.parse(line);
      } catch {
        seen.unread += 1;
        continue;
      }
      for (const [, text] of strings(record)) {
        for (const run of runsOf(wordsOf(text))) {
          seen.runs += 1;
          for (const { file: from, path, at } of known.get(run) ?? []) {
            const place = `${from} ${path}`;
            if (!found.has(place)) found.set(place, new Set());
            found.get(place).add(at);
          }
        }
      }
    }
  }
  return { found, seen };
}

function main(home) {
  if (!home) {
    console.log(
      "usage: node scripts/tests/golden-real-chats.mjs <svapna home>",
    );
    return 2;
  }
  const { known, texts } = setRuns(SET);
  const { found, seen } = compare(known, home);
  console.log(
    `the set: ${texts} texts with ${known.size} runs of ${RUN} words`,
  );
  console.log(
    `the home: ${seen.chats} chats with ${seen.runs} runs, ${seen.unread} lines that can't be read`,
  );
  if (known.size === 0 || seen.chats === 0 || seen.runs === 0) {
    console.log("not compared: there was nothing to look at");
    return 2;
  }
  for (const [place, at] of [...found].sort())
    console.log(
      `${place}: ${at.size} runs, the first at word ${Math.min(...at) + 1}`,
    );
  console.log(
    found.size === 0 && seen.unread === 0
      ? "no run of equal words"
      : `${found.size} places of the set stand in a real chat, or a line wasn't read`,
  );
  return found.size === 0 && seen.unread === 0 ? 0 : 1;
}

process.exitCode = main(process.argv[2]);
