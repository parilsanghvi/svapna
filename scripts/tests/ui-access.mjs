// UI-4 AC (#251): the colour tokens' contrast (AC1), axe-core's rules on the page (AC2), the way through it from the keyboard (AC3) and the exceptions (AC4).
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { join } from "node:path";

const HERE = import.meta.dirname;
const LEAST = [3, 4.5];
const NAMED = { black: "#000000", white: "#ffffff" };
const COLOUR =
  /^(#[0-9a-f]+|(rgb|hsl|hwb|lab|lch|oklab|oklch|color|color-mix|light-dark)a?\(.*\)|transparent|currentcolor)$/i;
const NOT_COLOURS =
  /^(none|auto|normal|bold|solid|inherit|initial|unset|linear|ease(-in)?(-out)?|serif|sans-serif|monospace)$/i;

const json = async (name) =>
  JSON.parse(await readFile(join(HERE, name), "utf8"));
export const colourList = () => json("ui-colours.json");
export const exceptionList = () => json("ui-exceptions.json");

function hslToRgb(h, s, l) {
  const at = (n) => {
    const k = (n + h / 30) % 12;
    return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1));
  };
  return [at(0), at(8), at(4)].map((c) => c * 255);
}

// Red, green, blue in 0 to 255 and alpha in 0 to 1, or null when it isn't written in a way this reads.
export function readColour(value) {
  const text = (NAMED[value.toLowerCase()] ?? value).trim().toLowerCase();
  const hex = /^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/.exec(text)?.[1];
  if (hex !== undefined) {
    const all = hex.length < 6 ? hex.replace(/./g, "$&$&") : hex;
    const [r, g, b, a = 255] = all.match(/../g).map((p) => parseInt(p, 16));
    return [r, g, b, a / 255];
  }
  const call = /^(rgb|hsl)a?\(([^()]*)\)$/.exec(text);
  const parts = call?.[2].split(/[\s,/]+/).filter((p) => p !== "") ?? [];
  if (
    parts.length < 3 ||
    parts.length > 4 ||
    parts.some((p) => !/^-?[\d.]+(%|deg)?$/.test(p))
  ) {
    return null;
  }
  const share = (p, whole) =>
    p.endsWith("%") ? (parseFloat(p) / 100) * whole : parseFloat(p);
  const alpha = parts[3] === undefined ? 1 : share(parts[3], 1);
  const [x, y, z] = parts;
  return call[1] === "rgb"
    ? [share(x, 255), share(y, 255), share(z, 255), alpha]
    : [
        ...hslToRgb(parseFloat(x), parseFloat(y) / 100, parseFloat(z) / 100),
        alpha,
      ];
}

function luminance(rgb) {
  const [r, g, b] = rgb.map((c) =>
    c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4,
  );
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

// WCAG 2 contrast of `ink` as drawn on the solid colour `ground`.
export function contrast([r, g, b, alpha], ground) {
  const drawn = [r, g, b].map((c, i) => c * alpha + ground[i] * (1 - alpha));
  const [low, high] = [luminance(drawn), luminance(ground.slice(0, 3))].sort(
    (p, q) => p - q,
  );
  return (high + 0.05) / (low + 0.05);
}

function tokensOf(css) {
  return Object.fromEntries(
    [...css.matchAll(/(--[\w-]+)\s*:\s*([^;}]+)/g)].map((m) => [
      m[1],
      m[2].trim(),
    ]),
  );
}

// Every custom property of both themes, dark's own laid over light's.
export function themesOf(css) {
  const bare = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const at = bare.search(/@media[^{]*prefers-color-scheme:\s*dark/);
  const light = tokensOf(at < 0 ? bare : bare.slice(0, at));
  const dark = at < 0 ? light : { ...light, ...tokensOf(bare.slice(at)) };
  return { light, dark };
}

// A token's value, followed through any `var()` that is the whole of it.
function valueOf(tokens, name, seen = []) {
  const value = tokens[name];
  const other = /^var\((--[\w-]+)\)$/.exec(value ?? "")?.[1];
  return other === undefined || seen.includes(other)
    ? value
    : valueOf(tokens, other, [...seen, name]);
}

const isColour = (value = "") =>
  COLOUR.test(value) || (/^[a-z]+$/i.test(value) && !NOT_COLOURS.test(value));

// AC1: everything wrong between the text of tokens.css and the list of its colours.
export function colourFaults(css, list) {
  const wrong = [];
  const themes = themesOf(css);
  const names = [
    ...new Set([...Object.keys(themes.light), ...Object.keys(themes.dark)]),
  ];
  const colours = names.filter((n) =>
    Object.values(themes).some((t) => isColour(valueOf(t, n))),
  );
  if (colours.length === 0) {
    return ["tokens.css has no colour token"];
  }
  const { pairs = [], decoration = [] } = list;
  const listed = new Set();
  const known = (name) => {
    listed.add(name);
    if (!colours.includes(name)) {
      wrong.push(`${name} is listed, but tokens.css has no such colour`);
      return false;
    }
    return true;
  };
  for (const { token, why } of decoration) {
    known(token);
    if (typeof why !== "string" || why.trim() === "") {
      wrong.push(`${token} is decoration without a reason`);
    }
    if (pairs.some((p) => p.ink === token)) {
      wrong.push(`${token} is both an ink and decoration`);
    }
  }
  for (const pair of pairs) {
    const { ink, on = [], least } = pair;
    if (on.length === 0) {
      wrong.push(`${ink} is on no ground`);
    }
    if (!LEAST.includes(least)) {
      wrong.push(
        `${ink} has a least of ${JSON.stringify(least)}, not 3 or 4.5`,
      );
    }
    if (typeof pair.for !== "string" || pair.for.trim() === "") {
      wrong.push(`${ink} doesn't say what it is for`);
    }
    const inkKnown = known(ink);
    for (const ground of on) {
      if (!known(ground) || !inkKnown) {
        continue;
      }
      for (const [theme, tokens] of Object.entries(themes)) {
        const [a, b] = [ink, ground].map((name) => {
          const value = valueOf(tokens, name) ?? "nothing";
          const colour = readColour(value);
          if (colour === null) {
            wrong.push(`${name} is ${value} in ${theme}, which can't be read`);
          }
          return colour;
        });
        if (a === null || b === null) {
          continue;
        }
        if (b[3] < 1) {
          wrong.push(`${ground} is see-through in ${theme}, so not a ground`);
          continue;
        }
        const ratio = contrast(a, b);
        if (ratio < least) {
          const shown = Math.floor(ratio * 100) / 100;
          wrong.push(
            `${ink} on ${ground} in ${theme} is ${shown.toFixed(2)}:1, not ${least}:1`,
          );
        }
      }
    }
  }
  for (const name of colours) {
    if (!listed.has(name)) {
      wrong.push(`${name} is in neither a pair nor decoration`);
    }
  }
  return [...new Set(wrong)];
}

// AC4: what is wrong with the entries themselves; `states` are the names there are.
export function exceptionFaults(exceptions, states) {
  if (!Array.isArray(exceptions)) {
    return ["the exceptions are not a list"];
  }
  return exceptions.flatMap((entry) => {
    const name = `exception ${JSON.stringify(entry)}`;
    const empty = ["state", "rule", "reason"].filter(
      (key) => typeof entry?.[key] !== "string" || entry[key].trim() === "",
    );
    return empty.length > 0
      ? [`${name}: no ${empty.join(", no ")}`]
      : states.includes(entry.state)
        ? []
        : [`${name}: no such state`];
  });
}

export async function axeSource() {
  const file = createRequire(import.meta.url).resolve("axe-core/axe.min.js");
  return readFile(file, "utf8");
}

// Rules left out for every state, each with its reason; the summary prints them.
export const LEFT_OUT = [
  {
    rule: "scrollable-region-focusable",
    on: null,
    reason:
      "Edge makes such a box a tab stop itself, and the Tab walk checks it",
  },
  {
    rule: "label-content-name-mismatch",
    on: '[role="treeitem"]',
    reason:
      "axe takes a whole branch for the row's label, and a memory's marks come before its title",
  },
];
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"];

// AC2: faults and undecided results of what the page shows now, each { rule, what }; `colours` looks at the contrast alone.
export function axeLook(page, colours) {
  return page.evaluate(
    async ([only, tags, leftOut]) => {
      const runOnly = only
        ? { type: "rule", values: ["color-contrast"] }
        : { type: "tag", values: tags };
      const out = (rule, node) =>
        leftOut.some(
          (l) =>
            l.rule === rule &&
            (l.on === null || node.element?.matches(l.on) === true),
        );
      const { violations, incomplete } = await window.axe.run(document, {
        runOnly,
        resultTypes: ["violations", "incomplete"],
        elementRef: true,
      });
      const list = (results) =>
        results.flatMap((result) =>
          result.nodes
            .filter((n) => !out(result.id, n))
            .map((node) => {
              const [why] = [...node.any, ...node.all, ...node.none];
              return {
                rule: result.id,
                what: `${node.target.join(" ")}: ${why?.message ?? result.help}`,
                hidden: why?.data?.messageKey === "elmPartiallyObscured",
              };
            }),
        );
      return { faults: list(violations), unsure: list(incomplete) };
    },
    [colours, TAGS, LEFT_OUT],
  );
}
