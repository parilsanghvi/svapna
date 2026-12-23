// Screenshots of the UI audit's 14 states and O9's from the preview page, driven by ui-shots.ps1; Edge runs them, the engine WebView2 uses.
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    playwright: { type: "string" },
    url: { type: "string" },
    out: { type: "string" },
    only: { type: "string", default: "" },
  },
});

// UI-1 LY1 (U1-01): returns what breaks the rule on a page with a running answer and a queued message.
function paneFits({ cut }) {
  const wrong = [];
  const view = document.documentElement;
  const main = document.querySelector(".main");
  for (const [name, el] of [
    ["page", view],
    ["body", document.body],
    ["main pane", main],
  ]) {
    if (el.scrollWidth > el.clientWidth) {
      wrong.push(`${name} scrolls: ${el.scrollWidth} > ${el.clientWidth}`);
    }
  }
  const right = main.getBoundingClientRect().right;
  if (right > view.clientWidth) {
    wrong.push(`main pane ends at ${right}`);
  }
  for (const name of ["Stop", "Edit", "Remove"]) {
    const found = [...main.querySelectorAll("button")].filter(
      (b) => b.textContent.trim() === name,
    );
    if (found.length !== 1) {
      wrong.push(`${name}: ${found.length} buttons`);
      continue;
    }
    const box = found[0].getBoundingClientRect();
    const inside =
      box.width > 0 &&
      box.height > 0 &&
      box.left >= 0 &&
      box.top >= 0 &&
      box.right <= view.clientWidth &&
      box.bottom <= view.clientHeight;
    const hit = document.elementFromPoint(
      box.left + box.width / 2,
      box.top + box.height / 2,
    );
    if (!inside || !found[0].contains(hit)) {
      wrong.push(`${name} is not wholly in view: ${JSON.stringify(box)}`);
    }
  }
  const path = document.querySelector(".chat-header .chat-path");
  const isCut = path.scrollWidth > path.clientWidth;
  const dots = getComputedStyle(path).textOverflow === "ellipsis";
  if (cut !== undefined && (isCut !== cut || (cut && !dots))) {
    wrong.push(`path cut: ${isCut}, ellipsis: ${dots}, expected ${cut}`);
  }
  return wrong;
}

// UI-1 LY2 (U1-03): each of `parts` shares the edges of the page's column, which is centred and no wider than the token.
function oneColumn({ column, parts, bar }) {
  const wrong = [];
  const edges = (selector) => {
    const el = document.querySelector(selector);
    if (el === null) {
      wrong.push(`${selector} is not on the page`);
      return { left: NaN, right: NaN, width: NaN };
    }
    return el.getBoundingClientRect();
  };
  const near = (a, b) => Math.abs(a - b) <= 1;
  const col = edges(column);
  const pane = edges(".main");
  if (!near(col.left + col.right, pane.left + pane.right)) {
    wrong.push(`${column} is not centred: ${col.left} to ${col.right}`);
  }
  const widest = parseFloat(
    getComputedStyle(document.documentElement).getPropertyValue(
      "--content-width",
    ),
  );
  if (col.width > widest) {
    wrong.push(`${column} is ${col.width} wide`);
  }
  const scroller = document.querySelector(bar);
  if (scroller.offsetWidth === scroller.clientWidth) {
    wrong.push(`${bar} has no scrollbar room, so this proves nothing`);
  }
  for (const part of parts) {
    const box = edges(part);
    if (!near(box.left, col.left) || !near(box.right, col.right)) {
      wrong.push(
        `${part} ${box.left} to ${box.right}, column ${col.left} to ${col.right}`,
      );
    }
  }
  const line = edges(".statusbar");
  if (line.left !== 0 || line.right !== document.documentElement.clientWidth) {
    wrong.push(`status line ${line.left} to ${line.right}`);
  }
  return wrong;
}

// UI-1 LY6 (U1-10): the headers of a table with one column per alignment.
function tableHeaders() {
  const got = [...document.querySelectorAll(".md-table th")].map((th) =>
    getComputedStyle(th).textAlign.replace("start", "left"),
  );
  const want = ["left", "left", "center", "right"];
  return got.join() === want.join() ? [] : [`headers: ${got.join()}`];
}

// UI-1 LY7 (U1-11): each of `areas` scrolls, and every scrolling area is thin in the field colour, or in the system's under forced colours.
function scrollbars({ areas, forced = false }) {
  const wrong = [];
  const scrolls = (el) => {
    const style = getComputedStyle(el);
    return (
      (/auto|scroll/.test(style.overflowY) &&
        el.scrollHeight > el.clientHeight) ||
      (/auto|scroll/.test(style.overflowX) && el.scrollWidth > el.clientWidth)
    );
  };
  for (const area of areas) {
    if (![...document.querySelectorAll(area)].some(scrolls)) {
      wrong.push(`${area} doesn't scroll`);
    }
  }
  const ours = `${window.tokenColour("--border-field")} rgba(0, 0, 0, 0)`;
  for (const el of document.querySelectorAll("*")) {
    if (!scrolls(el)) {
      continue;
    }
    const { scrollbarWidth, scrollbarColor } = getComputedStyle(el);
    const colour = forced ? "auto" : ours;
    if (scrollbarWidth !== "thin" || scrollbarColor !== colour) {
      wrong.push(`${el.className}: ${scrollbarWidth}, ${scrollbarColor}`);
    }
  }
  const rows = document.querySelector(".rows");
  if (rows !== null) {
    const width = () =>
      document.querySelector(".rows-inner").getBoundingClientRect().width;
    const bar = () => rows.scrollHeight > rows.clientHeight;
    rows.style.maxHeight = "none";
    const slot = document.querySelector(".rows-inner");
    const height = slot.style.height;
    slot.style.height = "10px";
    slot.style.overflow = "hidden";
    const [without, first] = [bar(), width()];
    slot.style.height = "9999px";
    const [withBar, second] = [bar(), width()];
    slot.style.height = height;
    slot.style.overflow = "";
    if (without || !withBar || first !== second) {
      wrong.push(`text ${first} wide, ${second} with a bar`);
    }
  }
  return wrong;
}

// UI-1 CO1, CO2 (U1-13): each field's edge at rest and its placeholder; cards and the sidebar keep theirs.
function fieldEdges({ fields, others = [] }) {
  const wrong = [];
  document.activeElement?.blur();
  const edge = window.tokenColour("--border-field");
  const muted = window.tokenColour("--muted");
  for (const field of fields) {
    const all = document.querySelectorAll(field);
    if (all.length === 0) {
      wrong.push(`${field} is not on the page`);
    }
    for (const el of all) {
      const style = getComputedStyle(el);
      for (const side of ["Top", "Right", "Bottom", "Left"]) {
        const [width, colour] = [
          style[`border${side}Width`],
          style[`border${side}Color`],
        ];
        if (width !== "1px" || colour !== edge) {
          wrong.push(`${field} ${side}: ${width} ${colour}`);
        }
      }
    }
  }
  for (const el of document.querySelectorAll("[placeholder]")) {
    const { color, opacity } = getComputedStyle(el, "::placeholder");
    if (color !== muted || opacity !== "1") {
      wrong.push(`placeholder ${color} at ${opacity}`);
    }
  }
  for (const [other, side] of others) {
    const el = document.querySelector(other);
    const colour =
      el === null ? "missing" : getComputedStyle(el)[`border${side}Color`];
    if (colour !== window.tokenColour("--border")) {
      wrong.push(`${other}: ${colour}`);
    }
  }
  return wrong;
}

// UI-1 colours (U1-80), from pixels: the boxes, radios and scrollbar the engine draws, dark on the dark page and as before on the light one.
async function ownControls(page, { control, area, scheme }) {
  const wrong = [];
  const read = async (clip) => {
    const png = await page.screenshot({ clip });
    return page.evaluate(async (data) => {
      const image = new Image();
      image.src = `data:image/png;base64,${data}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      [canvas.width, canvas.height] = [image.width, image.height];
      const pen = canvas.getContext("2d");
      pen.drawImage(image, 0, 0);
      const { data: bytes } = pen.getImageData(0, 0, image.width, image.height);
      const count = new Map();
      for (let i = 0; i < bytes.length; i += 4) {
        const colour = bytes.slice(i, i + 3).join(" ");
        count.set(colour, (count.get(colour) ?? 0) + 1);
      }
      return [...count].sort((a, b) => b[1] - a[1]).map(([colour]) => colour);
    }, png.toString("base64"));
  };
  const light = (colour) =>
    colour
      .match(/\d+/g)
      .slice(0, 3)
      .map((c) => c / 255)
      .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
      .reduce((sum, c, i) => sum + c * [0.2126, 0.7152, 0.0722][i], 0);
  const contrast = (a, b) => {
    const [x, y] = [light(a), light(b)].sort((p, q) => q - p);
    return (x + 0.05) / (y + 0.05);
  };
  const [ground, thumb] = await page.evaluate(() =>
    ["--bg", "--border-field"].map(window.tokenColour),
  );
  const controls = await page.locator(control).all();
  const fills = async () => {
    const all = [];
    for (const one of controls) {
      await one.scrollIntoViewIfNeeded();
      const box = await one.boundingBox();
      const inset = box.width * 0.3;
      const [fill] = await read({
        x: box.x + inset,
        y: box.y + inset,
        width: box.width - 2 * inset,
        height: box.height - 2 * inset,
      });
      all.push({ fill, on: await one.isChecked() });
    }
    return all;
  };
  const bar = async () => {
    const clip = await page.locator(area).evaluate((el) => {
      const { right, y, height } = el.getBoundingClientRect();
      const width = (el.offsetWidth - el.clientWidth) / 2;
      const shown = el.scrollHeight > el.clientHeight && width > 0;
      return shown ? { x: right - width, y, width, height } : null;
    });
    return clip === null ? [] : read(clip);
  };
  const drawn = [await fills(), await bar()];
  const off = drawn[0].filter((c) => !c.on);
  if (off.length === 0) {
    wrong.push(`no ${control} is off`);
  }
  if (drawn[1].length === 0) {
    wrong.push(`${area} shows no scrollbar`);
  }
  if (scheme === "light") {
    await page.addStyleTag({
      content: ":root { color-scheme: normal !important; }",
    });
    const before = [await fills(), await bar()];
    if (JSON.stringify(before) !== JSON.stringify(drawn)) {
      wrong.push("light mode is not drawn as before");
    }
    return wrong;
  }
  const white = off.filter((c) => contrast(c.fill, ground) >= 3);
  if (white.length > 0) {
    wrong.push(
      `${white.length} of ${off.length} ${control} that are off are filled ${white[0].fill} on ${ground}`,
    );
  }
  for (const on of drawn[0].filter((c) => c.on)) {
    if (off.some((c) => contrast(c.fill, on.fill) < 3)) {
      wrong.push(`on ${on.fill} looks like off ${off[0].fill}`);
    }
  }
  const bright = drawn[1].find((c) => light(c) > light(thumb) + 0.01);
  if (bright !== undefined) {
    wrong.push(`the scrollbar has ${bright}`);
  }
  return wrong;
}

// UI-1 CO3 (U1-14): the pills and an answer's link in the text's colour, the link underlined.
function noAccent() {
  const wrong = [];
  const ink = window.tokenColour("--text");
  for (const quiet of [".state.running", ".state.interrupted", ".md-link"]) {
    const el = document.querySelector(quiet);
    if (el === null || getComputedStyle(el).color !== ink) {
      wrong.push(
        `${quiet}: ${el === null ? "missing" : "not the text colour"}`,
      );
    }
  }
  const link = document.querySelector(".md-link");
  if (
    link !== null &&
    !getComputedStyle(link).textDecorationLine.includes("underline")
  ) {
    wrong.push("the link is not underlined");
  }
  return wrong;
}

// UI-1 CO4 (U1-15): added lines in their colour, removed ones not, plain ones in the text's.
function addedLines({ diff, plain }) {
  const wrong = [];
  const added = window.tokenColour("--added");
  const kinds = { add: 0, del: 0, same: 0 };
  for (const line of document.querySelectorAll(`${diff} > span`)) {
    const kind = ["add", "del"].find((k) => line.classList.contains(k));
    kinds[kind ?? "same"]++;
    const { color } = getComputedStyle(line);
    const right =
      kind === "add"
        ? color === added && line.textContent.startsWith("+")
        : kind === "del"
          ? color !== added && line.textContent.startsWith("-")
          : color === window.tokenColour("--text");
    if (!right) {
      wrong.push(`${kind ?? "plain"} ${color}: ${line.textContent}`);
    }
  }
  if (kinds.add === 0 || kinds.del === 0 || (plain && kinds.same === 0)) {
    wrong.push(`${diff} lines: ${JSON.stringify(kinds)}`);
  }
  return wrong;
}

// UI-1 RV1 (U1-17): how a passed, a failed and any other result look.
function resultTones() {
  const wrong = [];
  for (const [tone, name, weight] of [
    ["passed", "--muted", "400"],
    ["failed", "--danger", "600"],
    ["open", "--text", "600"],
  ]) {
    const all = document.querySelectorAll(`.result.${tone}`);
    if (all.length === 0) {
      wrong.push(`no ${tone} result on the page`);
    }
    for (const el of all) {
      const { color, fontWeight } = getComputedStyle(el);
      if (color !== window.tokenColour(name) || fontWeight !== weight) {
        wrong.push(`${tone}: ${color} at ${fontWeight}`);
      }
    }
  }
  return wrong;
}

// UI-1 RV5 (U1-23): a quote's label is muted, its text indented behind a border line.
function quotedWords({ root }) {
  const wrong = [];
  const labels = document.querySelectorAll(`${root} .says-label`);
  if (labels.length === 0) {
    wrong.push(`no label in ${root}`);
  }
  for (const label of labels) {
    if (getComputedStyle(label).color !== window.tokenColour("--muted")) {
      wrong.push(`label ${getComputedStyle(label).color}`);
    }
    const quote = label.nextElementSibling;
    const { borderLeftWidth, borderLeftStyle, borderLeftColor } =
      getComputedStyle(quote);
    if (
      parseFloat(borderLeftWidth) === 0 ||
      borderLeftStyle !== "solid" ||
      borderLeftColor !== window.tokenColour("--border")
    ) {
      wrong.push(
        `line ${borderLeftWidth} ${borderLeftStyle} ${borderLeftColor}`,
      );
    }
    const text = document.createRange();
    text.selectNodeContents(quote);
    if (
      text.getBoundingClientRect().left <= label.getBoundingClientRect().left
    ) {
      wrong.push("the text is not indented");
    }
  }
  return wrong;
}

const SHOTS = [
  { name: "01-chat-light", s: "chat", w: 1440, h: 900 },
  { name: "02-chat-dark", s: "chat", w: 1440, h: 900, scheme: "dark" },
  { name: "03-shell", s: "shell", w: 1440, h: 900 },
  {
    name: "04-running",
    s: "running",
    w: 1440,
    h: 900,
    check: paneFits,
    arg: { cut: false },
  },
  { name: "05-stopped", s: "stopped", w: 1440, h: 900 },
  { name: "06-notices", s: "notices", w: 1440, h: 900 },
  { name: "07-empty", s: "empty", w: 1440, h: 900 },
  { name: "08-key", s: "key", w: 1440, h: 900 },
  { name: "09-died", s: "died", w: 1440, h: 900 },
  { name: "10-delete", s: "delete", w: 1440, h: 900 },
  { name: "11-narrow", s: "chat", w: 900, h: 800 },
  { name: "12-small", s: "chat", w: 640, h: 800 },
  { name: "13-wide", s: "chat", w: 2560, h: 1440 },
  { name: "14-text-scaling", s: "chat", w: 1440, h: 900, rootFont: "28px" },
  { name: "15-settings", s: "settings", w: 1440, h: 2600 },
  { name: "16-settings-dark", s: "settings", w: 1440, h: 900, scheme: "dark" },
  { name: "17-settings-held", s: "settings-held", w: 1440, h: 900 },
  { name: "18-settings-unreadable", s: "settings-unreadable", w: 1440, h: 900 },
  { name: "19-settings-auto", s: "settings-auto", w: 1440, h: 2600 },
  { name: "20-settings-small", s: "settings", w: 640, h: 900 },
  { name: "21-held", s: "held", w: 1440, h: 900 },
  { name: "22-installing", s: "installing", w: 1440, h: 900 },
  { name: "23-installed", s: "installed", w: 1440, h: 900 },
  { name: "24-setup", s: "setup", w: 1440, h: 900 },
  { name: "25-setup-waiting", s: "setup-waiting", w: 1440, h: 900 },
  { name: "26-onboarding", s: "onboarding", w: 1440, h: 900 },
  { name: "27-onboarding-limit", s: "onboarding-limit", w: 1440, h: 900 },
  { name: "28-draft", s: "draft", w: 1440, h: 900 },
  { name: "29-form", s: "form", w: 1440, h: 2300 },
  { name: "30-form-dark", s: "form", w: 1440, h: 900, scheme: "dark" },
  { name: "31-form-again", s: "form-again", w: 1440, h: 2300 },
  { name: "32-form-small", s: "form", w: 640, h: 900 },
  { name: "33-gate", s: "gate", w: 1440, h: 900 },
  { name: "34-gate-judge", s: "gate-judge", w: 1440, h: 900 },
  { name: "35-gate-card", s: "gate-card", w: 1440, h: 900 },
  {
    name: "36-gate-card-dark",
    s: "gate-card",
    w: 1440,
    h: 900,
    scheme: "dark",
  },
  { name: "37-gate-strip", s: "gate-strip", w: 1440, h: 900 },
  { name: "38-review", s: "review", w: 1440, h: 900 },
  { name: "39-review-inspect", s: "review-inspect", w: 1440, h: 900 },
  { name: "40-review-open", s: "review-open", w: 1440, h: 900 },
  { name: "41-review-whole", s: "review-whole", w: 1440, h: 900 },
  { name: "42-review-failed", s: "review-failed", w: 1440, h: 900 },
  { name: "43-review-running", s: "review-running", w: 1440, h: 900 },
  { name: "44-review-folded", s: "review-folded", w: 1440, h: 900 },
  { name: "45-check-ask", s: "check-ask", w: 1440, h: 900 },
  { name: "46-review-narrow", s: "review-open", w: 900, h: 900 },
  { name: "47-review-loading", s: "review-loading", w: 1440, h: 1300 },
  { name: "48-review-loaded", s: "review-open", w: 1440, h: 1300 },
  { name: "49-review-one-failed", s: "review-failed", w: 1440, h: 1300 },
  { name: "50-review-left-out", s: "review-left-out", w: 1440, h: 1300 },
  {
    name: "51-long-small",
    s: "long",
    w: 720,
    h: 480,
    check: paneFits,
    arg: { cut: true },
  },
  {
    name: "52-long-narrow",
    s: "long",
    w: 1000,
    h: 800,
    check: paneFits,
    arg: { cut: true },
  },
  {
    name: "53-long",
    s: "long",
    w: 1440,
    h: 900,
    check: paneFits,
    arg: { cut: true },
  },
  {
    name: "54-long-text-small",
    s: "long-text",
    w: 720,
    h: 480,
    check: paneFits,
    arg: {},
  },
  {
    name: "55-long-text-narrow",
    s: "long-text",
    w: 1000,
    h: 800,
    check: paneFits,
    arg: {},
  },
  {
    name: "56-long-text",
    s: "long-text",
    w: 1440,
    h: 900,
    check: paneFits,
    arg: {},
  },
  {
    name: "57-long-path-small",
    s: "long-path",
    w: 720,
    h: 480,
    check: paneFits,
    arg: { cut: true },
  },
  {
    name: "58-long-path-narrow",
    s: "long-path",
    w: 1000,
    h: 800,
    check: paneFits,
    arg: { cut: true },
  },
  {
    name: "59-long-path",
    s: "long-path",
    w: 1440,
    h: 900,
    check: paneFits,
    arg: { cut: true },
  },
  {
    name: "60-running-small",
    s: "running",
    w: 720,
    h: 480,
    check: paneFits,
    arg: {},
  },
  {
    name: "61-running-narrow",
    s: "running",
    w: 1000,
    h: 800,
    check: paneFits,
    arg: {},
  },
  ...[1000, 1440].flatMap((w) => [
    {
      name: `62-column-chat-${w}`,
      s: "chat",
      w,
      h: 800,
      check: oneColumn,
      arg: {
        column: ".rows-inner",
        parts: [".chat-header-inner", ".composer-box"],
        bar: ".rows",
      },
    },
    {
      name: `63-column-settings-${w}`,
      s: "settings",
      w,
      h: 800,
      act: (page) => page.getByLabel("Completion criteria").fill("changed"),
      check: oneColumn,
      arg: {
        column: ".settings-inner",
        parts: [".save-bar-inner"],
        bar: ".settings-body",
      },
    },
    {
      name: `64-column-form-${w}`,
      s: "form",
      w,
      h: 800,
      check: oneColumn,
      arg: {
        column: ".settings-inner",
        parts: [".save-bar-inner"],
        bar: ".settings-body",
      },
    },
  ]),
  { name: "65-table", s: "table", w: 1440, h: 900, check: tableHeaders },
  ...["light", "dark"].flatMap((scheme) => [
    {
      name: `66-scroll-${scheme}`,
      s: "scroll",
      w: 1000,
      h: 800,
      scheme,
      check: scrollbars,
      arg: { areas: [".rows", ".sidebar ul", ".ask-block"] },
    },
    {
      name: `67-scroll-settings-${scheme}`,
      s: "settings",
      w: 1000,
      h: 800,
      scheme,
      check: scrollbars,
      arg: { areas: [".settings-body"] },
    },
    {
      name: `68-fields-settings-${scheme}`,
      s: "settings",
      w: 1440,
      h: 2600,
      scheme,
      check: fieldEdges,
      arg: {
        fields: [
          ".field textarea.one-line",
          ".field textarea:not(.one-line)",
          '.field input[type="number"]',
        ],
        others: [
          [".sidebar", "Right"],
          [".check-row", "Top"],
        ],
      },
    },
    {
      name: `69-fields-chat-${scheme}`,
      s: "review",
      w: 1440,
      h: 900,
      scheme,
      check: fieldEdges,
      arg: {
        fields: [".composer-box"],
        others: [[".review-card", "Top"]],
      },
    },
    {
      name: `70-fields-key-${scheme}`,
      s: "key",
      w: 1440,
      h: 900,
      scheme,
      check: fieldEdges,
      arg: { fields: [".card input"], others: [[".card", "Top"]] },
    },
    {
      name: `99-controls-form-${scheme}`,
      s: "form",
      w: 1440,
      h: 900,
      scheme,
      act: (page) => page.locator(".draft-line input").first().check(),
      look: ownControls,
      arg: {
        control: '.main input[type="checkbox"]',
        area: ".settings-body",
        scheme,
      },
    },
    {
      name: `99-controls-settings-${scheme}`,
      s: "settings",
      w: 1440,
      h: 900,
      scheme,
      look: ownControls,
      arg: {
        control: '.main input[type="radio"]',
        area: ".settings-body",
        scheme,
      },
    },
    {
      name: `71-no-accent-${scheme}`,
      s: "running",
      w: 1440,
      h: 1600,
      scheme,
      check: noAccent,
    },
    {
      name: `72-added-edit-${scheme}`,
      s: "chat",
      w: 1440,
      h: 900,
      scheme,
      check: addedLines,
      arg: { diff: ".ask-card .ask-diff", plain: false },
    },
    {
      name: `73-added-script-${scheme}`,
      s: "scroll",
      w: 1440,
      h: 900,
      scheme,
      check: addedLines,
      arg: { diff: ".ask-card .ask-script-text", plain: true },
    },
    {
      name: `74-added-review-${scheme}`,
      s: "review-open",
      w: 1440,
      h: 1300,
      scheme,
      check: addedLines,
      arg: { diff: ".review-patch", plain: true },
    },
    {
      name: `75-tones-${scheme}`,
      s: "gate-strip",
      w: 1440,
      h: 900,
      scheme,
      check: resultTones,
    },
    {
      name: `76-quotes-divider-${scheme}`,
      s: "gate-strip",
      w: 1440,
      h: 900,
      scheme,
      act: (page) => page.locator(".gate-strip").last().click(),
      check: quotedWords,
      arg: { root: ".task-divider" },
    },
    {
      name: `77-quotes-card-${scheme}`,
      s: "review",
      w: 1440,
      h: 1300,
      scheme,
      check: quotedWords,
      arg: { root: ".review-card" },
    },
  ]),
  {
    name: "78-scroll-forced",
    s: "scroll",
    w: 1000,
    h: 800,
    forcedColors: "active",
    check: scrollbars,
    arg: { areas: [".rows", ".sidebar ul", ".ask-block"], forced: true },
  },
];

const only = values.only.split(",").filter((x) => x !== "");
const { chromium } = await import(
  pathToFileURL(join(values.playwright, "index.mjs")).href
);
mkdirSync(values.out, { recursive: true });
// Headless Edge hides scrollbars unless told not to; the app's window shows them.
const browser = await chromium.launch({
  channel: "msedge",
  ignoreDefaultArgs: ["--hide-scrollbars"],
});
let failed = 0;
let taken = 0;
try {
  for (const shot of SHOTS) {
    if (only.length > 0 && !only.some((o) => shot.name.includes(o))) {
      continue;
    }
    const context = await browser.newContext({
      viewport: { width: shot.w, height: shot.h },
      colorScheme: shot.scheme ?? "light",
      forcedColors: shot.forcedColors ?? "none",
      deviceScaleFactor: 1,
      locale: "en-GB",
      timezoneId: "UTC",
    });
    const page = await context.newPage();
    await page.addInitScript(() => {
      window.tokenColour = (name) => {
        const probe = document.createElement("i");
        probe.style.color = `var(${name})`;
        document.body.append(probe);
        const { color } = getComputedStyle(probe);
        probe.remove();
        return color;
      };
    });
    const errors = [];
    page.on("console", (m) => {
      if (m.type() === "error" && !m.location().url.endsWith("/favicon.ico")) {
        errors.push(m.text());
      }
    });
    page.on("pageerror", (e) => errors.push(String(e)));
    await page.goto(`${values.url}/preview/index.html?s=${shot.s}`);
    await page.waitForTimeout(900);
    if (shot.rootFont !== undefined) {
      await page.evaluate((size) => {
        document.documentElement.style.fontSize = size;
      }, shot.rootFont);
      await page.waitForTimeout(200);
    }
    if (shot.act !== undefined) {
      await shot.act(page);
      await page.waitForTimeout(200);
    }
    if (shot.check !== undefined) {
      errors.push(...(await page.evaluate(shot.check, shot.arg)));
    }
    if (shot.look !== undefined) {
      errors.push(...(await shot.look(page, shot.arg)));
    }
    const file = join(values.out, `${shot.name}.png`);
    await page.screenshot({ path: file });
    taken++;
    if (errors.length > 0) {
      failed++;
      console.log(`FAIL ${shot.name}: ${errors.slice(0, 3).join(" | ")}`);
    } else {
      console.log(`SHOT ${file}`);
    }
    await context.close();
  }
} finally {
  await browser.close();
}
if (taken === 0) {
  console.log(`FAIL no shot matches --only=${values.only}`);
}
process.exit(failed > 0 || taken === 0 ? 1 : 0);
