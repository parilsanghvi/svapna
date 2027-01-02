// Checks and screenshots of the app's features on the preview page in Edge, the engine WebView2 uses: daily in CI, or through ui-shots.ps1 on demand.
import { appendFileSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import {
  oneColumn,
  eachState,
  asks,
  watchMoves,
  movesOf,
  ASKED,
  pushed,
  firstFrame,
  nothingMoves,
  foldStays,
  installSeen,
} from "./ui-parts.mjs";
import { appPolicy, buildPreview, serve } from "./ui-checks.mjs";
import { DREAM_SHOTS } from "../../app/src/tests/d10b-browser.js";

const { values } = parseArgs({
  options: {
    playwright: { type: "string" },
    url: { type: "string" },
    out: { type: "string" },
    only: { type: "string", default: "" },
    pages: { type: "string", default: "4" },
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
  const path = window.pathCut();
  wrong.push(...path.wrong);
  if (cut !== undefined && (path.middle || path.end) !== cut) {
    wrong.push(`path cut: ${JSON.stringify(path)}, expected ${cut}`);
  }
  return wrong;
}

// pol3 CE6: which parts of the path are cut, and what breaks its rule: the drive is whole, a cut part ends in dots, and the end is cut only once nothing is left of the middle.
function installPathCut() {
  window.pathCut = () => {
    const [box, drive, middle, end] = [
      ".chat-header .chat-path",
      ".path-drive",
      ".path-middle",
      ".path-end",
    ].map((s) => document.querySelector(s));
    const isCut = (el) => el.scrollWidth > el.clientWidth + 1;
    const wrong = [];
    const [b, d] = [box, drive].map((el) => el.getBoundingClientRect());
    if (isCut(drive) || d.right > b.right + 0.5) {
      wrong.push("the drive is cut");
    }
    for (const el of [middle, end]) {
      if (isCut(el) && getComputedStyle(el).textOverflow !== "ellipsis") {
        wrong.push(`${el.className} is cut without dots`);
      }
      if (el.getBoundingClientRect().right > b.right + 0.5) {
        wrong.push(`${el.className} passes the path's end`);
      }
    }
    const left = middle.getBoundingClientRect().width;
    if (isCut(end) && left > 20) {
      wrong.push(`the end is cut with ${left} px of the middle left`);
    }
    return { middle: isCut(middle), end: isCut(end), wrong };
  };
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

// UI-1 MO1, MO2: what a step sees of the composer's text box and the chat.
const composerNow = (page) =>
  page.evaluate(() => {
    const box = document.querySelector(".composer textarea");
    const style = getComputedStyle(box);
    const row = parseFloat(style.lineHeight);
    const text =
      box.clientHeight -
      parseFloat(style.paddingTop) -
      parseFloat(style.paddingBottom);
    const limit = Math.min(10 * row, 0.4 * window.innerHeight);
    const send = [...document.querySelectorAll(".composer button")].find(
      (b) => b.textContent === "Send",
    );
    const at = send?.getBoundingClientRect();
    return {
      rows: text / row,
      text,
      limit,
      scrolls: box.scrollHeight > box.clientHeight + 1,
      sendInView:
        at !== undefined &&
        at.top >= 0 &&
        at.bottom <= window.innerHeight &&
        send.contains(
          document.elementFromPoint(
            at.left + at.width / 2,
            at.top + at.height / 2,
          ),
        ),
    };
  });

const isRows = (now, rows) => Math.abs(now.rows - rows) < 0.05;

const lines = (n) =>
  Array.from({ length: n }, (_, i) => `line ${i + 1}`).join("\n");

// UI-1 MO1 (U1-24): one row empty, the text's rows, then the limit.
async function composerGrows(page) {
  const wrong = [];
  const box = page.locator(".composer textarea");
  const wrapped = await box.evaluate((el) => {
    const style = getComputedStyle(el);
    const copy = document.createElement("div");
    copy.style.cssText = `position:absolute;visibility:hidden;white-space:pre-wrap;overflow-wrap:break-word;font:${style.font};line-height:${style.lineHeight};width:${style.width}`;
    document.body.append(copy);
    let text = "";
    while (
      copy.getBoundingClientRect().height <
      3.5 * parseFloat(style.lineHeight)
    ) {
      text += "word ";
      copy.textContent = `${text}word`;
    }
    copy.remove();
    return `${text}word`;
  });
  for (const [what, text, rows] of [
    ["empty", "", 1],
    ["3 lines", lines(3), 3],
    ["a wrapped line of 4", wrapped, 4],
    ["2 lines", lines(2), 2],
  ]) {
    await box.fill(text);
    const now = await composerNow(page);
    if (!isRows(now, rows) || now.scrolls) {
      wrong.push(`${what}: ${JSON.stringify(now)}`);
    }
  }
  await box.fill(lines(30));
  const full = await composerNow(page);
  if (
    Math.abs(full.text - full.limit) > 1 ||
    !full.scrolls ||
    !full.sendInView
  ) {
    wrong.push(`30 lines: ${JSON.stringify(full)}`);
  }
  await box.fill(lines(2));
  const back = await composerNow(page);
  if (!isRows(back, 2)) {
    wrong.push(`back to 2 lines: ${JSON.stringify(back)}`);
  }
  await box.fill(lines(30));
  return wrong;
}

// UI-1 MO1 (U1-25): the height follows a send, a switch of chats and a paste.
async function composerFollows(page) {
  const wrong = [];
  const box = page.locator(".composer textarea");
  const rows = async (what, want) => {
    await page.waitForTimeout(150);
    const now = await composerNow(page);
    if (!isRows(now, want)) {
      wrong.push(`${what}: ${JSON.stringify(now)}`);
    }
  };
  const open = (chat) =>
    page.locator(`[data-chat="${chat}"] .chat-row`).click();
  await box.fill(lines(3));
  await page.locator(".composer .send").click();
  await rows("after Send", 1);
  if ((await box.inputValue()) !== "") {
    wrong.push("Send left text in the box");
  }
  await box.fill(lines(6));
  await rows("a draft", 6);
  await open("c2");
  await rows("a chat with no draft", 1);
  await open("c1");
  await rows("the draft again", 6);
  await box.fill("");
  await box.evaluate((el, text) => {
    el.focus();
    const data = new DataTransfer();
    data.setData("text/plain", text);
    el.dispatchEvent(
      new ClipboardEvent("paste", {
        clipboardData: data,
        bubbles: true,
        cancelable: true,
      }),
    );
  }, lines(40));
  await rows("a paste of 40 lines", 1);
  if ((await box.inputValue()) === "") {
    wrong.push("the paste shows no chip");
  }
  return wrong;
}

// UI-1 MO2 (U1-26): the last row's distance from the bottom at the end, or the top row's place in the middle.
function chatHolds(end) {
  return async (page) => {
    const wrong = [];
    const mark = () =>
      page.evaluate((atEnd) => {
        const pane = document.querySelector(".rows");
        const view = pane.getBoundingClientRect();
        const slots = [...document.querySelectorAll(".row-slot")]
          .map((el) => ({ el, box: el.getBoundingClientRect() }))
          .sort((a, b) => a.box.top - b.box.top);
        const row = atEnd
          ? slots.at(-1)
          : slots.find(({ box }) => box.bottom > view.top + 1);
        return {
          id: row.el.dataset.index,
          at: atEnd ? view.bottom - row.box.bottom : row.box.top - view.top,
          height: view.height,
          left: pane.scrollHeight - pane.scrollTop - pane.clientHeight,
        };
      }, end);
    await page.evaluate((atEnd) => {
      const pane = document.querySelector(".rows");
      pane.scrollTop = atEnd
        ? pane.scrollHeight
        : (pane.scrollHeight - pane.clientHeight) / 2;
    }, end);
    await page.waitForTimeout(200);
    const before = await mark();
    if (!end && before.left < 100) {
      wrong.push(`not in the middle: ${JSON.stringify(before)}`);
    }
    const box = page.locator(".composer textarea");
    const queue = () =>
      page.evaluate(() => {
        window.pushToApp("chat.queueChanged", {
          chatId: "c1",
          pending: [
            { queueId: "q1", spans: [{ text: "And this", origin: "typed" }] },
          ],
          returned: [],
        });
      });
    for (const [what, change] of [
      ["8 lines typed", () => box.fill(lines(8))],
      ["cleared", () => box.fill("")],
      ["a queued message", queue],
      ["the held line", () => outside(page)],
    ]) {
      const last = await mark();
      await change();
      await page.waitForTimeout(200);
      const now = await mark();
      if (now.height === last.height) {
        wrong.push(`${what}: the chat's height didn't change`);
      }
      if (now.id !== before.id || Math.abs(now.at - before.at) > 1) {
        wrong.push(
          `${what}: row ${before.id} at ${before.at}, then row ${now.id} at ${now.at}`,
        );
      }
    }
    // A queued message that goes and comes within a frame, as when one is sent while another is taken.
    const moved = await page.evaluate(async () => {
      const wait = (ms) => new Promise((done) => setTimeout(done, ms));
      const pane = document.querySelector(".rows");
      const queued = (pending) => {
        window.pushToApp("chat.queueChanged", {
          chatId: "c1",
          pending,
          returned: [],
        });
      };
      const one = {
        queueId: "q1",
        spans: [{ text: "And this", origin: "typed" }],
      };
      const end = pane.scrollHeight - pane.scrollTop - pane.clientHeight <= 1;
      let count = 0;
      for (let i = 0; i < 10; i += 1) {
        const before = pane.scrollTop;
        queued([]);
        await wait(0);
        queued([one]);
        await wait(120);
        const left = pane.scrollHeight - pane.scrollTop - pane.clientHeight;
        if (end ? left > 1 : Math.abs(pane.scrollTop - before) > 1) {
          count += 1;
          pane.scrollTop = end ? pane.scrollHeight : before;
          await wait(120);
        }
      }
      return count;
    });
    if (moved > 0) {
      wrong.push(`a queue change within a frame moved it ${moved} times in 10`);
    }
    return wrong;
  };
}

// The project's settings file changed outside svapna.
function outside(page) {
  return page.evaluate(() => {
    window.pushToApp("projectConfig.status", {
      projectId: "p-E:\\svapna",
      state: "changedOutside",
      exists: true,
      hash: "h1",
      file: "E:\\svapna-home-dev\\projects\\p1.config.toml",
      changes: [],
      unknownKeys: [],
    });
  });
}

// UI-1 HC4 (U1-50): the card is the column, a long list scrolls inside it, and Acknowledge is in view.
function heldCard(count) {
  return async (page) => {
    const wrong = await page.evaluate((n) => {
      const bad = [];
      const list = document.querySelector(".held-config .held-changes");
      if (list.children.length !== n) {
        bad.push(`${list.children.length} changes shown, not ${n}`);
      }
      const scrolls = list.scrollHeight > list.clientHeight + 1;
      if (scrolls !== n > 2) {
        bad.push(`the list ${scrolls ? "scrolls" : "doesn't scroll"}`);
      }
      const tall = list.getBoundingClientRect().height;
      if (tall > window.innerHeight / 2 + 1) {
        bad.push(`the list is ${tall} tall`);
      }
      const body = window.settingsView();
      if (body.scrollTop !== 0) {
        bad.push(`the page is scrolled to ${body.scrollTop}`);
      }
      const view = body.getBoundingClientRect();
      const press = [...document.querySelectorAll(".held-config button")]
        .find((b) => b.textContent === "Acknowledge")
        .getBoundingClientRect();
      if (press.top < view.top || press.bottom > view.bottom) {
        bad.push(
          `Acknowledge ${press.top} to ${press.bottom}, view ${view.top} to ${view.bottom}`,
        );
      }
      return bad;
    }, count);
    return [
      ...wrong,
      ...(await page.evaluate(oneColumn, {
        column: ".settings-head .settings-head-inner",
        parts: [".held-config"],
        bar: (await page.evaluate(() => window.settingsView().className))
          .split(" ")
          .map((c) => `.${c}`)
          .join(""),
      })),
    ];
  };
}

// The links whose section has a heading in other words.
const HEADINGS = { "How you work": "How do you like to work?" };

// UI-1 SP5 (U1-57): a press brings the heading below the links, which stay in view to the page's end, or in a low window (UI-3 NL5) scroll away with it.
async function sectionLinks(page) {
  const wrong = [];
  const row = () =>
    page.evaluate(() => {
      const r = document
        .querySelector(".section-links")
        .getBoundingClientRect();
      return { top: r.top, bottom: r.bottom };
    });
  const low = await page.evaluate(() =>
    window.settingsView().matches(".settings-scroll"),
  );
  if (low !== page.viewportSize().height < 500) {
    wrong.push(`the links ${low ? "scroll" : "stay"} at this height`);
  }
  const links = page.locator(".section-links [role=link]");
  const count = await links.count();
  if (count !== 6) {
    wrong.push(`${count} links`);
  }
  for (let i = 0; i < count; i += 1) {
    const name = await links.nth(i).textContent();
    await links.nth(i).click();
    await page.waitForTimeout(400);
    const bottom = low ? 0 : (await row()).bottom;
    const at = await page.evaluate(() => {
      const el = document.activeElement;
      const r = el.getBoundingClientRect();
      const view = window.settingsView().getBoundingClientRect();
      return {
        text: el.textContent,
        top: r.top,
        bottom: r.bottom,
        end: view.bottom,
      };
    });
    if (at.text !== (HEADINGS[name] ?? name)) {
      wrong.push(`${name}: focus on ${at.text}`);
    }
    if (at.top < bottom - 1 || at.bottom > at.end + 1) {
      wrong.push(`${name}: at ${at.top}, links end at ${bottom}`);
    }
  }
  await page.evaluate(() => {
    const body = window.settingsView();
    body.scrollTop = body.scrollHeight;
  });
  await page.waitForTimeout(100);
  const end = await row();
  if (low ? end.bottom > 0 : end.top < 0 || end.bottom <= end.top) {
    wrong.push(`at the page's end the links are at ${end.top}`);
  }
  return wrong;
}

// UI-1 LY2 (U1-79): Back's text starts where the title and the links do, and its focus ring is whole.
async function backLinesUp(page) {
  await page.keyboard.press("Shift");
  await page.locator(".settings .back").focus();
  return page.evaluate(() => {
    const wrong = [];
    const textLeft = (selector) => {
      const range = document.createRange();
      range.selectNodeContents(document.querySelector(selector));
      return range.getBoundingClientRect().left;
    };
    const title = textLeft(".settings h1");
    for (const part of [".back", ".section-links [role=link]"]) {
      const left = textLeft(`.settings ${part}`);
      if (Math.abs(left - title) > 1) {
        wrong.push(`${part} text at ${left}, title at ${title}`);
      }
    }
    const back = document.querySelector(".settings .back");
    const style = getComputedStyle(back);
    const ring =
      parseFloat(style.outlineWidth) + parseFloat(style.outlineOffset);
    if (style.outlineStyle === "none" || !(ring > 0)) {
      wrong.push("Back has no focus ring, so this proves nothing");
    }
    let clips = back.parentElement;
    while (
      clips !== document.documentElement &&
      getComputedStyle(clips).overflow === "visible"
    ) {
      clips = clips.parentElement;
    }
    if (clips.closest(".settings") === null) {
      wrong.push("no part of the page clips the ring, so this proves nothing");
    }
    const edge = clips.getBoundingClientRect();
    const box = back.getBoundingClientRect();
    if (
      box.left - ring < edge.left ||
      box.top - ring < edge.top ||
      box.right + ring > edge.right ||
      box.bottom + ring > edge.bottom
    ) {
      wrong.push(
        `the ring is ${ring} around ${box.left} ${box.top} ${box.right} ${box.bottom}, what clips it ${edge.left} ${edge.top} ${edge.right} ${edge.bottom}`,
      );
    }
    return wrong;
  });
}

// UI-1 SB1 (U1-66): with the sidebar hidden, as it starts in a narrow window (UI-3 NL2), the main pane spans the window, nothing scrolls sideways, and the column keeps its edges.
function sidebarHidden(column) {
  return async (page) => {
    if (page.viewportSize().width >= 820) {
      await page.keyboard.press("Control+b");
      await page.waitForTimeout(200);
    }
    const wrong = await page.evaluate(() => {
      const bad = [];
      const wide = document.documentElement.clientWidth;
      if (document.querySelector(".sidebar") !== null) {
        bad.push("the sidebar is on the page");
      }
      const main = document.querySelector(".main").getBoundingClientRect();
      if (main.left !== 0 || Math.abs(main.right - wide) > 1) {
        bad.push(`main ${main.left} to ${main.right}, window ${wide}`);
      }
      if (document.documentElement.scrollWidth > wide) {
        bad.push(`the page is ${document.documentElement.scrollWidth} wide`);
      }
      return bad;
    });
    return [...wrong, ...(await page.evaluate(oneColumn, column))];
  };
}

// UI-1 MO3 (U1-27): text on top, mode left, Send right, one box; Shift+Tab on a button goes back.
async function insideTheBox(page) {
  const wrong = await page.evaluate(() => {
    const box = document.querySelector(".composer-box").getBoundingClientRect();
    const text = document
      .querySelector(".composer textarea")
      .getBoundingClientRect();
    const mode = document
      .querySelector(".composer button.mode")
      .getBoundingClientRect();
    const send = document
      .querySelector(".composer .send")
      .getBoundingClientRect();
    const bad = [];
    for (const [name, r] of [
      ["text", text],
      ["mode", mode],
      ["Send", send],
    ]) {
      if (
        r.left < box.left ||
        r.right > box.right ||
        r.top < box.top ||
        r.bottom > box.bottom
      ) {
        bad.push(`${name} is outside the box`);
      }
    }
    if (mode.top < text.bottom || send.top < text.bottom) {
      bad.push("a button isn't under the text");
    }
    if (mode.right > send.left || mode.left - box.left > 16) {
      bad.push(`mode ${mode.left} to ${mode.right}, Send from ${send.left}`);
    }
    if (box.right - send.right > 16) {
      bad.push(`Send ends at ${send.right}, the box at ${box.right}`);
    }
    return bad;
  });
  const mode = page.locator(".composer button.mode");
  const label = await mode.textContent();
  await page.locator(".composer textarea").fill("hello");
  await page.locator(".composer .send").focus();
  for (const want of ["button.mode", "textarea"]) {
    await page.keyboard.press("Shift+Tab");
    if (
      !(await page.evaluate(
        (s) => document.activeElement.matches(`.composer ${s}`),
        want,
      ))
    ) {
      wrong.push(`Shift+Tab didn't go to ${want}`);
    }
  }
  if ((await mode.textContent()) !== label) {
    wrong.push("Shift+Tab on a button changed the mode");
  }
  return wrong;
}

// UI-1 MO4 (U1-28): the menu lies above the mode button and inside the window, and holds every mode.
async function menuAbove(page) {
  await page.locator(".composer button.mode").click();
  await page.waitForTimeout(200);
  return page.evaluate(() => {
    const menu = document.querySelector('[role="menu"]');
    const r = menu.getBoundingClientRect();
    const b = document
      .querySelector(".composer button.mode")
      .getBoundingClientRect();
    const items = [...menu.querySelectorAll("[role=menuitemradio]")];
    const names = items.map((i) => i.querySelector("strong")?.textContent);
    const hidden = items.filter((i) => {
      const x = i.getBoundingClientRect();
      return !i.contains(
        document.elementFromPoint(x.left + x.width / 2, x.top + x.height / 2),
      );
    });
    return [
      ...(r.bottom <= b.top + 1
        ? []
        : [`menu ends at ${r.bottom}, button starts at ${b.top}`]),
      ...(r.top >= 0 &&
      r.left >= 0 &&
      r.right <= window.innerWidth &&
      r.bottom <= window.innerHeight
        ? []
        : [`menu is outside the window: ${JSON.stringify(r)}`]),
      ...(names.join(" ") === "Plan: Ask: Accept edits: Auto:"
        ? []
        : [`the modes are ${names.join(" ")}`]),
      ...hidden.map((i) => `covered: ${i.textContent}`),
    ];
  });
}

// UI-1 CB1 to CB3 (U1-37): hidden until hover or focus, and no text line moves.
async function copyShows(page) {
  const wrong = [];
  const textLines = () =>
    page.evaluate(() => {
      const out = [];
      const walk = document.createTreeWalker(
        document.querySelector(".rows"),
        NodeFilter.SHOW_TEXT,
      );
      while (walk.nextNode()) {
        if (walk.currentNode.parentElement.closest(".copy") === null) {
          const range = document.createRange();
          range.selectNodeContents(walk.currentNode);
          out.push(
            ...[...range.getClientRects()].map((r) =>
              [r.left, r.top, r.right, r.bottom].map(Math.round).join(),
            ),
          );
        }
      }
      return out;
    });
  const away = async () => {
    await page.mouse.move(1, 1);
    await page.evaluate(() => document.activeElement.blur());
  };
  await page.context().grantPermissions(["clipboard-write"]);
  await away();
  for (const [kind, host] of [
    ["answer", ".answer:has(.md-code)"],
    ["block", ".md-code"],
  ]) {
    const at = page.locator(host).last();
    const copy = at.locator("> .copy");
    await at.scrollIntoViewIfNeeded();
    await page.waitForTimeout(100);
    const before = (await textLines()).join("|");
    const opacity = () => copy.evaluate((el) => getComputedStyle(el).opacity);
    const same = async (what) => {
      if ((await textLines()).join("|") !== before) {
        wrong.push(`${kind}: text moved on ${what}`);
      }
    };
    if ((await opacity()) !== "0") {
      wrong.push(`${kind}: shown with no hover`);
    }
    await at.hover({ position: { x: 5, y: 5 } });
    if ((await opacity()) !== "1") {
      wrong.push(`${kind}: hidden on hover`);
    }
    await same("hover");
    await away();
    await page.locator(".composer textarea").focus();
    await page.keyboard.press("Shift+Tab");
    await copy.focus();
    if ((await opacity()) !== "1") {
      wrong.push(`${kind}: hidden on focus`);
    }
    await same("focus");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(100);
    if ((await copy.textContent()) !== "Copied") {
      wrong.push(`${kind}: no Copied`);
    }
    await same("Copied");
    await page.waitForTimeout(1600);
    await away();
  }
  const covered = await page.evaluate(() => {
    const b = [...document.querySelectorAll(".answer > .copy")];
    return b.filter((c) => {
      const r = c.getBoundingClientRect();
      const range = document.createRange();
      range.selectNodeContents(c.parentElement.querySelector(".row.model"));
      return [...range.getClientRects()].some(
        (t) =>
          t.width > 0 &&
          t.left < r.right &&
          t.right > r.left &&
          t.top < r.bottom - 1 &&
          t.bottom > r.top + 1,
      );
    }).length;
  });
  if (covered > 0) {
    wrong.push(`${covered} answer Copy buttons lie over text`);
  }
  return wrong;
}

// UI-1 PL2, PL3 (U1-42): the waiting line changes no size or scroll place, covers nothing at the end, and a click brings the card.
async function lineMovesNothing(page) {
  const wrong = [];
  const now = () =>
    page.evaluate(() => {
      const pane = document.querySelector(".rows");
      const line = document.querySelector(".waiting-line");
      const box = line?.getBoundingClientRect();
      const ends = [
        ...document.querySelectorAll(".rows button, .row-slot"),
      ].filter((el) => el.getBoundingClientRect().height > 0);
      const last = Math.max(
        ...ends.map((el) => el.getBoundingClientRect().bottom),
      );
      return {
        client: pane.clientHeight,
        height: pane.scrollHeight,
        top: pane.scrollTop,
        line: line === null ? null : line.textContent,
        lineBottom: box?.bottom,
        composerTop: document.querySelector(".composer").getBoundingClientRect()
          .top,
        paneBottom: pane.getBoundingClientRect().bottom,
        covered:
          box !== undefined &&
          ends.some((el) => {
            const r = el.getBoundingClientRect();
            return r.top < box.bottom - 1 && r.bottom > box.top + 1;
          }),
        spare:
          pane.scrollHeight -
          pane.scrollTop -
          (last - pane.getBoundingClientRect().top),
      };
    });
  const to = async (where) => {
    await page.evaluate((w) => {
      const pane = document.querySelector(".rows");
      if (w === "card") {
        document.querySelector("[data-card]").scrollIntoView();
      } else {
        pane.scrollTop = w === "end" ? pane.scrollHeight : 0;
      }
    }, where);
    await page.waitForTimeout(250);
    return now();
  };
  await to("end");
  const end = await to("end");
  if (end.line === null) {
    wrong.push("no line at the end, though the card is far above");
  }
  if (end.covered) {
    wrong.push(`the line covers a row or a button: ${JSON.stringify(end)}`);
  }
  if (Math.abs(end.lineBottom - end.composerTop) > 1) {
    wrong.push(`line ends at ${end.lineBottom}, composer ${end.composerTop}`);
  }
  await page.locator(".composer textarea").focus();
  await page.locator(".waiting-line").click();
  await page.waitForTimeout(400);
  const card = await now();
  const seen = await page.evaluate(() => {
    const el = document.querySelector("[data-card]");
    const r = el?.getBoundingClientRect();
    const p = document.querySelector(".rows").getBoundingClientRect();
    return r !== undefined && r.bottom > p.top && r.top < p.bottom;
  });
  if (!seen || card.line !== null) {
    wrong.push(`a click left the card out of view: ${JSON.stringify(card)}`);
  }
  if (
    !(await page.evaluate(() => document.activeElement.matches("textarea")))
  ) {
    wrong.push("a click moved focus");
  }
  if (card.client !== end.client || card.height !== end.height) {
    wrong.push(
      `sizes: ${end.client}/${end.height} with it, ${card.client}/${card.height} without`,
    );
  }
  await page.waitForTimeout(300);
  const later = await now();
  if (later.top !== card.top) {
    wrong.push(`the chat moved by itself: ${card.top} to ${later.top}`);
  }
  await page.evaluate(() => {
    window.pushEvent({
      type: "gateCardAnswered",
      cardId: "card1",
      answer: "keepWorking",
    });
  });
  const none = await to("end");
  if (none.line !== null || Math.abs(none.spare - end.spare) > 1) {
    wrong.push(`spare room: ${end.spare} while waiting, ${none.spare} after`);
  }
  return wrong;
}

// UI-1 NC2 (U1-44), NC4 (U1-46): the new chat's text is centred in its pane, and nothing overlaps or leaves the window.
function newChat({ centred }) {
  const wrong = [];
  const rect = (s) => document.querySelector(s).getBoundingClientRect();
  const pane = rect(".rows");
  const parts = [...document.querySelector(".new-chat-text").children].map(
    (el) => el.getBoundingClientRect(),
  );
  const text = {
    left: Math.min(...parts.map((r) => r.left)),
    right: Math.max(...parts.map((r) => r.right)),
    top: Math.max(pane.top, Math.min(...parts.map((r) => r.top))),
    bottom: Math.min(pane.bottom, Math.max(...parts.map((r) => r.bottom))),
  };
  for (const s of [
    ".setup-card",
    ".setup-card .primary",
    ".setup-card .ghost",
    ".composer-box",
    ".composer .send",
  ]) {
    const r = rect(s);
    if (
      r.top < 0 ||
      r.left < 0 ||
      r.right > window.innerWidth ||
      r.bottom > window.innerHeight
    ) {
      wrong.push(`${s} is outside the window`);
    }
    if (text.bottom > text.top && text.bottom > r.top && text.top < r.bottom) {
      wrong.push(`the text overlaps ${s}`);
    }
  }
  const view = document.documentElement;
  if (view.scrollHeight > view.clientHeight) {
    wrong.push("the page scrolls");
  }
  if (centred) {
    const under = getComputedStyle(
      document.querySelector(".new-chat-text p"),
    ).marginBottom;
    const spare = (rect(".rows-spare").height + parseFloat(under)) / 2 + 1;
    const dx = (text.left + text.right - pane.left - pane.right) / 2;
    const dy = (text.top + text.bottom - pane.top - pane.bottom) / 2;
    if (Math.abs(dx) > 10 || Math.abs(dy) > spare) {
      wrong.push(`text is off centre by ${dx}, ${dy}`);
    }
    if (parts.some((r) => r.height === 0 || r.bottom > pane.bottom)) {
      wrong.push("the text is cut");
    }
  }
  return wrong;
}

// UI-1 NC3 (U1-45): the setup card's edge, on top of its place in the column.
function setupEdge() {
  const style = getComputedStyle(document.querySelector(".setup-card"));
  const want = window.tokenColour("--border");
  return ["top", "right", "bottom", "left"].flatMap((side) =>
    style.getPropertyValue(`border-${side}-color`) === want &&
    parseFloat(style.getPropertyValue(`border-${side}-width`)) >= 1
      ? []
      : [`border-${side} isn't --border`],
  );
}

// UI-3 NL6: nothing scrolls sideways, and each of `parts` keeps inside the page's column with its own text inside it.
function insideColumn({ column, parts }) {
  const wrong = [];
  const view = document.documentElement;
  for (const el of [view, document.body, document.querySelector(".main")]) {
    if (el.scrollWidth > el.clientWidth) {
      wrong.push(
        `${el.tagName} scrolls: ${el.scrollWidth} > ${el.clientWidth}`,
      );
    }
  }
  for (const el of document.querySelectorAll("button, input, textarea")) {
    const box = el.getBoundingClientRect();
    if (box.width > 0 && (box.left < 0 || box.right > view.clientWidth)) {
      wrong.push(`${el.tagName} ${box.left} to ${box.right} leaves the window`);
    }
  }
  const col = document.querySelector(column).getBoundingClientRect();
  for (const part of parts) {
    const all = [...document.querySelectorAll(part)];
    if (all.length === 0) {
      wrong.push(`${part} is not on the page`);
    }
    for (const el of all) {
      const box = el.getBoundingClientRect();
      if (box.left < col.left - 1 || box.right > col.right + 1) {
        wrong.push(`${part} ${box.left} to ${box.right} leaves the column`);
      }
      if (el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 1) {
        wrong.push(`${part} cuts its text: ${el.scrollWidth}`);
      }
    }
  }
  return wrong;
}

// UI-3 SP1 (U3-11): each radio group is one tab stop entered at the chosen one, arrows choose, Space flips a tick, and the ring is whole.
async function byKey(page) {
  const wrong = [];
  const focused = () =>
    page.evaluate(() => {
      const el = document.activeElement;
      if (
        !el.matches('.main input[type="radio"], .main input[type="checkbox"]')
      ) {
        return el === document.body ? null : {};
      }
      const { outlineStyle, outlineWidth, outlineOffset } =
        getComputedStyle(el);
      const room = parseFloat(outlineWidth) + parseFloat(outlineOffset);
      const box = el.getBoundingClientRect();
      let whole = outlineStyle !== "none" && parseFloat(outlineWidth) >= 2;
      for (let up = el.parentElement; up !== null; up = up.parentElement) {
        const edge = up.getBoundingClientRect();
        whole &&=
          getComputedStyle(up).overflow === "visible" ||
          (box.left - room >= edge.left &&
            box.right + room <= edge.right &&
            box.top - room >= edge.top &&
            box.bottom + room <= edge.bottom);
      }
      const like = [
        ...document.querySelectorAll(`.main input[type="${el.type}"]`),
      ];
      const group = like.filter(
        (o) => el.type === "radio" && o.name === el.name,
      );
      return {
        id: `${el.type} ${el.name} ${like.indexOf(el)}`,
        group: el.type === "radio" ? el.name : undefined,
        others: group.filter((o) => !o.disabled).length,
        on: el.checked,
        whole,
      };
    });
  const seen = new Set();
  const groups = new Set();
  let ticks = 0;
  await page.locator(".main h1").first().focus();
  for (let i = 0; i < 200; i++) {
    await page.keyboard.press("Tab");
    const at = await focused();
    if (at === null || seen.has(at.id)) {
      break;
    }
    if (at.id === undefined) {
      continue;
    }
    seen.add(at.id);
    if (!at.whole) {
      wrong.push(`${at.id}: the focus ring is cut or missing`);
    }
    if (at.group === undefined) {
      ticks++;
      const flips = [];
      for (let press = 0; press < 2; press++) {
        await page.keyboard.press("Space");
        flips.push((await focused()).on);
      }
      if (flips.join() !== `${!at.on},${at.on}`) {
        wrong.push(`${at.id} went ${at.on} to ${flips.join()}`);
      }
      continue;
    }
    if (groups.has(at.group) || !at.on) {
      wrong.push(`${at.id} is a second stop or isn't the chosen one`);
    }
    groups.add(at.group);
    if (at.others > 1) {
      await page.keyboard.press("ArrowDown");
      const down = await focused();
      await page.keyboard.press("ArrowUp");
      const up = await focused();
      if (down.id === at.id || !down.on || !down.whole || up.id !== at.id) {
        wrong.push(`${at.id}: Down gave ${down.id}, Up gave ${up.id}`);
      }
    }
  }
  if (ticks === 0 && groups.size === 0) {
    wrong.push("no radio or tick was reached");
  }
  return wrong;
}

// UI-3 SP1 (U3-12): the longest texts a field can hold; the app's own labels and helps are lengthened on the page.
async function longestField(page) {
  const names = page.getByLabel("Name", { exact: true });
  await page
    .getByLabel("Command", { exact: true })
    .first()
    .fill(`${"\u202E".repeat(25)}${"x".repeat(3975)}`);
  await names.first().fill("");
  await page.getByLabel("Completion criteria").fill("w".repeat(1001));
  await page.waitForTimeout(100);
  return page.evaluate(() => {
    const wrong = [];
    const long = (n) => "word ".repeat(n / 5).trim();
    for (const [part, text] of [
      [".field-label", long(80)],
      [".field-error", long(200)],
      [".field .help:not(.count)", long(200)],
    ]) {
      const all = document.querySelectorAll(part);
      if (all.length === 0) {
        wrong.push(`${part} is not on the page`);
      }
      for (const el of all) {
        el.textContent = text;
      }
    }
    if (document.querySelector(".field .count") === null) {
      wrong.push("no count is on the page");
    }
    for (const label of document.querySelectorAll(
      ".choice-options label, .tick",
    )) {
      const words = document.createElement("span");
      words.textContent = long(200);
      label.append(words);
      const box = label.querySelector("input").getBoundingClientRect();
      const range = document.createRange();
      range.selectNodeContents(words);
      const lines = range.getClientRects();
      const first = lines[0];
      const off = (first.top + first.bottom - box.top - box.bottom) / 2;
      if (lines.length < 2 || Math.abs(off) > first.height / 4) {
        wrong.push(`a box is ${off} from the first of ${lines.length} lines`);
      }
    }
    for (const field of document.querySelectorAll(".field")) {
      const kids = [...field.children].map((el) => el.getBoundingClientRect());
      for (const [i, box] of kids.entries()) {
        if (i > 0 && box.top < kids[i - 1].bottom - 0.5) {
          wrong.push(
            `part ${i} of a field starts at ${box.top}, over the last`,
          );
        }
      }
    }
    return wrong;
  });
}

// UI-3 SP4 (U3-13): under forced colours every field and button has an edge, a link its underline, and off differs from on. A chat's folds, its + and the composer's text had no edge before UI-3 either.
function systemEdges({ off }) {
  const wrong = [];
  const probe = document.createElement("i");
  probe.style.cssText = "forced-color-adjust: none; color: Canvas";
  document.body.append(probe);
  const ground = getComputedStyle(probe).color;
  probe.remove();
  const looks = { on: new Set(), off: new Set() };
  for (const el of document.querySelectorAll(
    '.main button, dialog[open] button, .main textarea, .main .dream-lined, .main input[type="number"]',
  )) {
    if (
      el.matches(
        ".rows .fold, .new-here, .composer-text, .dream-lined > textarea",
      )
    ) {
      continue;
    }
    const style = getComputedStyle(el);
    const name = `${el.tagName} ${el.className} ${el.textContent.slice(0, 20)}`;
    if (el.classList.contains("link")) {
      if (style.textDecorationLine !== "underline") {
        wrong.push(`${name} has no underline`);
      }
      continue;
    }
    for (const side of ["Top", "Right", "Bottom", "Left"]) {
      const colour = style[`border${side}Color`];
      const width = parseFloat(style[`border${side}Width`]);
      if (width < 1 || colour === ground || /^rgba.*, 0\)$/.test(colour)) {
        wrong.push(`${name} ${side}: ${width} ${colour}`);
      }
    }
    if (el.tagName === "BUTTON") {
      const isOff = el.disabled || el.getAttribute("aria-disabled") === "true";
      looks[isOff ? "off" : "on"].add(style.color);
    }
  }
  if (looks.on.size === 0 || looks.off.size > 0 !== off) {
    wrong.push(`${looks.on.size} looks on, ${looks.off.size} off`);
  }
  for (const colour of looks.off) {
    if (looks.on.has(colour)) {
      wrong.push(`off and on are both ${colour}`);
    }
  }
  for (const el of document.querySelectorAll(
    '.main input[type="radio"], .main input[type="checkbox"]',
  )) {
    const { appearance, opacity } = getComputedStyle(el);
    if (appearance === "none" || opacity === "0") {
      wrong.push(`${el.type} isn't drawn by the system`);
    }
  }
  return wrong;
}

// UI-3 SP1 (U3-14): entries with 200 characters and no space wrap, and the buttons of two entries never touch.
function longEntries({ entry, text }) {
  const wrong = [];
  const entries = [...document.querySelectorAll(entry)];
  if (entries.length < 2) {
    wrong.push(`${entries.length} of ${entry}`);
  }
  for (const el of entries) {
    const code = el.querySelector(text);
    if (code?.tagName === "TEXTAREA") {
      continue;
    }
    code.textContent = "x".repeat(200);
  }
  const boxes = entries.map((el) =>
    [...el.querySelectorAll("button")].map((b) => b.getBoundingClientRect()),
  );
  for (const [i, el] of entries.entries()) {
    const words = el.querySelector(text).getBoundingClientRect();
    if (boxes[i].length === 0) {
      wrong.push(`entry ${i} has no button`);
    }
    for (const b of boxes[i]) {
      if (
        b.left < words.right &&
        words.left < b.right &&
        b.top < words.bottom &&
        words.top < b.bottom
      ) {
        wrong.push(`a button of entry ${i} covers its text`);
      }
      if (boxes[i + 1]?.some((n) => n.top <= b.bottom && n.left < b.right)) {
        wrong.push(`buttons of entries ${i} and ${i + 1} touch`);
      }
    }
  }
  return wrong;
}

// UI-3 SP3 (U3-15): one look for each heading level on settings and the form, each smaller than the one above.
async function headingLooks(page, { rootFont }) {
  const wrong = [];
  const looks = new Map();
  for (const s of ["settings", "settings-held", "form"]) {
    await page.goto(page.url().replace(/s=.*/, `s=${s}`));
    await page.locator(".main h3").first().waitFor();
    const found = await page.evaluate((size) => {
      document.documentElement.style.fontSize = size;
      return [...document.querySelectorAll(".main :is(h1, h2, h3, h4)")].map(
        (h) => {
          const { fontSize, fontWeight, lineHeight } = getComputedStyle(h);
          return [h.tagName, `${fontSize} ${fontWeight} ${lineHeight}`];
        },
      );
    }, rootFont);
    for (const [level, look] of found) {
      looks.set(level, looks.get(level) ?? look);
      if (looks.get(level) !== look) {
        wrong.push(`${level} on ${s} is ${look}, not ${looks.get(level)}`);
      }
    }
  }
  const sizes = [...looks]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([, look]) => parseFloat(look));
  if (sizes.length !== 3 || sizes[0] <= sizes[1] || sizes[1] <= sizes[2]) {
    wrong.push(`sizes ${sizes.join(", ")}`);
  }
  return wrong;
}

const pressed = (page, name, at = 0) =>
  page.locator(".main").getByRole("button", { name, exact: true }).nth(at);

// UI-3 SP2 (U3-20): each card's edge says how much it weighs; under forced colours each has one.
const WEIGHTS = [
  ["setup", ".setup-card", "--border"],
  ["gate-card", "[data-card]", "--border-field"],
  ["review", ".review-card", "--border-field"],
  ["settings-held", ".held-config", "--border-field"],
  ["table", '[role="alertdialog"]', "--border-field", "Discard"],
  ["settings", '[role="alertdialog"]', "--border-field", "Remove"],
  ["form", '[role="alertdialog"]', "--border-field", "Skip"],
  ["settings-unreadable", ".held-config", "--danger"],
];

async function cardWeights(page, { forced }) {
  const wrong = [];
  for (const [s, card, token, open] of WEIGHTS) {
    wrong.push(
      ...(await eachState(page, [s], async () => {
        if (s === "form") {
          await page
            .locator('.main .entry input[type="checkbox"]')
            .first()
            .click();
        }
        if (open === "Remove") {
          await page.locator(".main tbody button").first().click();
        } else if (open !== undefined) {
          await pressed(page, open).click();
        }
        await page.waitForTimeout(150);
        return page
          .locator(card)
          .first()
          .evaluate(
            (el, [want, system]) => {
              const bad = [];
              const css = getComputedStyle(el);
              const ground = getComputedStyle(document.body).backgroundColor;
              for (const side of ["Top", "Right", "Bottom", "Left"]) {
                const colour = css[`border${side}Color`];
                const right = system
                  ? colour !== ground
                  : colour === window.tokenColour(want);
                if (!right || parseFloat(css[`border${side}Width`]) < 1) {
                  bad.push(`${side} edge is ${colour}, not ${want}`);
                }
              }
              return bad;
            },
            [token, forced],
          );
      })),
    );
  }
  return wrong;
}

// UI-3 SP2, N2 (U3-22): no computed colour on the page is the accent, but on the live permission card.
function accents(card = false) {
  const mine = ["--accent", "--accent-fill"].map(window.tokenColour);
  const found = [];
  for (const el of document.querySelectorAll("body, body *")) {
    if ((el.closest("[data-ask-live]") !== null) !== card) {
      continue;
    }
    for (const pseudo of [null, "::before", "::after"]) {
      const css = getComputedStyle(el, pseudo);
      if (pseudo !== null && css.content === "none") {
        continue;
      }
      const drawn = [
        css.color,
        css.backgroundColor,
        css.accentColor,
        css.fill,
        css.stroke,
        ...(css.outlineStyle === "none" ? [] : [css.outlineColor]),
        ...["Top", "Right", "Bottom", "Left"]
          .filter((side) => parseFloat(css[`border${side}Width`]) > 0)
          .map((side) => css[`border${side}Color`]),
      ];
      if (drawn.some((c) => mine.includes(c))) {
        found.push(
          `${el.tagName}.${el.className}${pseudo ?? ""} is the accent`,
        );
      }
    }
  }
  return [...new Set(found)];
}

const EVERY = [
  "chat shell running stopped notices many-notices empty key died connect-error",
  "delete project-question auto-notice deleted init held installing installed",
  "setup setup-waiting onboarding onboarding-limit draft form form-again",
  "settings settings-auto settings-held settings-unreadable",
  "gate gate-judge gate-card gate-strip check-ask scroll table",
  "review review-inspect review-open review-whole review-failed review-folded",
].map((line) => line.split(" "));

// Hovers, focuses and holds down each button in turn; what it does is not the point, so the press ends elsewhere.
async function eachButton(page) {
  const wrong = [];
  const buttons = page.locator("button:enabled");
  const count = await buttons.count();
  for (let i = 0; i < count; i++) {
    const button = buttons.nth(i);
    if (
      !(await button.isVisible()) ||
      (await button.evaluate((el) => el.closest("[data-ask-live]") !== null))
    ) {
      continue;
    }
    await button.scrollIntoViewIfNeeded();
    const box = await button.boundingBox();
    if (box === null) {
      continue;
    }
    await button.evaluate((el) => {
      el.focus();
    });
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    wrong.push(...(await page.evaluate(accents)));
    await page.mouse.move(0, 0);
    await page.mouse.up();
  }
  return count === 0 ? ["no button"] : [...new Set(wrong)];
}

const noAccentIn = (states) => (page) =>
  eachState(page, states, () => page.evaluate(accents));

const noAccentOn = (states) => (page) =>
  eachState(page, states, () => eachButton(page));

// The card makes the accent while it asks, and nothing does once it is answered or withdrawn.
async function accentGoes(page) {
  const wrong = [];
  for (const event of [
    { type: "permissionAnswered", askId: "a1", answer: "allowOnce" },
    { type: "permissionCancelled", askId: "a1" },
  ]) {
    wrong.push(
      ...(await eachState(page, ["chat"], async () => {
        const live = page.locator("[data-ask-live]");
        const before = await live.count();
        const drawn = await page.evaluate(accents, true);
        await page.evaluate((e) => window.pushEvent(e), event);
        await page.waitForTimeout(300);
        const after = await live.count();
        return [
          ...(before === 1 && after === 0
            ? []
            : [`${before} cards before, ${after} after ${event.type}`]),
          ...(drawn.length > 1 ? [] : ["the live card has no accent"]),
          ...(await page.evaluate(accents)),
        ];
      })),
    );
  }
  return wrong;
}

// UI-3 SP3 (U3-24): svapna's headings on the cards have the section's size and weight or the group's, and no other.
async function cardHeadings(page, { rootFont }) {
  const read = (selector) =>
    page.evaluate((s) => {
      return [...document.querySelectorAll(s)]
        .filter((h) => h.closest(".md") === null)
        .map((h) => {
          const { fontSize, fontWeight } = getComputedStyle(h);
          return [
            `${h.tagName} ${h.textContent.slice(0, 30)}`,
            `${fontSize} ${fontWeight}`,
          ];
        });
    }, selector);
  const looks = [];
  const wrong = await eachState(
    page,
    ["settings"],
    async () => {
      looks.push(
        (await read(".main h2"))[0][1],
        (await read(".main h3"))[0][1],
      );
      return [];
    },
    rootFont,
  );
  const cards = {
    "review-open": ".review-card",
    "gate-card": "[data-card]",
    setup: ".setup-card",
  };
  wrong.push(
    ...(await eachState(
      page,
      Object.keys(cards),
      async (s) => {
        const found = await read(
          `${cards[s]} :is(h1, h2, h3, h4, h5, .panel-title)`,
        );
        return found.length === 0
          ? ["no heading"]
          : found
              .filter(([, look]) => !looks.includes(look))
              .map(
                ([what, look]) =>
                  `${what} is ${look}, not ${looks.join(" or ")}`,
              );
      },
      rootFont,
    )),
  );
  return wrong;
}

// UI-3 NL6 (U3-26): the longest fold lines wrap or are cut with their whole text on hover, and the sign and the result stay in view.
async function longestFolds(page) {
  const wrong = [];
  const group = page.locator(".main button[aria-expanded]", {
    hasText: "Read 1 file",
  });
  const has = await group.count();
  if (has > 0) {
    await group.click();
    await page.waitForTimeout(200);
  }
  const line = page.locator(".main button[aria-expanded]", {
    hasText: has > 0 ? "pppp" : "nnnn",
  });
  if ((await line.count()) === 0) {
    return ["the long line is not on the page"];
  }
  await line.first().scrollIntoViewIfNeeded();
  await page.waitForTimeout(200);
  wrong.push(
    ...(await line.first().evaluate((el) => {
      const bad = [];
      const pane = document.querySelector(".rows").getBoundingClientRect();
      const range = document.createRange();
      range.selectNodeContents(el);
      const rects = [...range.getClientRects()].filter((r) => r.width > 0);
      if (
        rects.some((r) => r.left < pane.left - 1 || r.right > pane.right + 1)
      ) {
        bad.push("the line leaves the pane");
      }
      const cut = el.scrollWidth > el.clientWidth + 1 && el.clientWidth > 0;
      if (cut && el.title === "" && el.querySelector("[title]") === null) {
        bad.push("the line is cut and has no tooltip");
      }
      if (rects[0].left < pane.left || rects[0].width === 0) {
        bad.push("the sign is out of view");
      }
      return bad;
    })),
  );
  return wrong;
}

// UI-3 SP1, NL6 (U3-27): every button of a full card can be scrolled into view, is whole and is on top there.
async function cardButtonsSeen(page, card) {
  const wrong = [];
  const root = page.locator(card).first();
  const buttons = root.locator("button");
  const count = await buttons.count();
  if (count === 0) {
    wrong.push(`${card} has no button`);
  }
  for (let i = 0; i < count; i++) {
    await buttons.nth(i).scrollIntoViewIfNeeded();
    await page.waitForTimeout(80);
    wrong.push(
      ...(await buttons.nth(i).evaluate((el) => {
        const name = el.textContent.slice(0, 30);
        const range = document.createRange();
        range.selectNodeContents(el);
        const box = el.getBoundingClientRect();
        const words = range.getBoundingClientRect();
        const bad = [];
        const { clientWidth, clientHeight } = document.documentElement;
        if (box.left < 0 || box.right > clientWidth) {
          bad.push(`${name} is ${box.left} to ${box.right}`);
        }
        if (
          box.height < clientHeight / 2 &&
          (box.top < 0 || box.bottom > clientHeight)
        ) {
          bad.push(`${name} is ${box.top} to ${box.bottom}`);
        }
        if (words.left < box.left - 1 || words.right > box.right + 1) {
          bad.push(`${name} cuts its words`);
        }
        const top = document.elementFromPoint(
          box.left + box.width / 2,
          box.top + Math.min(box.height, clientHeight) / 2,
        );
        if (top === null || !(el === top || el.contains(top))) {
          bad.push(`${name} is covered by ${top?.className}`);
        }
        return bad;
      })),
    );
  }
  return wrong;
}

const fullCard = (card, column) => async (page) => [
  ...(await cardButtonsSeen(page, card)),
  ...(await page.evaluate(insideColumn, { column, parts: [card] })),
];

// UI-3 SP1 (U3-31): many notices at once cover neither each other, the composer nor Stop, and each button can be reached.
async function manyNotices(page) {
  const wrong = await page.evaluate(() => {
    const bad = [];
    const boxes = [...document.querySelectorAll(".notice, .composer-box")].map(
      (el) => [
        `${el.className} ${el.textContent.slice(0, 20)}`,
        el.getBoundingClientRect(),
      ],
    );
    if (boxes.length < 5) {
      bad.push(`${boxes.length} notices and boxes`);
    }
    for (const [i, [a, p]] of boxes.entries()) {
      for (const [b, q] of boxes.slice(i + 1)) {
        if (
          p.left < q.right - 1 &&
          q.left < p.right - 1 &&
          p.top < q.bottom - 1 &&
          q.top < p.bottom - 1
        ) {
          bad.push(`${a} covers ${b}`);
        }
      }
    }
    return bad;
  });
  const stop = page.getByRole("button", { name: "Stop", exact: true });
  for (const button of [
    stop,
    ...(await page.locator(".notice button").all()),
  ]) {
    await button.scrollIntoViewIfNeeded();
    wrong.push(
      ...(await button.evaluate((el) => {
        const name = el.getAttribute("aria-label") ?? el.textContent;
        const b = el.getBoundingClientRect();
        const spots = [
          [0.5, 0.5],
          [0.15, 0.2],
          [0.85, 0.2],
          [0.15, 0.8],
          [0.85, 0.8],
        ].map(([x, y]) =>
          document.elementFromPoint(b.left + b.width * x, b.top + b.height * y),
        );
        const whole =
          b.width > 0 &&
          b.left >= 0 &&
          b.top >= 0 &&
          b.right <= window.innerWidth &&
          b.bottom <= window.innerHeight;
        return whole && spots.every((t) => t !== null && el.contains(t))
          ? []
          : [`${name} isn't seen at ${b.left}, ${b.top}`];
      })),
    );
  }
  return [
    ...wrong,
    ...(await page.evaluate(insideColumn, {
      column: "body",
      parts: [".notice"],
    })),
  ];
}

// UI-3 IC2 (U3-38): 16 px and a 1.5 px line at normal size, twice that at 200%, in the colour of the words beside it, never squeezed.
function iconLooks({ scale }) {
  const wrong = [];
  const icons = [...document.querySelectorAll("svg[data-icon]")].filter(
    (el) => el.getBoundingClientRect().width > 0,
  );
  if (icons.length < 5) {
    wrong.push(`${icons.length} icons`);
  }
  for (const el of icons) {
    const { width, height } = el.getBoundingClientRect();
    const css = getComputedStyle(el);
    const line = (parseFloat(css.strokeWidth) * width) / 24;
    const name = `${el.dataset.icon} in ${el.parentElement.className}`;
    if (Math.abs(width - 16 * scale) > 0.1 || Math.abs(height - width) > 0.1) {
      wrong.push(`${name} is ${width} by ${height}`);
    }
    if (Math.abs(line - 1.5 * scale) > 0.02) {
      wrong.push(`${name} has a line of ${line}`);
    }
    if (css.stroke !== getComputedStyle(el.parentElement).color) {
      wrong.push(`${name} is ${css.stroke}, not its words' colour`);
    }
  }
  return wrong;
}

const allIconLooks = (states, scale) => (page) =>
  eachState(
    page,
    states,
    async (s) => {
      const wrong = await page.evaluate(iconLooks, { scale });
      for (const button of await page.locator("button:has(svg)").all()) {
        if (s === "chat" && (await button.isVisible())) {
          await button.hover({ force: true });
          wrong.push(...(await page.evaluate(iconLooks, { scale })));
        }
      }
      await page.evaluate(() => window.setConnection("reconnecting"));
      await page.waitForTimeout(100);
      wrong.push(...(await page.evaluate(iconLooks, { scale })));
      return [...new Set(wrong)];
    },
    scale === 2 ? "28px" : undefined,
  );

// UI-3 IC2, IC4 (U3-40): a press on the drawing itself does what its button does, once.
async function iconPresses(page) {
  const wrong = [];
  const sent = asks(page);
  const fresh = async () => {
    await page.goto(page.url());
    await page.waitForTimeout(900);
  };
  const at = async (button) => {
    await button.scrollIntoViewIfNeeded();
    await button.hover({ force: true });
    const box = await button.locator("svg").first().boundingBox();
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await page.waitForTimeout(200);
  };
  const named = (name) =>
    page.getByRole("button", { name, exact: true }).first();
  const expect = (what, ok) => {
    if (!ok) {
      wrong.push(`not so: ${what}`);
    }
  };
  const menus = () => page.locator('[role="menu"]').count();
  await at(named("More for svapna"));
  expect("More opens the menu", (await menus()) === 1);
  await at(named("More for svapna"));
  expect("a second press closes it for good", (await menus()) === 0);
  await at(named("New chat in svapna"));
  expect("New chat asks once", sent("chat.create") === 1);
  await fresh();
  await at(named("Another chat in this folder"));
  expect("the header's + asks once more", sent("chat.create") === 2);
  await fresh();
  const notices = await page.locator(".notice").count();
  await at(named("Dismiss"));
  expect(
    "Dismiss takes one notice",
    (await page.locator(".notice").count()) === notices - 1,
  );
  const fold = page.locator(".rows .fold").first();
  await at(fold);
  expect("a fold opens", (await fold.getAttribute("aria-expanded")) === "true");
  await at(fold);
  expect("it closes", (await fold.getAttribute("aria-expanded")) === "false");
  const group = page
    .locator(".sidebar button[aria-expanded]:not([aria-haspopup])")
    .first();
  await at(group);
  expect(
    "a project closes",
    (await group.getAttribute("aria-expanded")) === "false",
  );
  await at(group);
  await at(named("Hide sidebar (Ctrl+B)"));
  expect("the sidebar hides", !(await page.locator(".sidebar").isVisible()));
  await at(named("Show sidebar (Ctrl+B)"));
  expect("the sidebar shows", await page.locator(".sidebar").isVisible());
  await at(named("Settings for svapna"));
  expect("the settings open", (await page.locator(".settings").count()) === 1);
  return wrong;
}

const NOTED = {
  type: "harnessNote",
  taskId: "t2",
  kind: "gateRetry",
  text: "Try again.",
};
const GATED = {
  type: "gateCard",
  taskId: "t2",
  cardId: "live2",
  failedRuns: 2,
  allowance: 2,
};
const REVIEWED = {
  type: "reviewCard",
  cardId: "live3",
  taskIds: ["t2"],
  headCommit: "9f3c2a1b7e",
  mode: "ask",
  level: "approve",
  reasons: [],
  tasks: [
    { taskId: "t2", level: "approve", summary: "Done.", agentReview: null },
  ],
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
const FINISHED = {
  type: "taskFinished",
  taskId: "t2",
  by: "agent",
  closedAs: "done",
  commit: "9f3c2a1b7e",
  filesChanged: 1,
  checks: "noneRan",
  flags: [],
};
const ANSWERED = {
  type: "permissionAnswered",
  askId: "live1",
  answer: "allowOnce",
};
const clicked = (selector, at) => (page) =>
  at === "last"
    ? page.locator(selector).last().click()
    : page.locator(selector).first().click();
const MODE = ".composer button.mode";
const STRIP = ".task-divider .fold";

// The acts of U3-42: a name, the state it starts from, how many moves it makes, and what it does.
const ACTS = [
  [
    "a chat's menu",
    "table",
    1,
    (page) =>
      page
        .getByRole("button", { name: "More for svapna", exact: true })
        .first()
        .click(),
  ],
  ["the mode menu", "table", 1, clicked(MODE)],
  ["a tool line", "table", 1, clicked(".rows .row.tool .fold", "last")],
  ["a strip", "gate-strip", 1, clicked(STRIP, "last")],
  ["a review section", "review-inspect", 1, clicked(".review-card .fold")],
  ["a permission card", "running", 1, (page) => pushed(page, ASKED)],
  ["a gate card", "running", 1, (page) => pushed(page, GATED)],
  ["a review card", "running", 1, (page) => pushed(page, FINISHED, REVIEWED)],
  ["a note", "running", 1, (page) => pushed(page, NOTED)],
  [
    "hiding the sidebar in a wide window",
    "table",
    0,
    (page) => page.keyboard.press("Control+b"),
  ],
  [
    "showing it again",
    "table",
    0,
    async (page) => {
      await page.keyboard.press("Control+b");
      await page.waitForTimeout(300);
      await page.keyboard.press("Control+b");
    },
  ],
];

const whatMoves = (reduced) => async (page) => {
  await watchMoves(page);
  const wrong = [];
  for (const [what, state, want, run] of ACTS) {
    wrong.push(
      ...(await eachState(page, [state], async () => {
        await page.evaluate((on) => {
          window.everyMove = on;
        }, reduced);
        return movesOf(page, what, reduced ? 0 : want, () => run(page));
      })),
    );
  }
  return wrong;
};

// Closing is instant (IC3): nothing moves, and the first frame after the close has no trace of it.
async function closesAtOnce(page) {
  await watchMoves(page);
  const wrong = [];
  const CLOSES = [
    ["table", '[role="menu"]', clicked(MODE), "Escape"],
    [
      "gate-strip",
      `${STRIP}[aria-expanded="true"]`,
      clicked(STRIP, "last"),
      "Enter",
    ],
    [
      "notices",
      ".notice .dismiss",
      (page) => page.locator(".notice .dismiss").first().focus(),
      "Enter",
    ],
    ["running", "[data-ask-live]", (page) => pushed(page, ASKED), null],
  ];
  for (const [state, what, open, key] of CLOSES) {
    wrong.push(
      ...(await eachState(page, [state], async () => {
        await open(page);
        await page.waitForTimeout(350);
        const shown = page.locator(what);
        const before = await shown.count();
        const moved = await movesOf(page, `closing ${what}`, 0, () =>
          key === null ? pushed(page, ANSWERED) : page.keyboard.press(key),
        );
        const after = await shown.count();
        return after === before - 1
          ? moved
          : [...moved, `${what}: ${before} before, ${after} after`];
      })),
    );
  }
  return wrong;
}

// UI-3 IC3, IC4 (U3-43): once a card and a note have faded in, nothing brings the fade back.
async function fadesOnce(page) {
  await watchMoves(page);
  const wrong = [];
  const scrollTo = (top) =>
    page.evaluate((y) => document.querySelector(".rows").scrollTo(0, y), top);
  const AGAIN = {
    "scrolled away and back": async () => {
      await scrollTo(0);
      await page.waitForTimeout(300);
      await scrollTo(1e7);
    },
    "another chat and back": async () => {
      await page.evaluate(() => window.openChat("c2"));
      await page.waitForTimeout(300);
      await page.evaluate(() => window.openChat("c1"));
    },
    "dropped and restored": async () => {
      await page.evaluate(() => window.setConnection("reconnecting"));
      await page.waitForTimeout(300);
      await page.evaluate(() => window.setConnection("connected"));
    },
    "fallen behind": () =>
      page.evaluate((e) => {
        window.missEvent(e);
        window.pushToApp("chat.subscriptionEnded", {
          chatId: "c1",
          reason: "slow",
        });
      }, NOTED),
    resized: async () => {
      const { width, height } = page.viewportSize();
      await page.setViewportSize({ width: 760, height });
      await page.waitForTimeout(300);
      await page.setViewportSize({ width, height });
    },
    "the next event": () =>
      pushed(page, {
        type: "retrying",
        attempt: 1,
        waitSeconds: 1,
        reason: "rateLimited",
      }),
    answered: () => pushed(page, ANSWERED),
  };
  for (const [what, run] of Object.entries(AGAIN)) {
    wrong.push(
      ...(await eachState(page, ["long-chat-live"], async () => {
        const first = await movesOf(page, "the arrival", 2, async () => {
          await pushed(page, NOTED);
          await page.waitForTimeout(200);
          await pushed(page, ASKED);
        });
        return [...first, ...(await movesOf(page, what, 0, run))];
      })),
    );
  }
  wrong.push(
    ...(await eachState(page, ["running"], () =>
      movesOf(page, "came while dropped", 0, async () => {
        await page.evaluate((e) => {
          window.setConnection("reconnecting");
          window.missEvent(e);
        }, ASKED);
        await page.waitForTimeout(200);
        await page.evaluate(() => window.setConnection("connected"));
        await page.locator("[data-ask-live]").waitFor({ timeout: 5000 });
      }),
    )),
  );
  return wrong;
}

// UI-3 IC3 (U3-44): a card that arrives out of sight, or in another chat, doesn't fade when it comes into view.
async function outOfSight(page) {
  await watchMoves(page);
  const card = page.locator("[data-card]");
  return [
    ...(await eachState(page, ["long-chat"], async () => {
      await page.evaluate(() => {
        const rows = document.querySelector(".rows");
        rows.scrollTo(0, rows.scrollHeight / 2);
      });
      await page.waitForTimeout(400);
      return movesOf(page, "scrolled to", 0, async () => {
        await pushed(page, GATED);
        await page.waitForTimeout(2000);
        for (let i = 0; i < 20 && (await card.count()) === 0; i++) {
          await page.evaluate(() =>
            document.querySelector(".rows").scrollTo(0, 1e7),
          );
          await page.waitForTimeout(100);
        }
        await card.waitFor({ timeout: 5000 });
      });
    })),
    ...(await eachState(page, ["table"], async () => {
      await page.evaluate(() => window.openChat("c2"));
      await page.waitForTimeout(300);
      return movesOf(page, "in another chat", 0, async () => {
        await page.evaluate((e) => window.missEvent(e), GATED);
        await page.waitForTimeout(500);
        await page.evaluate(() => window.openChat("c1"));
        await card.waitFor({ timeout: 5000 });
      });
    })),
  ];
}

// UI-3 IC3 (U3-45): a second batch 30 ms later neither restarts nor cuts the card's fade.
async function twoAtOnce(page) {
  await watchMoves(page);
  const wrong = await movesOf(page, "the review card", 1, () =>
    page.evaluate(
      ([first, second]) => {
        window.pushEvent(...first);
        window.setTimeout(() => {
          window.pushEvent(second);
        }, 30);
      },
      [
        [FINISHED, REVIEWED],
        { type: "taskState", taskId: "t2", state: "finished" },
      ],
    ),
  );
  const seen = await page.locator(".review-card").evaluate((el) => {
    let least = 1;
    for (let up = el; up !== null; up = up.parentElement) {
      least = Math.min(least, Number(getComputedStyle(up).opacity));
    }
    return least;
  });
  return seen === 1 ? wrong : [...wrong, `the card ends at ${seen}`];
}

const say = (what, list) => list.map((w) => `${what}: ${w}`);
const textSize = async (page, px) => {
  await page.evaluate((size) => {
    document.documentElement.style.fontSize = size;
  }, `${px}px`);
  await page.waitForTimeout(250);
};
const resize = async (page, width, height) => {
  await page.setViewportSize({ width, height });
  await page.waitForTimeout(200);
};
const goTo = async (page, s, px) => {
  await page.goto(page.url().replace(/s=.*/, `s=${s}`));
  await page.waitForTimeout(900);
  if (px !== undefined) {
    await textSize(page, px);
  }
};
const slideOver = async (page) => {
  await page.keyboard.press("Control+b");
  await page.waitForTimeout(350);
};
const sideNow = (page) =>
  page.evaluate(() => {
    const bar = document.querySelector(".sidebar");
    const main = document.querySelector(".main");
    return bar === null
      ? main.inert
        ? "gone, page off"
        : "hidden"
      : main.inert
        ? "over"
        : main.getBoundingClientRect().left >=
            bar.getBoundingClientRect().right - 1
          ? "beside"
          : "over, page on";
  });
const isSide = async (page, what, want) => {
  const got = await sideNow(page);
  return got === want ? [] : [`${what}: the sidebar is ${got}, not ${want}`];
};
const focusIn = (page, selector) =>
  page.evaluate((s) => document.activeElement?.closest(s) != null, selector);

// NL1 (U3-51 to U3-54): the limit from both sides, larger text with no resize, a hidden sidebar still counted, and its width.
async function narrowLimit(page) {
  const wrong = [];
  const add = async (what, want) =>
    wrong.push(...(await isSide(page, what, want)));
  for (const [px, limit, others] of [
    [14, 820, [720]],
    [21, 1230, []],
    [28, 1640, [1440, 1000]],
  ]) {
    for (const [w, want] of [
      [limit, "beside"],
      [limit - 1, "hidden"],
      [limit, "beside"],
      ...others.map((o) => [o, "hidden"]),
    ]) {
      await resize(page, w, 700);
      await textSize(page, px);
      await add(`${w} at ${px}`, want);
    }
    for (const [w, want] of [
      [limit, "beside"],
      [limit - 1, "hidden"],
    ]) {
      await resize(page, w, 700);
      await page.addInitScript((size) => {
        document.documentElement?.style.setProperty("font-size", size);
      }, `${px}px`);
      await page.reload();
      await page.waitForTimeout(700);
      await textSize(page, px);
      await add(`loaded at ${w} at ${px}`, want);
    }
  }
  await resize(page, 1000, 700);
  await textSize(page, 14);
  await add("1000 at 100%", "beside");
  await textSize(page, 28);
  await add("the text doubled", "hidden");
  wrong.push(...(await page.evaluate(() => window.fits())));
  await textSize(page, 14);
  await add("and back", "beside");
  await page.keyboard.press("Control+b");
  await resize(page, 800, 700);
  await add("hidden, then 800", "hidden");
  const wide = () =>
    page.locator(".main").evaluate((el) => el.getBoundingClientRect().width);
  const before = await wide();
  await slideOver(page);
  await add("Ctrl+B at 800", "over");
  if ((await wide()) !== before) {
    wrong.push("the page changed its width under the sidebar");
  }
  await page.keyboard.press("Escape");
  for (const [px, want] of [
    [14, 260],
    [28, 520],
    [42, 672],
  ]) {
    await resize(page, 720, 480);
    await textSize(page, px);
    await slideOver(page);
    const [width, out] = await page.evaluate(() => {
      const bar = document.querySelector(".sidebar");
      const right = bar.getBoundingClientRect().right;
      return [
        bar.getBoundingClientRect().width,
        [...bar.querySelectorAll("button, .state, .chat-title")]
          .filter((el) => el.getBoundingClientRect().right > right + 0.5)
          .map((el) => el.textContent.slice(0, 20)),
      ];
    });
    if (Math.abs(width - want) > 1) {
      wrong.push(`at ${px} it is ${width} wide, not ${want}`);
    }
    if (out.length > 0) {
      wrong.push(`at ${px} outside it: ${out.join()}`);
    }
    await page.mouse.click(720 - 24, 240);
    await page.waitForTimeout(150);
    await add(`a click beside it at ${px}`, "hidden");
  }
  return wrong;
}

// NL2, IC4 (U3-55): loaded narrow, the sidebar is in no frame and nothing moves.
async function startsHidden(page) {
  await page.addInitScript(() => {
    window.drawn = 0;
    const frame = () => {
      window.drawn +=
        document.querySelector(".sidebar, .under-sidebar") === null ? 0 : 1;
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
  });
  await watchMoves(page);
  return eachState(page, ["table", "settings", "empty"], () =>
    page.evaluate(() => [
      ...(window.drawn === 0 ? [] : [`drawn in ${window.drawn} frames`]),
      ...window.takeMoves().map((m) => `${m.el} moves`),
      ...window.seen(
        window.byName("Show sidebar (Ctrl+B)"),
        "Show sidebar (Ctrl+B)",
      ),
    ]),
  );
}

// NL2a (U3-105): a real double click on the waiting chat's row, with Allow once under it, allows nothing.
async function rowOverAllow(page, sent) {
  const wrong = [];
  const what = "a row over Allow once";
  const { width, height } = page.viewportSize();
  await resize(page, 600, 300);
  await goTo(page, "chat");
  await slideOver(page);
  const rowAt = await page.evaluate(() => {
    const row = document
      .querySelector(".sidebar .chat-row .state.waiting")
      ?.closest(".chat-row");
    row?.scrollIntoView({ block: "nearest" });
    const r = row?.getBoundingClientRect();
    return r ? r.top + r.height / 2 : 0;
  });
  await page.keyboard.press("Escape");
  await page.waitForTimeout(250);
  const at = await page.evaluate((y) => {
    const allow = window.byName("Allow once Y");
    const middle = () => {
      const r = allow.getBoundingClientRect();
      return [r.left + r.width / 2, r.top + r.height / 2];
    };
    document.querySelector(".rows").scrollTop += middle()[1] - y;
    return middle();
  }, rowAt);
  await page.waitForTimeout(250);
  const under = () =>
    page.evaluate(
      ([x, y]) =>
        document.elementFromPoint(x, y)?.closest("button") ===
        window.byName("Allow once Y"),
      at,
    );
  const before = await under();
  await slideOver(page);
  const onRow = await page.evaluate(
    ([x, y]) =>
      document
        .elementFromPoint(x, y)
        ?.closest(".sidebar .chat-row")
        ?.querySelector(".state.waiting") != null,
    at,
  );
  if (before && onRow) {
    const calls = sent("permission.answer");
    await page.mouse.click(...at, { clickCount: 2, delay: 40 });
    await page.waitForTimeout(600);
    wrong.push(...(await isSide(page, `${what}, double click`, "hidden")));
    if (sent("permission.answer") !== calls) {
      wrong.push(`${what}, double click: permission.answer was sent`);
    } else if (!(await under())) {
      wrong.push(`${what}: it moved from under the row`);
    } else {
      await page.mouse.click(...at);
      await page.waitForTimeout(250);
      const more = sent("permission.answer") - calls;
      if (more !== 1) {
        wrong.push(`${what}: a separate click sent ${more}`);
      }
    }
  } else {
    wrong.push(`${what}: no overlap, button ${before}, row ${onRow}`);
  }
  await resize(page, width, height);
  return wrong;
}

// NL2a (U3-107): a real double click on Show sidebar leaves it open, and the sidebar's Memory button, on that spot now, isn't pressed.
async function opensOnce(page, sent) {
  const wrong = [];
  const what = "Show sidebar, double click";
  await goTo(page, "table");
  const box = await page
    .getByRole("button", { name: "Show sidebar (Ctrl+B)" })
    .boundingBox();
  const at = [box.x + box.width / 2, box.y + box.height / 2];
  const top = () =>
    page.evaluate(([x, y]) => {
      const el = document.elementFromPoint(x, y)?.closest("button");
      return el?.getAttribute("aria-label") ?? el?.className;
    }, at);
  const heading = () =>
    page.evaluate(() => document.querySelector(".main h1")?.textContent);
  const closed = await top();
  await slideOver(page);
  const open = await top();
  await page.keyboard.press("Escape");
  await page.waitForTimeout(150);
  if (closed !== "Show sidebar (Ctrl+B)" || !/memory-open/.test(open)) {
    return [`${what}: no overlap, "${closed}" and then "${open}"`];
  }
  const was = await heading();
  const calls = sent("memory.getStatus");
  await page.mouse.click(...at, { clickCount: 2, delay: 40 });
  await page.waitForTimeout(600);
  wrong.push(...(await isSide(page, what, "over")));
  if ((await heading()) !== was || sent("memory.getStatus") !== calls) {
    wrong.push(`${what}: Memory was opened`);
  }
  if (await focusIn(page, ".memory-open")) {
    wrong.push(`${what}: Memory has focus`);
  }
  if (wrong.length === 0) {
    await page.mouse.click(...at);
    await page.waitForTimeout(250);
    if ((await heading()) === was) {
      wrong.push(`${what}: a separate click didn't open Memory`);
    }
  }
  return wrong;
}

// NL2, NL2a (U3-56, 60, 61, 105, 107, Q24): it lies over an unmoved page, and the rest of a double click meets nothing.
async function liesOver(page) {
  const wrong = [];
  const sent = asks(page);
  const rects = () =>
    page.evaluate(() =>
      [".chat", ".rows", ".composer", ".row-slot"].map((s) => {
        const r = document.querySelector(s).getBoundingClientRect();
        return [r.left, r.top, r.width, r.height].map(Math.round).join(" ");
      }),
    );
  const before = (await rects()).join();
  for (const open of [
    () => slideOver(page),
    () => page.getByRole("button", { name: "Show sidebar (Ctrl+B)" }).click(),
  ]) {
    await open();
    await page.waitForTimeout(350);
    wrong.push(...(await isSide(page, "opened", "over")));
    wrong.push(
      ...(await page.evaluate(() => {
        const bad = window.seen(window.byName("Close"), "Close");
        const layer = document.querySelector(".under-sidebar");
        for (const [x, y] of [
          [window.innerWidth - 10, 10],
          [window.innerWidth - 10, window.innerHeight - 5],
        ]) {
          if (document.elementFromPoint(x, y) !== layer) {
            bad.push(`no layer at ${x}, ${y}`);
          }
        }
        return bad;
      })),
    );
    if ((await rects()).join() !== before) {
      wrong.push(`the page moved: ${await rects()}, was ${before}`);
    }
    await page.keyboard.press("Escape");
    await page.waitForTimeout(150);
    if ((await rects()).join() !== before) {
      wrong.push("the page moved after closing");
    }
  }
  await goTo(page, "many-chats");
  await slideOver(page);
  const top = () =>
    page.evaluate(() => document.querySelector(".rows").scrollTop);
  const was = await top();
  const box = await page.locator(".sidebar").boundingBox();
  await page.mouse.move(box.x + 100, box.y + 200);
  for (let i = 0; i < 40; i++) {
    await page.mouse.wheel(0, 400);
  }
  await page.waitForTimeout(200);
  if ((await top()) !== was) {
    wrong.push("scrolling the sidebar scrolled the chat");
  }
  await page.mouse.click(700, 240);
  // Each press lands where the page's own button lies once the sidebar is gone.
  for (const [state, name, method] of [
    ["chat", "Allow once Y", "permission.answer"],
    ["running", "Stop", "chat.cancel"],
    ["table", "Send", "chat.send"],
    ["table", "Show sidebar (Ctrl+B)", null],
  ]) {
    for (const twice of [false, true]) {
      await goTo(page, state);
      if (name === "Send") {
        await page.locator(".composer textarea").fill("hello");
      }
      if (name === "Allow once Y") {
        await page.evaluate(() => {
          window.byName("Allow once Y").scrollIntoView({ block: "center" });
        });
        await page.waitForTimeout(150);
      }
      const at = await page.evaluate((n) => {
        const el = window.byName(n);
        const pane = document.querySelector(".sidebar-probe");
        pane?.remove();
        const r = el.getBoundingClientRect();
        return [r.right - 4, r.top + r.height / 2];
      }, name);
      const spot = at[0] > 270 ? at : null;
      const calls = method === null ? 0 : sent(method);
      await slideOver(page);
      if (spot === null) {
        await page.evaluate(() => {
          const bar = document.querySelector(".sidebar");
          bar.style.width = "8px";
          bar.style.overflow = "hidden";
        });
      }
      const what = `${name}, ${twice ? "double" : "one"} click`;
      const top = await page.evaluate(
        ([x, y]) => document.elementFromPoint(x, y)?.className,
        at,
      );
      if (top !== "under-sidebar") {
        wrong.push(`${what}: "${top}" is on top, not the layer`);
        continue;
      }
      await page.mouse.click(...at, twice ? { clickCount: 2 } : {});
      await page.waitForTimeout(250);
      wrong.push(...(await isSide(page, what, "hidden")));
      if (method !== null && sent(method) !== calls) {
        wrong.push(`${what}: ${method} was sent`);
      }
      if (
        method !== null &&
        (await page.evaluate(
          (n) => document.activeElement === window.byName(n),
          name,
        ))
      ) {
        wrong.push(`${what}: the button has focus`);
      }
      if (method !== null && !twice) {
        await page.waitForTimeout(600);
        await page.mouse.click(...at);
        await page.waitForTimeout(250);
        if (sent(method) !== calls + 1) {
          wrong.push(`${what}: a separate click sent ${sent(method) - calls}`);
        }
      }
    }
  }
  wrong.push(...(await rowOverAllow(page, sent)));
  wrong.push(...(await opensOnce(page, sent)));
  return wrong;
}

// NL2, NL2a (U3-57 by key, 62, 63, 65): real keys: Enter and Space close, Tab stays inside, a held key reaches nothing.
async function sidebarKeys(page) {
  const wrong = [];
  const sent = asks(page);
  const add = async (what, want) =>
    wrong.push(...(await isSide(page, what, want)));
  for (const key of ["Enter", "Space"]) {
    await slideOver(page);
    await page.getByRole("button", { name: "Close", exact: true }).focus();
    await page.keyboard.press(key);
    await page.waitForTimeout(150);
    await add(`${key} on Close`, "hidden");
  }
  await slideOver(page);
  await page.locator('[data-chat="c2"] .chat-row').focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(300);
  await add("Enter on a row", "hidden");
  await page.evaluate(() => document.activeElement.blur());
  await page.keyboard.press("Tab");
  if (await focusIn(page, "body > :not(#root)")) {
    wrong.push("Tab leaves the page after closing");
  }
  // Esc with the dialog, the menu and then neither.
  await goTo(page, "running");
  await slideOver(page);
  const more = page
    .locator('[data-chat="c2"]')
    .getByRole("button", { name: /^More for/ });
  await more.focus();
  await more.press("Enter");
  await page.getByRole("menuitem", { name: "Delete chat" }).click();
  await page.waitForTimeout(150);
  await page.keyboard.press("Escape");
  await page.waitForTimeout(150);
  if ((await page.locator("dialog[open]").count()) > 0) {
    wrong.push("Esc left the dialog open");
  }
  await add("Esc on the dialog", "over");
  if (!(await focusIn(page, ".sidebar"))) {
    wrong.push("after the dialog, focus isn't in the sidebar");
  }
  await more.focus();
  await more.press("Enter");
  await page.waitForTimeout(150);
  await page.keyboard.down("Escape");
  for (let i = 0; i < 20; i++) {
    await page.keyboard.down("Escape");
    await page.waitForTimeout(20);
  }
  await page.keyboard.up("Escape");
  await add("Esc held on the menu", "over");
  if ((await page.locator('[role="menu"]').count()) > 0) {
    wrong.push("Esc left the menu open");
  }
  await page.keyboard.down("Escape");
  for (let i = 0; i < 20; i++) {
    await page.keyboard.down("Escape");
    await page.waitForTimeout(20);
  }
  await page.keyboard.up("Escape");
  await add("Esc held", "hidden");
  if (sent("chat.cancel") !== 0) {
    wrong.push("a held Esc stopped the answer");
  }
  for (const s of ["table", "many-chats"]) {
    for (const key of ["Tab", "Shift+Tab"]) {
      await goTo(page, s);
      await slideOver(page);
      const at = new Set();
      for (let i = 0; i < 100; i++) {
        await page.keyboard.press(key);
        if (!(await focusIn(page, ".sidebar"))) {
          wrong.push(`${s}: ${key} ${i + 1} left the sidebar`);
          break;
        }
        at.add(
          await page.evaluate(() =>
            [...document.querySelectorAll("button")].indexOf(
              document.activeElement,
            ),
          ),
        );
      }
      // The chats are one stop (b2 TB1).
      const stops = await page
        .locator('.sidebar button:enabled:not([tabindex="-1"])')
        .count();
      if (at.size < stops) {
        wrong.push(`${s}: ${key} met ${at.size} of ${stops}`);
      }
    }
    const reached = await page.evaluate(() => {
      const el = document.querySelector(".composer textarea");
      el.focus();
      return document.activeElement === el;
    });
    if (reached) {
      wrong.push(`${s}: a script's focus() reaches the composer`);
    }
    const cdp = await page.context().newCDPSession(page);
    const { nodes } = await cdp.send("Accessibility.getFullAXTree");
    if (
      nodes.some(
        (n) =>
          !n.ignored &&
          ["main", "contentinfo", "textbox"].includes(n.role?.value),
      )
    ) {
      wrong.push(`${s}: the page is in the accessibility tree`);
    }
  }
  if (sent("chat.setMode") !== 0) {
    wrong.push("Shift+Tab changed the mode");
  }
  // A held Enter closes the sidebar and reaches nothing under it.
  for (const from of ["Close", "row"]) {
    await goTo(page, "chat");
    if (from === "row") {
      await page.evaluate(() => window.openChat("c2"));
      await page.waitForTimeout(300);
    } else {
      await page.locator("[data-ask-live] button").first().focus();
    }
    await slideOver(page);
    await (
      from === "row"
        ? page.locator('[data-chat="c1"] .chat-row')
        : page.getByRole("button", { name: "Close", exact: true })
    ).focus();
    for (const key of ["Enter"]) {
      for (let i = 0; i < 60; i++) {
        await page.keyboard.down(key);
        await page.waitForTimeout(30);
      }
      await page.keyboard.up(key);
    }
    await add(`Enter held on ${from}`, "hidden");
    if (sent("permission.answer") !== 0) {
      wrong.push(`Enter held on ${from} answered the card`);
    }
  }
  return wrong;
}

// NL2, NL2a (U3-67, 68): a dialog comes up over it, works, and leaves it as it was; the live regions stay on.
async function dialogsOver(page) {
  const wrong = [];
  const cover = {
    "a project question": {
      start: (p) => p.evaluate(() => window.askProject()),
      close: "New project",
    },
    Delete: {
      start: async (p) => {
        await p
          .locator('[data-chat="c2"]')
          .getByRole("button", { name: /^More for/ })
          .click();
        await p.getByRole("menuitem", { name: "Delete chat" }).click();
      },
      close: "Cancel",
    },
  };
  for (const [what, { start, close }] of Object.entries(cover)) {
    await goTo(page, "table");
    await slideOver(page);
    await start(page);
    await page.waitForTimeout(300);
    wrong.push(
      ...say(
        what,
        await page.evaluate(() => {
          const dialog = document.querySelector("dialog[open]");
          if (dialog === null) {
            return ["no dialog"];
          }
          return [
            ...[...dialog.querySelectorAll("button")].flatMap((b) =>
              window.seen(b, b.textContent.slice(0, 20)),
            ),
            ...[...document.querySelectorAll("[aria-live]")]
              .filter((el) => el.closest("[inert], [aria-hidden=true]"))
              .map(() => "a live region is off"),
          ];
        }),
      ),
    );
    await page
      .locator("dialog[open]")
      .getByRole("button", { name: close })
      .click();
    await page.waitForTimeout(200);
    const side = await sideNow(page);
    const where = side === "over" ? ".sidebar" : ".main";
    if (!["over", "hidden"].includes(side) || !(await focusIn(page, where))) {
      wrong.push(`after ${what}: ${side}, and the focus isn't in ${where}`);
    }
  }
  return wrong;
}

// The top row's index and offset, and the room above and below, once two frames in a row change none of the first two.
const placeAtRest = (page) =>
  page.evaluate(
    () =>
      new Promise((done, fail) => {
        const pane = document.querySelector(".rows");
        const read = () => {
          const { top } = pane.getBoundingClientRect();
          const [index, box] = [...document.querySelectorAll(".row-slot")]
            .map((el) => [el.dataset.index, el.getBoundingClientRect()])
            .sort((a, b) => a[1].top - b[1].top)
            .find(([, r]) => r.bottom > top + 1);
          return {
            index,
            at: box.top - top,
            above: pane.scrollTop,
            below: pane.scrollHeight - pane.scrollTop - pane.clientHeight,
          };
        };
        const until = performance.now() + 5000;
        let last = read();
        let same = 0;
        const frame = () => {
          const now = read();
          same = now.index === last.index && now.at === last.at ? same + 1 : 0;
          last = now;
          if (same === 2) {
            done(now);
          } else if (performance.now() > until) {
            fail(new Error("the chat never came to rest"));
          } else {
            requestAnimationFrame(frame);
          }
        };
        requestAnimationFrame(frame);
      }),
  );

// NL3, N3 (U3-72): 40 crossings of the limit while an answer streams and things arrive lose, double and move nothing.
async function resizeWhileLive(page) {
  const wrong = [];
  for (const what of ["at the end", "near the end", "in the middle"]) {
    await goTo(page, "running");
    await page.locator(".composer textarea").fill("half a thought");
    await page.evaluate(() => {
      const el = document.querySelector(".composer textarea");
      el.focus();
      el.setSelectionRange(4, 4);
    });
    if (what !== "at the end") {
      await page.evaluate((near) => {
        const rows = document.querySelector(".rows");
        const most = rows.scrollHeight - rows.clientHeight;
        rows.scrollTop = near ? most - 41 : most / 2;
      }, what === "near the end");
      await page.waitForTimeout(200);
    }
    const first = await placeAtRest(page);
    const starts = {
      "at the end": first.below <= 32,
      "near the end": first.below > 32 && first.below < 60,
      "in the middle": Math.min(first.above, first.below) > 200,
    };
    if (!starts[what]) {
      wrong.push(`doesn't start ${what}: ${JSON.stringify(first)}`);
    }
    await page.evaluate((ask) => {
      window.pushEvent({
        type: "messageStarted",
        messageId: "live",
        role: "model",
      });
      let n = 0;
      const timer = setInterval(() => {
        window.pushEvent({
          type: "textDelta",
          messageId: "live",
          partIndex: 0,
          text: `p${n} `,
        });
        n++;
        if (n === 20) {
          window.pushToApp("chat.queueChanged", {
            chatId: "c1",
            pending: [
              {
                queueId: "z1",
                spans: [{ text: "one waiting message", origin: "typed" }],
              },
            ],
            returned: [],
          });
        }
        if (n === 30) {
          for (const state of ["running", "idle"]) {
            window.pushToApp("chat.stateChanged", {
              chatId: "c2",
              state,
              lastSeq: state === "idle" ? 902 : 901,
              pendingAsk: false,
            });
          }
        }
        if (n === 45) {
          window.setConnection("reconnecting");
        }
        if (n === 55) {
          window.setConnection("connected");
        }
        if (n === 100) {
          clearInterval(timer);
          window.pushEvent({
            type: "partEnd",
            messageId: "live",
            partIndex: 0,
          });
          window.pushEvent(ask);
          window.liveDone = true;
        }
      }, 20);
    }, ASKED);
    for (let i = 0; i < 20; i++) {
      await page.setViewportSize({ width: 760, height: 700 });
      await page.waitForTimeout(40);
      await page.setViewportSize({ width: 900, height: 700 });
      await page.waitForTimeout(40);
    }
    await page.waitForFunction(() => window.liveDone === true);
    await page.waitForTimeout(700);
    const last = await placeAtRest(page);
    const now = await page.evaluate(() => {
      const box = document.querySelector(".composer textarea");
      return {
        text: box.value,
        caret: box.selectionStart,
        focus: document.activeElement === box,
        queued: document.querySelectorAll(".queued li").length,
      };
    });
    wrong.push(...(await isSide(page, what, "beside")));
    if (now.text !== "half a thought" || now.caret !== 4 || !now.focus) {
      wrong.push(`${what}: the composer has ${JSON.stringify(now)}`);
    }
    if (now.queued !== 1) {
      wrong.push(`${what}: ${now.queued} waiting messages`);
    }
    const held =
      what === "at the end"
        ? last.below <= 32
        : last.index === first.index && Math.abs(last.at - first.at) <= 1;
    if (!held) {
      wrong.push(
        `${what}: moved from row ${first.index} at ${first.at} to row ${last.index} at ${last.at}, ${last.below} from the end`,
      );
    }
    await page.evaluate(() => {
      document.querySelector(".rows").scrollTop = 1e7;
    });
    await page.waitForTimeout(400);
    const got = await page.evaluate(() => ({
      cards: document.querySelectorAll("[data-ask-live]").length,
      pieces: (
        [...document.querySelectorAll(".row.model")]
          .map((el) => el.textContent)
          .find((t) => t.includes("p0 ")) ?? ""
      ).match(/p\d+/g),
      dot: document.querySelector('[data-chat="c2"] .finished-dot') !== null,
    }));
    const whole = Array.from({ length: 100 }, (_, i) => `p${i}`).join();
    if ((got.pieces ?? []).join() !== whole) {
      wrong.push(`${what}: the text has ${got.pieces?.length} pieces`);
    }
    if (got.cards !== 1 || !got.dot) {
      wrong.push(`${what}: ${got.cards} cards, dot ${got.dot}`);
    }
    const sent = asks(page);
    await page.evaluate(() => document.activeElement.blur());
    await page.keyboard.press("y");
    await page.waitForTimeout(150);
    if (sent("permission.answer") !== 1) {
      wrong.push(`${what}: y sent ${sent("permission.answer")}`);
    }
  }
  return wrong;
}

// O9 V5 (T-O9-135): an empty box is as tall as its diff, but for a scrollbar it never had; none swaps, none in view is empty, few are drawn.
async function diffHeights(page) {
  const wrong = [];
  const header = (name) =>
    `diff --git a/${name} b/${name}\nindex 1111111..2222222 100644\n--- a/${name}\n+++ b/${name}\n@@ -1,5 +1,5 @@\n`;
  const tall = "+one more line\n".repeat(300);
  const kinds = {
    headers: `${header("headers")} same\n-old\n+new\n same\n same\n`,
    "no-hunk":
      "diff --git a/run.sh b/run.sh\nold mode 100644\nnew mode 100755\n",
    "over-30": header("over-30") + tall,
    wide: `${header("wide")} same\n-old\n+${"wide ".repeat(80)}\n same\n same\n`,
    "wide-at-720": `${header("wide-at-720")} same\n+${"wide ".repeat(20)}\n`,
    "wide-over-30": `${header("wide-over-30")}+${"wide ".repeat(80)}\n${tall}`,
  };
  const names = Object.keys(kinds);
  // One added line each, a character longer every time: somewhere among them the scrollbar starts.
  const edges = {};
  for (let n = 78; n <= 92; n++) {
    edges[`edge-${n}`] = `${header("edge")}+${"x".repeat(n - 1)}\n`;
    edges[`edge-escaped-${n}`] =
      `${header("edge")}+${"x".repeat(n - 17)}\u200b\u200b\n`;
  }
  const texts = {};
  for (const name of ["start", ...names]) {
    if (name !== "start") {
      texts[name] = kinds[name];
    }
    for (const n of [1, 2, 3]) {
      texts[`after-${name}-${n}`] = header("filler") + tall;
    }
  }
  Object.assign(texts, edges);
  for (let n = 1; n <= 60; n++) {
    texts[`after-edges-${n}`] = n % 2 ? header("filler") + tall : kinds.headers;
  }
  await page.evaluate((all) => {
    window.diffTexts = all;
  }, texts);
  await pushed(page, FINISHED, {
    ...REVIEWED,
    level: "inspect",
    sections: [
      {
        ...REVIEWED.sections[0],
        paths: Object.keys(texts).map((path) => ({ path, status: "modified" })),
      },
    ],
  });
  await page.getByRole("button", { name: "Show the whole change" }).click();
  await page.waitForFunction(
    (n) =>
      document.querySelectorAll(".review-diff .ask-block").length === n &&
      document.querySelector(".review-patch") !== null,
    Object.keys(texts).length,
  );
  await page.evaluate(() => {
    const pane = document.querySelector(".rows");
    window.boxOf = (name) =>
      [...document.querySelectorAll(".review-card li")]
        .find((li) => li.querySelector("code")?.textContent === name)
        .querySelector(".review-diff > div");
    window.sizeOf = (name) => {
      const box = window.boxOf(name);
      const pre = box.querySelector("pre");
      return {
        drawn: pre.matches(".review-patch"),
        height: box.getBoundingClientRect().height,
        wide: pre.scrollWidth > pre.clientWidth,
        bar: pre.offsetHeight - pre.clientHeight - 2 * pre.clientTop,
      };
    };
    // Puts the diff's top `y` px below the view's top.
    window.scrollDiff = (name, y) => {
      const { top } = window.boxOf(name).getBoundingClientRect();
      pane.scrollTop += top - pane.getBoundingClientRect().top - y;
    };
    // How often the card's height or its drawn diffs change in 300 ms of nothing.
    window.changes = () =>
      new Promise((done) => {
        const card = document.querySelector(".review-card");
        const read = () =>
          `${card.getBoundingClientRect().height} ${[...card.querySelectorAll(".review-diff > div")].map((d) => d.querySelector(".review-patch") !== null)}`;
        const until = performance.now() + 300;
        let last = read();
        let n = 0;
        const frame = () => {
          const now = read();
          n += now === last ? 0 : 1;
          last = now;
          if (performance.now() > until) {
            done(n);
          } else {
            requestAnimationFrame(frame);
          }
        };
        requestAnimationFrame(frame);
      });
  });
  const sizeOnce = async (name, drawn) => {
    const size = () => page.evaluate((n) => window.sizeOf(n), name);
    for (let left = 20; left > 0 && (await size()).drawn !== drawn; left--) {
      await page.waitForTimeout(50);
    }
    const now = await size();
    if (now.drawn !== drawn) {
      wrong.push(`${name} is ${drawn ? "empty" : "drawn"}`);
    }
    return now;
  };
  // Twice, since a first drawing on the way may move the place by a scrollbar.
  const put = async (name, y) => {
    for (let n = 0; n < 2; n++) {
      await page.evaluate(([to, at]) => window.scrollDiff(to, at), [name, y]);
      await page.waitForTimeout(80);
    }
  };
  const still = async (name, y) => {
    await put(name, y);
    const n = await page.evaluate(() => window.changes());
    if (n > 0) {
      wrong.push(`${name} at ${y}: ${n} changes in 300 ms`);
    }
  };
  const viewHeight = () =>
    page.evaluate(() => document.querySelector(".rows").clientHeight);
  const same = (name, when, { height }, drawn, within = 1) => {
    if (Math.abs(height - drawn.height) > within) {
      wrong.push(`${name}: ${height} ${when}, ${drawn.height} drawn`);
    }
  };
  const view = await viewHeight();
  const above = 1200;
  await put("after-start-1", 0);
  const empty = {};
  for (const name of [...names, ...Object.keys(edges)]) {
    empty[name] = await sizeOnce(name, false);
  }
  const drawnAs = {};
  const draw = async (name) => {
    await put(name, 0);
    drawnAs[name] = await sizeOnce(name, true);
  };
  for (const name of names) {
    await still(name, 2 * view + 5);
    await sizeOnce(name, false);
    await still(name, 2 * view - 5);
    await sizeOnce(name, true);
    await draw(name);
  }
  for (const name of Object.keys(edges)) {
    await draw(name);
  }
  const { bar } = drawnAs.wide;
  if (!(bar > 0)) {
    wrong.push(`the wide diff's scrollbar is ${bar} high`);
  }
  for (const [name, drawn] of Object.entries(drawnAs)) {
    const exact = !drawn.wide || name.endsWith("over-30");
    same(name, "before", empty[name], drawn, exact ? 1 : bar);
  }
  // The last line with no scrollbar and the first with one.
  const turning = ["edge-", "edge-escaped-"].flatMap((kind) => {
    const all = Array.from({ length: 15 }, (_, i) => `${kind}${78 + i}`);
    const at = all.findIndex((name) => drawnAs[name].wide);
    if (at < 1) {
      wrong.push(`no scrollbar starts among ${kind}78 to 92`);
      return [];
    }
    return [all[at - 1], all[at]];
  });
  await put("after-start-1", 0);
  for (const name of [...names, ...Object.keys(edges)]) {
    same(name, "after", await sizeOnce(name, false), drawnAs[name]);
  }
  // Both sides of where it starts to be drawn, and its end just past one view above, where a box that watches its own end swaps.
  for (const name of [...names, ...turning]) {
    const { height } = drawnAs[name];
    await still(name, -view - height - 5);
    for (const [y, drawn] of [
      [-above - 5, false],
      [-above + 5, true],
      [2 * view + 5, false],
      [2 * view - 5, true],
    ]) {
      await still(name, y);
      await sizeOnce(name, drawn);
    }
  }
  // Its line needs a scrollbar at 720 and none at 1440; the width changes while it isn't drawn.
  const turns = [];
  for (const width of [1440, 720]) {
    await put("after-start-1", 0);
    await sizeOnce("wide-at-720", false);
    await resize(page, width, 480);
    await put("after-start-1", 0);
    const box = await sizeOnce("wide-at-720", false);
    await still("wide-at-720", 2 * (await viewHeight()) - 5);
    const drawn = await sizeOnce("wide-at-720", true);
    same("wide-at-720", `at ${width}`, box, drawn, bar);
    turns.push(drawn.height);
  }
  if (turns[0] === turns[1]) {
    wrong.push(`wide-at-720 is ${turns[0]} at both widths`);
  }
  // Jumps through the whole card, in this window and in a low one.
  for (const height of [480, 300]) {
    await resize(page, 720, height);
    const pane = await viewHeight();
    if (height === 300 && !(pane > 0 && pane < 200)) {
      wrong.push(`the low window's chat is ${pane} high`);
    }
    let seen = 0;
    for (let step = 0; step <= 20; step++) {
      const now = await page.evaluate(async (part) => {
        const rows = document.querySelector(".rows");
        const card = document.querySelector(".review-card");
        const { top, bottom } = rows.getBoundingClientRect();
        const box = card.getBoundingClientRect();
        rows.scrollTop +=
          box.top - top + part * (box.height - rows.clientHeight);
        const all = () => [...card.querySelectorAll(".review-diff pre")];
        const isDrawn = (el) => el.matches(".review-patch");
        const inView = () =>
          all().filter((el) => {
            const r = el.getBoundingClientRect();
            return r.bottom > top && r.top < bottom;
          });
        const until = performance.now() + 3000;
        do {
          await new Promise((done) => setTimeout(done, 100));
        } while (!inView().every(isDrawn) && performance.now() < until);
        return {
          all: all().length,
          drawn: all().filter(isDrawn).length,
          inView: inView().length,
          empty: inView().filter((el) => !isDrawn(el)).length,
        };
      }, step / 20);
      seen += now.inView;
      if (now.empty > 0) {
        wrong.push(`${pane} high, step ${step}: ${now.empty} in view empty`);
      }
      if (now.all < 100 || now.drawn > now.all / 4) {
        wrong.push(`${pane} high: ${now.drawn} of ${now.all} drawn`);
      }
    }
    if (seen < 20) {
      wrong.push(`${pane} high: only ${seen} diffs came into view`);
    }
  }
  return wrong;
}

// NL2, N2 (U3-74): the page is darker under the layer and the sidebar isn't; under forced colours it is opaque with an edge.
const layerLooks = (forced) => async (page) => {
  const pixel = async (x, y) => {
    const shot = await page.screenshot({
      clip: { x, y, width: 1, height: 1 },
    });
    return page.evaluate(async (data) => {
      const img = new Image();
      img.src = `data:image/png;base64,${data}`;
      await img.decode();
      const c = document.createElement("canvas");
      const g = c.getContext("2d");
      g.drawImage(img, 0, 0);
      return [...g.getImageData(0, 0, 1, 1).data].slice(0, 3);
    }, shot.toString("base64"));
  };
  const sum = (c) => c[0] + c[1] + c[2];
  const spot = [716, 120];
  const before = sum(await pixel(...spot));
  const wanted = await page.evaluate(() => window.tokenColour("--sidebar-bg"));
  await slideOver(page);
  const wrong = [];
  const after = sum(await pixel(...spot));
  if (!forced && after >= before) {
    wrong.push(`the page went from ${before} to ${after}`);
  }
  const look = await page.evaluate(() => {
    const css = getComputedStyle(document.querySelector(".sidebar"));
    return {
      bg: css.backgroundColor,
      edge: css.borderRightStyle !== "none" && parseFloat(css.borderRightWidth),
      opacity: css.opacity,
    };
  });
  if (
    /rgba\(.*, 0(\.\d+)?\)|transparent/.test(look.bg) ||
    look.opacity !== "1"
  ) {
    wrong.push(`the sidebar is see-through: ${look.bg}`);
  }
  if (!(look.edge > 0)) {
    wrong.push("the sidebar has no edge toward the page");
  }
  return wanted === undefined ? ["no sidebar colour"] : wrong;
};

const SIZES = [
  [720, 480, 14],
  [1000, 700, 14],
  [1440, 900, 14],
  [2560, 1440, 14],
  [720, 480, 28],
  [1000, 700, 28],
  [2560, 1440, 28],
  [720, 1440, 14],
  [2560, 480, 14],
  [720, 1440, 28],
  [2560, 480, 28],
];
const BOX = ".composer textarea";
const showing = (...names) => names;

// NL4 (U3-75): a state, what to do there, and what must be SEEN at the page's top and at its end.
const PASS_MARK = [
  ["table", showing(BOX, "Send"), (p) => p.locator(BOX).fill(lines(30))],
  ["running", showing(BOX, "Stop")],
  ["long-path", showing(BOX, "Stop")],
  ["setup", showing(BOX, "Send")],
  ["chat", showing(BOX, "Stop")],
  ["init", showing(BOX, "Stop")],
  ["gate-card", showing(BOX, "Send")],
  ["review-folded", showing(BOX, "Send")],
  ["review-open", showing(BOX, "Send")],
  ["review", showing(BOX, "Send")],
  [
    "table",
    showing(BOX, "Send"),
    (p) => pressed(p, "Discard").click(),
    undefined,
    "Cancel",
  ],
  ["stopped", showing(BOX, "Send")],
  ["read-only", showing(BOX, "Send")],
  ["installing", showing(BOX)],
  ["installed", showing(BOX, "Send")],
  ["onboarding", showing("Stop")],
  ["draft", []],
  ["deleted", []],
  ["empty", showing("New chat Ctrl+N")],
  [
    "settings",
    showing("Back", ".save-bar .primary"),
    (p) => p.getByLabel("Completion criteria").fill("changed"),
  ],
  [
    "settings-held-2",
    showing("Back", ".save-bar .primary"),
    undefined,
    "Acknowledge",
  ],
  ["settings-unreadable", showing("Back")],
  ["form", showing("Accept")],
  ["form-again", showing("Accept")],
  ["memory-list", showing("Back")],
  ["memory-one", showing("Back")],
  ["memory-held", showing("Back", "Undo the change")],
  ["memory-broken-problems", showing("Back", "Check again")],
];

const passMark = (states) => async (page) => {
  const { width, height } = page.viewportSize();
  const px = await page.evaluate(() =>
    parseFloat(getComputedStyle(document.documentElement).fontSize),
  );
  const wrong = [];
  for (const [state, wanted, act, atTop, opened] of states) {
    await goTo(page, state, px);
    await act?.(page);
    await page.waitForTimeout(200);
    if (opened !== undefined) {
      wrong.push(
        ...say(
          `${width}x${height} at ${px}, ${state}`,
          await page.evaluate(
            (n) =>
              window.seen(
                window.byName(n, document.querySelector(".main")),
                `${n} as it opens`,
              ),
            opened,
          ),
        ),
      );
    }
    for (const end of ["top", "end"]) {
      await page.evaluate((e) => {
        for (const s of [".rows", ".settings-body", ".settings-scroll"]) {
          const el = document.querySelector(s);
          if (el !== null) {
            el.scrollTop = e === "top" ? 0 : 1e7;
          }
        }
      }, end);
      await page.waitForTimeout(120);
      wrong.push(
        ...say(
          `${width}x${height} at ${px}, ${state}, ${end}`,
          await page.evaluate(
            ([names, first]) => [
              ...window.fits(),
              ...names.flatMap((n) =>
                window.seen(
                  n.startsWith(".")
                    ? document.querySelector(n)
                    : window.byName(n, document.querySelector(".main")),
                  n,
                ),
              ),
              ...window.seen(
                document.querySelector(".sidebar-toggle"),
                "the sidebar button",
              ),
              ...(first === undefined
                ? []
                : window.seen(
                    window.byName(first, document.querySelector(".main")),
                    first,
                  )),
            ],
            [wanted, end === "top" ? atTop : undefined],
          ),
        ),
      );
    }
    const where = new Set();
    for (let i = 0; i < 60; i++) {
      await page.keyboard.press("Tab");
      await page.waitForTimeout(30);
      const bad = await page.evaluate(() => {
        const el = document.activeElement;
        if (el === null || el === document.body) {
          return [null, []];
        }
        const id = [...document.querySelectorAll("*")].indexOf(el);
        const tall = el.getBoundingClientRect().height;
        return [
          id,
          tall > window.innerHeight / 2
            ? []
            : window.seen(
                el.querySelector(".chat-title") ?? el,
                `focus on ${(el.getAttribute("aria-label") ?? el.textContent).slice(0, 25)}`,
              ),
        ];
      });
      if (bad[0] === null || where.has(bad[0])) {
        break;
      }
      where.add(bad[0]);
      wrong.push(...say(`${width}x${height} at ${px}, ${state}`, bad[1]));
    }
  }
  return wrong;
};

// NL4, NL5 (U3-76): the worst pile, then a card, the Delete dialog and the open sidebar on it.
async function worstPile(page) {
  const wrong = [];
  for (const [w, h, px] of SIZES) {
    await resize(page, w, h);
    await goTo(page, "waiting-two", px);
    const at = `${w}x${h} at ${px}`;
    const look = async (what, names) =>
      wrong.push(
        ...say(
          `${at}, ${what}`,
          await page.evaluate(
            (list) => [
              ...window.fits(),
              ...list.flatMap((n) =>
                window.seen(
                  n.startsWith(".")
                    ? document.querySelector(n)
                    : window.byName(n),
                  n,
                ),
              ),
            ],
            names,
          ),
        ),
      );
    await look("the pile", [BOX, "Stop"]);
    await pushed(page, ASKED);
    await page.waitForTimeout(250);
    await look("with a card", [BOX, "Stop"]);
    if ((await sideNow(page)) === "hidden") {
      await slideOver(page);
      await look("with the sidebar", ["Close"]);
      wrong.push(
        ...say(
          at,
          await page.evaluate(() =>
            window.seen(
              document.activeElement.querySelector(".chat-title"),
              "the focused row",
            ),
          ),
        ),
      );
    }
    await page
      .locator('[data-chat="c1"]')
      .getByRole("button", { name: /^More for/ })
      .click();
    await page.getByRole("menuitem", { name: "Delete chat" }).click();
    await page.waitForTimeout(200);
    wrong.push(
      ...say(
        `${at}, the dialog`,
        await page.evaluate(() => [
          ...window.seen(
            window.byName("Cancel", document.querySelector("dialog[open]")),
            "Cancel",
          ),
          ...(document.activeElement?.textContent === "Cancel"
            ? []
            : ["Cancel doesn't have focus"]),
        ]),
      ),
    );
  }
  return wrong;
}

// NL5 (U3-77): in a new chat the start text goes first, then the workspace line, then the composer's rows, the same way back.
async function givesWay(page) {
  const wrong = [];
  const now = () =>
    page.evaluate(() => {
      const text = document.querySelector(".new-chat-text");
      const pane = document.querySelector(".rows").getBoundingClientRect();
      const gone = (el) => {
        if (el === null) {
          return true;
        }
        const r = el.getBoundingClientRect();
        return r.height < 1;
      };
      const cut = (el) => {
        const r = el.getBoundingClientRect();
        return r.top < pane.top - 1 || r.bottom > pane.bottom + 1;
      };
      const line = document.querySelector(".ws-line");
      const box = document.querySelector(".composer textarea");
      const css = getComputedStyle(box);
      const row = parseFloat(css.lineHeight);
      const height =
        box.clientHeight -
        parseFloat(css.paddingTop) -
        parseFloat(css.paddingBottom);
      const most = Math.min(10 * row, 0.4 * window.innerHeight);
      return {
        S: gone(text) || [...text.children].some(cut),
        W:
          line === null ||
          !line.textContent.includes("private copy") ||
          gone([...line.querySelectorAll("span")][0] ?? line),
        C: height < most - 1,
      };
    });
  for (const w of [720, 1000]) {
    for (const px of [14, 28]) {
      await resize(page, w, 1000);
      await goTo(page, "new-ready", px);
      await page.locator(BOX).fill(lines(10));
      await page.waitForTimeout(150);
      const down = {};
      const heights = Array.from({ length: 53 }, (_, i) => 1000 - i * 10);
      for (const h of heights) {
        await page.setViewportSize({ width: w, height: h });
        await page.waitForTimeout(50);
        const got = await now();
        down[h] = JSON.stringify(got);
        if (h === 1000 && px === 14 && (got.S || got.W)) {
          wrong.push(`${w} at ${px}: nothing to look at`);
        }
        if ((got.C && !got.W) || (got.W && !got.S)) {
          wrong.push(`${w}x${h} at ${px}: ${down[h]}`);
        }
        if (w === 1000 && h === 800 && px === 14 && (got.S || got.W || got.C)) {
          wrong.push(`1000x800 at 100% gave way: ${down[h]}`);
        }
      }
      for (const h of heights.reverse()) {
        await page.setViewportSize({ width: w, height: h });
        await page.waitForTimeout(50);
        const got = JSON.stringify(await now());
        if (got !== down[h]) {
          wrong.push(`${w}x${h} at ${px} going up: ${got}, was ${down[h]}`);
        }
      }
    }
  }
  return wrong;
}

// NL5 (U3-78): at SMALL the workspace line's toggle opens all it says, and closes it again.
async function peeks(page) {
  const wrong = [];
  for (const [state, words] of [
    ["table", ["main", "e0b0976"]],
    ["read-only", ["read"]],
    ["installed", ["install"]],
  ]) {
    await goTo(page, state, 28);
    const see = () =>
      page.evaluate(() => {
        const button = [
          ...document.querySelectorAll(".chat-header button"),
        ].find(
          (b) =>
            b.hasAttribute("aria-expanded") &&
            b.getBoundingClientRect().height > 0,
        );
        button?.scrollIntoView({ block: "nearest" });
        return [
          button === undefined
            ? ["no toggle"]
            : window.seen(button, button.textContent),
          button?.textContent,
          document.querySelector(".chat-header").innerText,
        ];
      });
    const [bad, name] = await see();
    wrong.push(...say(state, bad));
    if (name !== "Details") {
      wrong.push(`${state}: the toggle is named ${name}`);
      continue;
    }
    const press = async () => {
      await page
        .locator(".chat-header button[aria-expanded]:visible")
        .first()
        .click();
      await page.waitForTimeout(150);
    };
    await press();
    const [, , open] = await see();
    for (const word of words) {
      if (!open.toLowerCase().includes(word)) {
        wrong.push(`${state}: open, it doesn't say "${word}"`);
      }
    }
    await press();
    const [, again] = await see();
    if (again !== "Details") {
      wrong.push(`${state}: it doesn't close`);
    }
  }
  return wrong;
}

// NL5 (U3-79): the notice, the changed-settings line and the waiting messages share one scroll, with Stop outside it.
async function oneArea(page) {
  const wrong = [];
  const sent = asks(page);
  const small = [
    [720, 480, 14],
    [720, 480, 28],
  ];
  for (const [w, h, px] of small) {
    for (const state of ["waiting-two", "waiting-long"]) {
      await resize(page, w, h);
      await goTo(page, state, px);
      const at = `${state} at ${px}`;
      const got = await page.evaluate(() => {
        const scrolls = (el) => {
          const { overflowY } = getComputedStyle(el);
          return /auto|scroll/.test(overflowY);
        };
        const parts = [
          ".queued",
          ".held-line",
          ".chat .notice:not(.held-line)",
        ].map((s) => document.querySelector(s));
        const area = (el) => {
          let up = el?.parentElement ?? null;
          while (up !== null && !scrolls(up)) {
            up = up.parentElement;
          }
          return up;
        };
        const areas = parts.map(area);
        const own = parts.flatMap((p) =>
          p === null
            ? []
            : [p, ...p.querySelectorAll("*")].filter(
                (el) => scrolls(el) && el.scrollHeight > el.clientHeight + 1,
              ),
        );
        const stop = window.byName("Stop", document.querySelector(".main"));
        return [
          ...parts.flatMap((p, i) =>
            p === null ? [`part ${i} is missing`] : [],
          ),
          ...(areas[0] !== null && areas.every((a) => a === areas[0])
            ? []
            : [`areas: ${areas.map((a) => a?.className ?? "none").join()}`]),
          ...own.map((el) => `${el.className || el.tagName} scrolls by itself`),
          ...(areas[0]?.contains(stop) === true ? ["Stop is inside"] : []),
        ];
      });
      wrong.push(...say(at, got));
      const area = page.locator(".queued").locator("xpath=..");
      for (const part of [0, 0.5, 1]) {
        await area.evaluate((el, f) => {
          el.scrollTop = f * el.scrollHeight;
        }, part);
        await page.waitForTimeout(60);
        wrong.push(
          ...say(
            `${at}, scrolled ${part}`,
            await page.evaluate(() =>
              window.seen(
                window.byName("Stop", document.querySelector(".main")),
                "Stop",
              ),
            ),
          ),
        );
      }
      const buttons = area.locator("button");
      const count = await buttons.count();
      if (count < (state === "waiting-two" ? 6 : 4)) {
        wrong.push(`${at}: ${count} buttons`);
      }
      for (let i = 0; i < count; i++) {
        await area.evaluate((el) => {
          el.scrollTop = 0;
        });
        await buttons.nth(i).focus();
        await page.waitForTimeout(60);
        const look = (how) =>
          buttons
            .nth(i)
            .evaluate(
              (el, h) => window.seen(el, `${el.textContent} by ${h}`),
              how,
            );
        wrong.push(...say(at, await look("Tab")));
      }
    }
  }
  await goTo(page, "waiting-two", 28);
  const remove = page
    .locator(".queued")
    .getByRole("button", { name: "Remove" });
  await remove.nth(1).focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(150);
  if (sent("chat.queueRemove") + sent("chat.unqueue") < 1) {
    wrong.push("Remove asked for nothing");
  }
  await page.evaluate(() => {
    window.pushToApp("chat.queueChanged", {
      chatId: "c1",
      pending: [],
      returned: [],
    });
  });
  await page.waitForTimeout(200);
  wrong.push(
    ...(await page.evaluate(() =>
      document.activeElement === document.body
        ? ["removing the last message loses the focus"]
        : [],
    )),
  );
  await resize(page, 1440, 900);
  await goTo(page, "running");
  const bar = await page
    .locator(".queued")
    .locator("xpath=..")
    .evaluate((el) => el.scrollHeight > el.clientHeight + 1);
  if (bar) {
    wrong.push("one short message at 1440 has a scrollbar");
  }
  await resize(page, 720, 480);
  await goTo(page, "waiting-two");
  await pushed(page, ASKED);
  await page.evaluate(() => {
    document.querySelector(".rows").scrollTop = 0;
  });
  await page.waitForTimeout(300);
  wrong.push(
    ...(await page.evaluate(() => [
      ...window.seen(document.querySelector(".waiting-line"), "PL1's line"),
      ...(document.querySelector(
        ".queued + * .waiting-line, .before-composer .waiting-line",
      ) === null
        ? []
        : ["PL1's line is inside the area"]),
    ])),
  );
  return wrong;
}

// pol2 WE4 to WE6 (T-POL2-17): the mark is whole and looks as "waiting on you" does, the button counts it, and the open chat's error leaves the message box in view.
async function notSent(page) {
  const wrong = [];
  const sizes = [
    [1440, 900, 14],
    [1000, 700, 28],
    [720, 480, 14],
    [720, 480, 28],
  ];
  for (const state of ["not-sent", "not-sent-long"]) {
    for (const [w, h, px] of sizes) {
      await resize(page, w, h);
      await goTo(page, state, px);
      const at = `${state} ${w}x${h} at ${px}`;
      if ((await sideNow(page)) === "hidden") {
        await slideOver(page);
      }
      const marks = await page.evaluate(() => {
        const at = (id) => document.querySelector(`[data-chat="${id}"]`);
        const row = at("c3");
        row.scrollIntoView({ block: "center" });
        const mark = row.querySelector(".state");
        const title = row.querySelector(".chat-title");
        const look = (el) => {
          const css = getComputedStyle(el);
          return [
            css.color,
            css.backgroundColor,
            css.border,
            css.borderRadius,
            css.font,
            css.padding,
          ].join();
        };
        const box = (el) => el.getBoundingClientRect();
        const inRow =
          box(mark).left >= box(row).left && box(mark).right <= box(row).right;
        const width = box(title).width;
        const bad = [
          ...window.seen(mark, "the mark"),
          ...(mark.textContent === "not sent" ? [] : [mark.textContent]),
          ...(mark.scrollWidth > mark.clientWidth ? ["the mark is cut"] : []),
          ...(inRow ? [] : ["the mark leaves its row"]),
          ...(box(title).bottom <= box(mark).top + 1
            ? []
            : ["the title reaches the mark"]),
          ...(look(mark) === look(at("c2").querySelector(".state"))
            ? []
            : ["the mark has a look of its own"]),
          ...["c2", "c4"].flatMap((id) =>
            at(id).querySelector(".state").textContent === "waiting on you"
              ? []
              : [`${id} isn't waiting`],
          ),
        ];
        mark.style.display = "none";
        const alone = box(title).width;
        mark.style.display = "";
        return alone === width ? bad : [...bad, "the mark moves the title"];
      });
      wrong.push(...say(`${at}, the row`, marks));
      await slideOver(page);
      const rest = await page.evaluate(() => {
        const button = document.querySelector(".status-line .waiting-chats");
        const line = document.querySelector(".composer-error");
        const cut = (el) => el !== null && el.scrollWidth > el.clientWidth + 1;
        return [
          ...window.fits(),
          ...window.seen(button, "the button"),
          ...(button?.textContent === "3 chats need you"
            ? []
            : [`the button says ${button?.textContent}`]),
          ...(cut(button) ? ["the button is cut"] : []),
          ...window.seen(line, "the error"),
          ...(cut(line) ? ["the error is cut"] : []),
          ...window.seen(document.querySelector(".composer textarea"), "box"),
          ...window.seen(window.byName("Send"), "Send"),
        ];
      });
      wrong.push(...say(`${at}, without the sidebar`, rest));
    }
  }
  return wrong;
}

// pol1 TB6, TB7b (T-POL1-19): with the chat at its end the plain Try again and the message box are whole and in view, the stop's text too but in the smallest window with double-size text, and a real Tab goes from the box to the button, on through the task's buttons and past the box.
const goOnAgain = (states) => async (page) => {
  const wrong = [];
  const sizes = [
    [1440, 900, 14],
    [1000, 700, 14],
    [720, 480, 14],
    [720, 480, 28],
  ];
  for (const [state, name] of states) {
    for (const [w, h, px] of sizes) {
      await resize(page, w, h);
      await goTo(page, state, px);
      const at = `${state} ${w}x${h} at ${px}`;
      await page.evaluate(() => {
        const rows = document.querySelector(".rows");
        rows.scrollTop = rows.scrollHeight;
      });
      await page.waitForTimeout(250);
      const got = await page.evaluate(
        ([isLarge, name]) => {
          const words = document.querySelector(".row.stop .stop-text");
          const button = window.byName(name);
          const [t, b] = [words, button].map((el) =>
            el.getBoundingClientRect(),
          );
          const under = b.top >= t.bottom - 1;
          const beside = b.left >= t.right - 1;
          const line = document.querySelector(".composer-error");
          const cut = [words, button, ...(line === null ? [] : [line])].filter(
            (el) => el.scrollWidth > el.clientWidth + 1,
          );
          return [
            ...window.fits(),
            ...(isLarge ? [] : window.seen(words, "the text")),
            ...window.seen(button, name),
            ...window.seen(document.querySelector(".composer textarea"), "box"),
            ...window.seen(window.byName("Send"), "Send"),
            ...(line === null ? [] : window.seen(line, "the error")),
            ...cut.map((el) => `${el.className || el.textContent} is cut`),
            ...((isLarge ? under : beside)
              ? []
              : [`the button isn't ${isLarge ? "under" : "beside"} the text`]),
            ...(button.classList.contains("primary") ? ["it is primary"] : []),
          ];
        },
        [px === 28, name],
      );
      wrong.push(...say(at, got));
      if (state === "stopped-restart") {
        wrong.push(...say(at, await page.evaluate(bringsInShows)));
      }
      if (state === "stopped-rate") {
        const errors = await page.locator(".composer-error").count();
        wrong.push(...(errors === 1 ? [] : [`${at}: ${errors} error lines`]));
      }
      const focused = () =>
        page.evaluate(() => {
          const el = document.activeElement;
          return el.matches(".composer textarea") ? "box" : el.textContent;
        });
      await page.locator(".composer textarea").click();
      for (const due of [
        name,
        "Mark done",
        "Close task",
        "Discard",
        "box",
        "Ask",
      ]) {
        await page.keyboard.press("Tab");
        await page.waitForTimeout(100);
        const on = await focused();
        if (on !== due) {
          wrong.push(`${at}: Tab reached ${on}, not ${due}`);
        }
      }
    }
    const look = () =>
      page.evaluate((n) => {
        const css = getComputedStyle(window.byName(n));
        return [css.color, css.backgroundColor, css.opacity].join();
      }, name);
    const on = await look();
    await page.evaluate(() => window.setConnection("reconnecting"));
    await page.waitForTimeout(300);
    if ((await look()) === on) {
      wrong.push(`${state}: off it looks as it does when it is on`);
    }
  }
  return wrong;
};

// pol3 CE1 (T-POL3-08): its line, one line high, and the task's buttons are whole and in view, the line above them.
function bringsInShows() {
  const line = document.querySelector(".task-actions > p");
  const buttons = [
    ...document.querySelectorAll(".task-actions > .actions button"),
  ];
  const under = line?.getBoundingClientRect().bottom ?? 0;
  const range = document.createRange();
  range.selectNodeContents(line ?? document.body);
  const rows = new Set([...range.getClientRects()].map((r) => r.top)).size;
  return [
    ...(line?.textContent ===
    "Mark done puts the private copy's edits in your folder."
      ? []
      : [`the line says ${line?.textContent}`]),
    ...window.seen(line, "the line"),
    ...(rows === 1 ? [] : [`the line takes ${rows} lines`]),
    ...(buttons.length === 3 ? [] : [`${buttons.length} buttons`]),
    ...buttons.flatMap((b) => [
      ...window.seen(b, b.textContent),
      ...(b.getBoundingClientRect().top >= under ? [] : ["a button is above"]),
    ]),
  ];
}

const SIZES_3 = [
  [1440, 900, 14],
  [720, 480, 14],
  [720, 480, 28],
];

// pol3 CE6 (T-POL3-34 to 36): a deep path loses its middle, a long folder name its own end, a short path nothing.
async function pathParts(page) {
  const wrong = [];
  const deep = `\\${"clients\\".repeat(24)}clientA`;
  for (const [w, h, px] of SIZES_3) {
    await resize(page, w, h);
    await goTo(page, "stopped", px);
    for (const [what, middle, end, cut] of [
      ["deep", deep, "\\site", { middle: true, end: false }],
      ["short", "\\a", "\\site", { middle: false, end: false }],
      ["long name", "\\work", `\\${"n".repeat(200)}`, { end: true }],
    ]) {
      const got = await page.evaluate(
        ([m, e]) => {
          document.querySelector(".path-middle bdi").textContent = m;
          document.querySelector(".path-end").textContent = e;
          const path = window.pathCut();
          return { ...path, wrong: [...path.wrong, ...window.fits()] };
        },
        [middle, end],
      );
      const at = `${what} ${w}x${h} at ${px}`;
      wrong.push(...say(at, got.wrong));
      for (const [part, due] of Object.entries(cut)) {
        if (got[part] !== due) {
          wrong.push(`${at}: ${part} cut is ${got[part]}`);
        }
      }
    }
  }
  return wrong;
}

// UI-4 AC3 (T-POL3-47): Tab through the chat's rows leaves no control under what lies over their end.
async function tabUnder(page, over) {
  await page.evaluate(() => {
    const { top } = document.querySelector(".rows").getBoundingClientRect();
    [...document.querySelectorAll(".rows button")]
      .find((b) => b.getBoundingClientRect().top >= top)
      .focus();
  });
  for (let i = 0; i < 30; i++) {
    await page.keyboard.press("Tab");
    await page.waitForTimeout(60);
    const under = await page.evaluate((name) => {
      const [el, cover] = [
        document.activeElement,
        document.querySelector(name),
      ];
      if (cover === null || !el.matches(".rows *")) {
        return null;
      }
      const [a, b] = [el, cover].map((e) => e.getBoundingClientRect());
      return a.bottom > b.top + 1 && a.top < b.bottom - 1
        ? `Tab leaves ${el.textContent.trim()} under ${name}`
        : null;
    }, over);
    if (under !== null) {
      return [under];
    }
  }
  return [];
}

// pol3 JN (T-POL3-39 to 47): the button stands over the composer where the waiting line does, moves nothing, and goes to the end by mouse and by keyboard; scrolling or a resize alone shows none.
async function jumpToNewest(page) {
  const wrong = [];
  const now = () =>
    page.evaluate(() => {
      const rows = document.querySelector(".rows");
      const button = document.querySelector(".jump");
      const r = button?.getBoundingClientRect();
      const line = document.createElement("div");
      line.className = "waiting-line";
      document.querySelector(".rows-pane").append(line);
      const { height } = line.getBoundingClientRect();
      line.remove();
      return {
        shown: button !== null,
        bottom: r?.bottom,
        height: r?.height,
        lineHeight: height,
        composer: document.querySelector(".composer").getBoundingClientRect()
          .top,
        top: rows.scrollTop,
        size: rows.clientHeight,
        below: rows.scrollHeight - rows.scrollTop - rows.clientHeight,
        inBox: document.activeElement.matches(".composer textarea"),
        seen: button === null ? [] : window.seen(button, "Jump to newest"),
        fits: window.fits(),
      };
    });
  for (const [w, h, px] of SIZES_3) {
    for (const by of ["mouse", "Enter"]) {
      const at = `${w}x${h} at ${px}, ${by}`;
      await resize(page, w, h);
      await goTo(page, "newest", px);
      const first = await now();
      if (!first.shown) {
        wrong.push(`${at}: no button`);
        continue;
      }
      wrong.push(...say(at, [...first.seen, ...first.fits]));
      if (Math.abs(first.bottom - first.composer) > 1) {
        wrong.push(`${at}: it ends at ${first.bottom}, not ${first.composer}`);
      }
      if (Math.abs(first.height - first.lineHeight) > 1) {
        wrong.push(`${at}: ${first.height} high, not ${first.lineHeight}`);
      }
      await page.waitForTimeout(300);
      const later = await now();
      if (later.top !== first.top || later.size !== first.size) {
        wrong.push(`${at}: the text moved, ${first.top} to ${later.top}`);
      }
      await page.evaluate(() => document.activeElement.blur());
      if (by === "mouse") {
        await page.locator(".jump").click();
      } else {
        await page.locator(".jump").focus();
        await page.keyboard.press("Enter");
      }
      await page.waitForTimeout(500);
      const end = await now();
      if (end.shown || end.below > 2) {
        wrong.push(`${at}: ${end.below} px from the end, shown ${end.shown}`);
      }
      if (end.inBox !== (by === "Enter")) {
        wrong.push(`${at}: the message box has the focus: ${end.inBox}`);
      }
    }
    await goTo(page, "newest", px);
    wrong.push(...say(`${w}x${h} at ${px}`, await tabUnder(page, ".jump")));
  }
  await resize(page, 1000, 700);
  await goTo(page, "long-chat");
  await page.evaluate(() => {
    const rows = document.querySelector(".rows");
    rows.scrollTop = rows.scrollHeight / 2;
  });
  for (const [w, h] of [
    [1000, 700],
    [800, 600],
    [1200, 900],
  ]) {
    await resize(page, w, h);
    if ((await now()).shown) {
      wrong.push(`shown at ${w}x${h} with nothing new`);
    }
  }
  return wrong;
}

// pol3 KY5 (T-POL3-61): the list fits, every row can be reached with the arrow keys, and Close stays whole and in view under it.
async function keyList(page) {
  const wrong = [];
  for (const [w, h, px] of SIZES_3) {
    await resize(page, w, h);
    await goTo(page, "keys", px);
    const at = `${w}x${h} at ${px}`;
    const look = () =>
      page.evaluate(() => {
        const dialog = document.querySelector("dialog[open]");
        const close = window.byName("Close", dialog);
        const top = close.getBoundingClientRect().top;
        const drawn = (el) => {
          const r = el.getBoundingClientRect();
          const on = document.elementFromPoint(
            r.left + 4,
            r.top + r.height / 2,
          );
          return r.top >= 0 && r.bottom <= top + 1 && el.contains(on);
        };
        const rows = [...dialog.querySelectorAll("tbody tr")];
        return {
          wrong: [...window.fits(), ...window.seen(close, "Close")],
          seen: rows.map((tr) => [...tr.children].every(drawn)),
          cut: rows
            .flatMap((tr) => [...tr.children])
            .filter((el) => el.scrollWidth > el.clientWidth + 1)
            .map((el) => `${el.textContent} is cut`),
        };
      });
    const first = await look();
    wrong.push(...say(at, [...first.wrong, ...first.cut]));
    const reached = first.seen;
    for (let i = 0; i < 80 && reached.includes(false); i++) {
      await page.keyboard.press("ArrowDown");
      await page.waitForTimeout(120);
      const got = await look();
      got.seen.forEach((is, row) => {
        reached[row] ||= is;
      });
      if (got.wrong.length > 0) {
        wrong.push(...say(`${at}, ${i} down`, got.wrong));
        break;
      }
    }
    const missed = reached.filter((is) => !is).length;
    if (missed > 0) {
      wrong.push(`${at}: the arrow keys never bring ${missed} rows into view`);
    }
  }
  return wrong;
}

// pol3 KY4 (T-POL3-58): Ctrl+O in a chat of 800 groups keeps the line at the top of the view, or the end, and is drawn within half a second at best of three.
async function toolDetails(page) {
  const wrong = [];
  const place = () =>
    page.evaluate(() => {
      const rows = document.querySelector(".rows");
      const { top } = rows.getBoundingClientRect();
      const slot = [...document.querySelectorAll(".row-slot")]
        .filter((s) => !s.classList.contains("in-group"))
        .find((s) => s.getBoundingClientRect().bottom > top + 1);
      const { bottom } = slot.getBoundingClientRect();
      return {
        text: slot.textContent,
        bottom: bottom - top,
        below: rows.scrollHeight - rows.scrollTop - rows.clientHeight,
        open: document.querySelectorAll('.tool-group [aria-expanded="true"]')
          .length,
      };
    });
  const press = async () => {
    const took = await page.evaluate(
      () =>
        new Promise((done) => {
          const from = performance.now();
          window.dispatchEvent(
            new KeyboardEvent("keydown", { key: "o", ctrlKey: true }),
          );
          requestAnimationFrame(() =>
            setTimeout(() => done(performance.now() - from)),
          );
        }),
    );
    await page.waitForTimeout(500);
    return took;
  };
  await goTo(page, "long-chat");
  for (const where of ["end", "middle"]) {
    const isEnd = where === "end";
    const times = [];
    for (let i = 0; i < 3; i++) {
      if (!isEnd) {
        await page.evaluate((n) => {
          const rows = document.querySelector(".rows");
          rows.scrollTop = rows.scrollHeight / 2 + n * 37;
        }, i);
        await page.waitForTimeout(400);
      }
      const before = await place();
      times.push(await press());
      const opened = await place();
      times.push(await press());
      const closed = await place();
      if (opened.open === 0 || closed.open !== 0) {
        wrong.push(`${where}: ${opened.open} open, then ${closed.open}`);
      }
      for (const [what, got] of [
        ["opened", opened],
        ["closed", closed],
      ]) {
        const isKept = isEnd
          ? got.below <= 2
          : got.text === before.text &&
            Math.abs(got.bottom - before.bottom) <= 2;
        if (!isKept) {
          wrong.push(
            `${where}, ${what}: ${JSON.stringify(before)} to ${JSON.stringify(got)}`,
          );
        }
      }
    }
    if (Math.min(...times) > 500) {
      wrong.push(`${where}: ${times.map(Math.round).join()} ms`);
    }
  }
  return wrong;
}

// pol6 RN (T-POL3-70, 79, 81): the name field is whole and in view in its row with the longest names, saving and after a failure, and covers no other row; a list sorted under it, the menu and Tab do as RN2 says.
async function renameChat(page) {
  const wrong = [];
  const NAMES = {
    "80 wide": "\u5b57".repeat(80),
    "right to left":
      "\u05e9\u05dc\u05d5\u05dd \u05e2\u05d5\u05dc\u05dd ".repeat(9),
    unbroken: "unbroken".repeat(38),
  };
  const show = async (px) => {
    await goTo(page, "stopped", px);
    if ((await sideNow(page)) === "hidden") {
      await slideOver(page);
      await page.waitForTimeout(300);
    }
    await page.locator('.chat-item[data-chat="c1"] .chat-row').focus();
    await page.keyboard.press("F2");
    await page.waitForTimeout(200);
  };
  const look = () =>
    page.evaluate(() => {
      const box = document.querySelector(".chat-rename input");
      const item = box?.closest(".chat-item");
      const others = [
        ...document.querySelectorAll(".chat-item, .group-toggle"),
      ].filter((el) => el !== item);
      const [b, i] = [box, item].map((el) => el?.getBoundingClientRect());
      const line = document.querySelector(".rename-error");
      const part = document.querySelector(".chat-rename");
      const r = part?.getBoundingClientRect();
      const over = others.filter((el) => {
        const o = el.getBoundingClientRect();
        return o.height > 0 && o.top < r.bottom - 0.5 && o.bottom > r.top + 0.5;
      });
      return {
        wrong: [
          ...window.fits(),
          ...window.seen(box, "the field"),
          ...(line === null ? [] : window.seen(line, "the error")),
          ...(line !== null && line.scrollWidth > line.clientWidth + 1
            ? ["the error is cut"]
            : []),
          ...(b !== undefined && b.right <= i.right + 0.5 && b.left >= i.left
            ? []
            : ["the field leaves its row"]),
          ...(over.length === 0 ? [] : [`it lies over ${over.length} rows`]),
        ],
        text: box?.value,
        isFocused: document.activeElement === box,
        hasError: line !== null,
        readOnly: box?.readOnly,
      };
    });
  for (const [w, h, px] of SIZES_3) {
    const at = `${w}x${h} at ${px}`;
    await resize(page, w, h);
    for (const [what, name] of Object.entries(NAMES)) {
      await show(px);
      const box = page.locator(".chat-rename input");
      await box.fill(name);
      const typed = await look();
      wrong.push(...say(`${at}, ${what}`, typed.wrong));
      await page.evaluate(() => {
        const was = console.debug;
        console.debug = (...words) => {
          if (words[1] === "chat.rename") {
            throw new Error("not today");
          }
          was(...words);
        };
      });
      await box.press("Enter");
      await page.waitForTimeout(250);
      const failed = await look();
      wrong.push(...say(`${at}, ${what}, failed`, failed.wrong));
      if (!failed.hasError || failed.readOnly || failed.text !== name) {
        wrong.push(`${at}, ${what}: after a failure ${JSON.stringify(failed)}`);
      }
    }
  }
  await resize(page, 1440, 900);
  await show(14);
  const kept = "Half a na";
  await page.locator(".chat-rename input").fill(kept);
  for (const chatId of ["c2", "c1", "c5", "c4"]) {
    await page.evaluate((id) => {
      window.sorted = (window.sorted ?? 0) + 1;
      window.pushToApp("chat.stateChanged", {
        chatId: id,
        state: "idle",
        lastSeq: 1000,
        pendingAsk: false,
        lastActivityAt: `2027-01-0${window.sorted}T10:00:00Z`,
      });
    }, chatId);
    await page.waitForTimeout(150);
    const got = await look();
    if (!got.isFocused || got.text !== kept || got.readOnly) {
      wrong.push(`sorted for ${chatId}: ${JSON.stringify(got)}`);
    }
  }
  const relayed = [];
  page.on("console", (m) => {
    if (m.text().includes("chat.rename")) {
      relayed.push(m.text());
    }
  });
  await page.keyboard.press("Tab");
  await page.waitForTimeout(200);
  if (relayed.length !== 1 || !relayed[0].includes(kept)) {
    wrong.push(`Tab sent ${JSON.stringify(relayed)}`);
  }
  const named = () =>
    page.evaluate(() => {
      const box = document.querySelector(".chat-rename input");
      return box === null
        ? "no field"
        : box !== document.activeElement
          ? "not focused"
          : box.value.slice(box.selectionStart, box.selectionEnd) === box.value
            ? "ok"
            : "not selected";
    });
  for (const by of ["mouse", "keyboard"]) {
    await goTo(page, "stopped", 14);
    const row = page.locator('.chat-item[data-chat="c1"] .chat-row');
    await row.click({ button: "right" });
    await page.waitForTimeout(200);
    if (by === "mouse") {
      await page.getByRole("menuitem", { name: "Rename" }).click();
    } else {
      await page.keyboard.press("Enter");
    }
    await page.waitForTimeout(250);
    if ((await named()) !== "ok") {
      wrong.push(`the menu by ${by}: ${await named()}`);
    }
    await page.keyboard.press("Escape");
    await page.waitForTimeout(100);
    await page.keyboard.press("F2");
    await page.waitForTimeout(200);
    if ((await named()) !== "ok") {
      wrong.push(`F2 after Esc, ${by}: ${await named()}`);
    }
  }
  return wrong;
}

// NL5, look rule 12 (U3-80): in a low window the heading and the links scroll away, Back and the save bar stay, and 180 px are left between the fixed parts.
async function lowPages(page) {
  const wrong = [];
  for (const [w, h, px, low] of [
    [720, 480, 14, true],
    [720, 480, 28, true],
    [1000, 800, 14, false],
  ]) {
    for (const state of ["settings", "form"]) {
      await resize(page, w, h);
      await goTo(page, state, px);
      const at = `${state} ${w}x${h} at ${px}`;
      if (state === "settings") {
        const links = page.locator(".section-links [role=link]");
        for (let i = 0; i < (await links.count()); i++) {
          await links.nth(i).scrollIntoViewIfNeeded();
          const name = await links.nth(i).textContent();
          await links.nth(i).click();
          await page.waitForTimeout(400);
          wrong.push(
            ...say(
              `${at}, ${name}`,
              await page.evaluate((n) => {
                const el = document.activeElement;
                return el.textContent === n
                  ? window.seen(el, "the heading")
                  : [`focus on ${el.textContent.slice(0, 20)}`];
              }, HEADINGS[name] ?? name),
            ),
          );
        }
        await page.evaluate(() => {
          for (const s of [".settings-body", ".settings-scroll"]) {
            document.querySelector(s).scrollTop = 1e7;
          }
        });
        await page.waitForTimeout(150);
        for (const q of [".settings h1", ".section-links [role=link]"]) {
          const there = await page.evaluate(
            (part) =>
              window.seen(document.querySelector(part), part).length === 0,
            q,
          );
          if (there === low) {
            wrong.push(`${at}: ${q} is ${there ? "still" : "not"} there`);
          }
        }
        wrong.push(
          ...say(
            at,
            await page.evaluate(() =>
              window.seen(document.querySelector(".settings .back"), "Back"),
            ),
          ),
        );
      }
      await page.evaluate(() => {
        for (const s of [".settings-body", ".settings-scroll"]) {
          document.querySelector(s).scrollTop = 1e7;
        }
      });
      await page.waitForTimeout(100);
      const gap = await page.evaluate(() => {
        const bar = document.querySelector(".save-bar").getBoundingClientRect();
        const scroller =
          [".settings-scroll", ".settings-body"]
            .map((s) => document.querySelector(s))
            .find((el) => /auto|scroll/.test(getComputedStyle(el).overflowY)) ??
          document.body;
        return {
          room: bar.top - scroller.getBoundingClientRect().top,
          bar: window.seen(
            document.querySelector(".save-bar .primary"),
            "the bar's button",
          ),
        };
      });
      wrong.push(...say(at, gap.bar));
      if (low && gap.room < 180) {
        wrong.push(`${at}: ${gap.room} px between the fixed parts`);
      }
      const fields = page.locator(
        ".settings-inner input:visible, .settings-inner textarea:visible",
      );
      await fields.last().focus();
      await page.waitForTimeout(100);
      wrong.push(
        ...say(
          at,
          await page.evaluate(() => {
            const r = document.activeElement.getBoundingClientRect();
            const bar = document
              .querySelector(".save-bar")
              .getBoundingClientRect();
            return r.bottom > bar.top + 1 && r.top > 0 && r.height < 150
              ? [`the last field ends at ${r.bottom}, the bar at ${bar.top}`]
              : [];
          }),
        ),
      );
    }
  }
  return wrong;
}

// U3-109: every row of pixels, from `top` to `bottom` in the pane, that one colour crosses without a gap for at least half its width.
async function linesIn(page, top, bottom) {
  if (top < 0 || bottom <= top) {
    return [];
  }
  const { left, right } = await page.evaluate(() => {
    const r = document.querySelector(".main").getBoundingClientRect();
    return { left: r.left, right: r.right };
  });
  const png = await page.screenshot({
    clip: { x: left, y: top, width: right - left, height: bottom - top },
  });
  return page.evaluate(
    async ([data, x0, y0]) => {
      const image = new Image();
      image.src = `data:image/png;base64,${data}`;
      await image.decode();
      const { width, height } = image;
      const canvas = document.createElement("canvas");
      [canvas.width, canvas.height] = [width, height];
      const pen = canvas.getContext("2d");
      pen.drawImage(image, 0, 0);
      const dots = new Uint32Array(
        pen.getImageData(0, 0, width, height).data.buffer,
      );
      const plain = dots[0];
      const lines = [];
      for (let y = 0; y < height; y++) {
        const middle = dots[y * width + Math.floor(width / 2)];
        const row = dots.subarray(y * width, (y + 1) * width);
        let [first, end] = [Math.floor(width / 2), Math.floor(width / 2)];
        while (first > 0 && row[first - 1] === middle) {
          first--;
        }
        while (end < width && row[end] === middle) {
          end++;
        }
        if (middle !== plain && end - first > width / 2) {
          lines.push({ y: y0 + y, left: x0 + first, right: x0 + end });
        }
      }
      return lines;
    },
    [png.toString("base64"), Math.round(left), Math.round(top)],
  );
}

// U3-109: where the parts of settings, the form or a Memory page stand, and whether the page scrolls whole.
const stripNow = (page) =>
  page.evaluate(() => {
    const box = (el) => {
      if (el === null || el === undefined) {
        return null;
      }
      const r = el.getBoundingClientRect();
      return [r.left, r.top, r.right, r.bottom];
    };
    const view = window.settingsView();
    const inner = document.querySelector(".settings-inner");
    return {
      low: view.matches(".settings-scroll"),
      main: box(document.querySelector(".main")),
      view: box(view),
      back: box(document.querySelector(".settings .back")),
      h1: box(document.querySelector(".settings h1")),
      first: box(
        [...inner.querySelectorAll("*")].find(
          (el) => el.getBoundingClientRect().height > 0,
        ),
      ),
      bar: box(document.querySelector(".save-bar")),
      scrolls: view.scrollHeight > view.clientHeight + 1,
    };
  });

// U3-109: one line from edge to edge under Back at the page's top and its end, nothing above it moves, and the form has neither.
async function stripHolds(page, state) {
  const wrong = [];
  const form = state === "form";
  await scrollMemory(page, 0);
  const top = await stripNow(page);
  const [left, , right] = top.main;
  const from = form ? top.main[1] : top.back?.[3];
  if (from === undefined) {
    return { wrong: ["no Back"], top };
  }
  const count = (where, lines, wanted) => {
    const whole = lines.every(
      (l) => Math.abs(l.left - left) <= 0.5 && Math.abs(l.right - right) <= 0.5,
    );
    if (lines.length !== wanted || !whole) {
      const got = lines.map((l) => `${l.left} to ${l.right} at ${l.y}`);
      wrong.push(
        `${where}: ${lines.length} lines, ${got.join(", ")}; ${wanted} wanted from ${left} to ${right}`,
      );
    }
  };
  if (form && top.back !== null) {
    wrong.push("the form has a Back");
  }
  const wanted = form && top.low ? 0 : 1;
  count("top", await linesIn(page, from, top.first[1]), wanted);
  if (!top.scrolls) {
    return { wrong: [...wrong, "nothing scrolls, so this proves less"], top };
  }
  const strip = {
    x: left,
    y: top.main[1],
    width: right - left,
    height: top.view[1] - top.main[1],
  };
  const above = async () =>
    strip.height > 0 ? await page.screenshot({ clip: strip }) : Buffer.alloc(0);
  const before = await above();
  await scrollMemory(page, 1e7);
  const end = await stripNow(page);
  if (!before.equals(await above())) {
    wrong.push("what stands above the page changes as it scrolls");
  }
  if (!form) {
    if (!sameSpot(top.back, end.back)) {
      wrong.push(`Back went from ${top.back} to ${end.back}`);
    }
    wrong.push(
      ...(await page.evaluate(() =>
        window.seen(document.querySelector(".settings .back"), "Back"),
      )),
    );
    count("end", await linesIn(page, end.back[3], end.view[1]), 1);
  }
  if (top.bar !== null && !sameSpot(top.bar, end.bar)) {
    wrong.push(`the save bar went from ${top.bar} to ${end.bar}`);
  }
  const gone = await page.evaluate(
    () => window.seen(document.querySelector(".settings h1"), "").length > 0,
  );
  if (gone !== end.low) {
    wrong.push(`the heading is ${gone ? "gone" : "in place"} at the end`);
  }
  return { wrong, top };
}

// U3-109: Tab to the last control and back; each one it reaches is whole, its ring too, between the strip and the save bar.
async function tabsClear(page) {
  const wrong = [];
  let inside = 0;
  for (const key of ["Tab", "Shift+Tab"]) {
    if (key === "Tab") {
      await scrollMemory(page, 0);
      await page.locator(".settings .back, .settings h1").first().focus();
    }
    for (let i = 0; i < 200; i++) {
      await page.keyboard.press(key);
      await page.waitForTimeout(40);
      const at = await page.evaluate(() => {
        const el = document.activeElement;
        const view = document.querySelector(".settings-scroll");
        if (el === null || !view.contains(el)) {
          const left = el === null || el.closest(".settings") === null;
          return { left: left || el.matches(".back"), bad: [], inside: false };
        }
        const name = `focus on ${(el.getAttribute("aria-label") ?? el.labels?.[0]?.textContent ?? el.textContent).slice(0, 25)}`;
        const css = getComputedStyle(el);
        const ring =
          css.outlineStyle === "none"
            ? 0
            : parseFloat(css.outlineWidth) + parseFloat(css.outlineOffset);
        const r = el.getBoundingClientRect();
        const box = view.getBoundingClientRect();
        const cut = r.top - ring < box.top - 0.5;
        const bad = window.seen(el, name);
        if (r.height < box.height && cut) {
          bad.push(
            `${name}: its ring starts at ${r.top - ring}, the page at ${box.top}`,
          );
        }
        return {
          left: false,
          bad: r.height < box.height ? bad : [],
          inside: true,
        };
      });
      wrong.push(...at.bad.map((b) => `${key}, ${b}`));
      if (at.left) {
        break;
      }
      inside += at.inside ? 1 : 0;
    }
  }
  return inside < 6
    ? [...wrong, `Tab reached ${inside} controls, so this proves nothing`]
    : wrong;
}

// NL5, NL4 (U3-109): at 720x480, with text as it is and doubled, Back stays over what scrolls with one line under it, and Tab goes to nothing hidden.
const backStays = (state) => async (page) => {
  const wrong = [];
  for (const px of [14, 28]) {
    await goTo(page, state, px);
    const { wrong: found, top } = await stripHolds(page, state);
    found.push(...(top.low ? [] : ["the page doesn't scroll whole"]));
    found.push(...(await tabsClear(page)));
    wrong.push(...say(`${state} at ${px}`, found));
  }
  return wrong;
};

const EDGE_HEIGHTS = [
  ...[540, 545, 550, 555, 560, 565, 570, 575, 580, 585],
  ...Array.from({ length: 17 }, (_, i) => 586 + i),
  ...[605, 610, 615, 620, 625, 630, 635, 640, 645, 650],
  ...[655, 660, 665, 670, 675, 680],
];

// NL5 (U3-109): around the heights where a page starts to scroll whole its line is there once, and the way up is the way down.
const lineAtEdges = (state, px) => async (page) => {
  const wrong = [];
  const down = new Map();
  await resize(page, 1000, 680);
  await goTo(page, state, px);
  const seenLow = new Set();
  for (const h of [...EDGE_HEIGHTS.toReversed(), ...EDGE_HEIGHTS]) {
    await page.setViewportSize({ width: 1000, height: h });
    await page.waitForTimeout(80);
    const { wrong: found, top } = await stripHolds(page, state);
    seenLow.add(top.low);
    const now = JSON.stringify(top);
    if (down.has(h) && down.get(h) !== now) {
      found.push(`${now} on the way up, ${down.get(h)} on the way down`);
    }
    down.set(h, now);
    if (state.startsWith("memory") && px === 28 && h >= 600) {
      const gap = top.h1[1] - top.view[1];
      if (Math.abs(gap) > 0.5) {
        found.push(`the heading starts ${gap} under the line, 0 wanted`);
      }
    }
    wrong.push(...say(`${state} ${h} high at ${px}`, found));
  }
  if (px === 14 && seenLow.size !== 2) {
    wrong.push("these heights are all on one side, so this proves nothing");
  }
  return wrong;
};

// NL5 (U3-81): the status line loses the usage first, then the version, then the folder's end, stays one row, and keeps its tooltip.
async function statusLine(page) {
  const wrong = [];
  for (const id of ["c2", "c5", "c4"]) {
    await page.evaluate((chatId) => {
      window.pushToApp("chat.stateChanged", {
        chatId,
        state: "running",
        lastSeq: 900,
        pendingAsk: true,
      });
    }, id);
  }
  for (const px of [14, 28]) {
    await textSize(page, px);
    for (let w = 819; w >= 720; w -= 9) {
      await page.setViewportSize({ width: w, height: 480 });
      await page.waitForTimeout(60);
      const at = `${w} at ${px}`;
      const got = await page.evaluate(() => {
        const line = document.querySelector(".status-line");
        const cut = (s) => {
          const el = line.querySelector(s);
          return el === null || el.getBoundingClientRect().width < 1
            ? 2
            : el.scrollWidth > el.clientWidth + 1
              ? 1
              : 0;
        };
        const [usage, version, folder] = [".usage", ".version", ".badge"].map(
          cut,
        );
        const rows = new Set(
          [...line.children]
            .filter((el) => el.getBoundingClientRect().width > 0)
            .map((el) => {
              const r = el.getBoundingClientRect();
              return Math.round((r.top + r.bottom) / 2 / 8);
            }),
        );
        const tip = [...document.querySelectorAll(".statusbar [title]")]
          .map((el) => el.title)
          .join("\n");
        return {
          usage,
          version,
          folder,
          rows: rows.size,
          tip,
          bad: [
            ...window.fits(),
            ...window.seen(line.querySelector(".sidebar-toggle"), "the button"),
            ...window.seen(
              [...line.querySelectorAll("button")].find((b) =>
                b.textContent.endsWith("waiting on you"),
              ),
              "SB-3",
            ),
            ...window.seen(line.querySelector(".conn"), "the connection"),
          ],
        };
      });
      wrong.push(...say(at, got.bad));
      if (
        (got.version > 0 && got.usage < 2) ||
        (got.folder > 0 && got.version < 2)
      ) {
        wrong.push(
          `${at}: usage ${got.usage}, version ${got.version}, folder ${got.folder}`,
        );
      }
      if (got.rows > 1) {
        wrong.push(`${at}: ${got.rows} rows`);
      }
      if (
        (got.usage > 0 && !got.tip.includes("calls")) ||
        (got.version > 0 && !got.tip.includes("daemon")) ||
        (got.folder > 0 && !got.tip.includes("f".repeat(40))) ||
        got.tip.includes("\u202e") ||
        !got.tip.includes("<U+202E>")
      ) {
        wrong.push(`${at}: the tooltip is ${got.tip.slice(0, 200)}`);
      }
    }
  }
  return wrong;
}

// NL5 (U3-82): every dialog lies in the window with its edge, scrolls inside, and shows each button by Tab and by wheel.
async function dialogsFit(page) {
  const wrong = [];
  for (const px of [14, 28]) {
    await page.addInitScript((size) => {
      document.addEventListener("DOMContentLoaded", () => {
        document.documentElement.style.fontSize = size;
      });
    }, `${px}px`);
    for (const [state, act] of [
      ["delete"],
      ["key", (p) => p.getByRole("button", { name: "Save key" }).click()],
      ["died"],
      ["connect-error"],
      ["project-question-20"],
      ["auto-notice"],
    ]) {
      await goTo(page, state);
      await act?.(page);
      await page.waitForTimeout(150);
      const at = `${state} at ${px}`;
      const look = await page.evaluate(() => {
        const box = document.querySelector("dialog[open]");
        if (box === null) {
          return ["no dialog"];
        }
        const r = box.getBoundingClientRect();
        const focus = document.activeElement;
        return [
          ...(r.left >= 1 &&
          r.top >= 1 &&
          r.right <= window.innerWidth - 1 &&
          r.bottom <= window.innerHeight - 1
            ? []
            : [
                `lies at ${[r.left, r.top, r.right, r.bottom].map(Math.round).join(" ")}`,
              ]),
          ...(box.contains(focus) && focus !== box && focus.matches("button")
            ? window.seen(focus, `focused ${focus.textContent.slice(0, 20)}`)
            : []),
          ...(box.scrollWidth > box.clientWidth ? ["scrolls sideways"] : []),
        ];
      });
      wrong.push(...say(at, look));
      const buttons = page.locator("dialog[open] button:enabled");
      const count = await buttons.count();
      for (let i = 0; i < count; i++) {
        await buttons.nth(i).focus();
        await page.waitForTimeout(40);
        wrong.push(
          ...say(
            `${at}, focused`,
            await buttons
              .nth(i)
              .evaluate((el) =>
                el.getBoundingClientRect().height > window.innerHeight * 0.6
                  ? []
                  : window.seen(el, el.textContent.slice(0, 20)),
              ),
          ),
        );
      }
      const behind = () =>
        page.evaluate(() =>
          [".rows", ".settings-body", "html"].map(
            (s) => document.querySelector(s)?.scrollTop ?? 0,
          ),
        );
      const was = (await behind()).join();
      const r = await page.locator("dialog[open]").boundingBox();
      await page.mouse.move(r.x + r.width / 2, r.y + r.height / 2);
      const top = () =>
        page.evaluate(() => {
          document.querySelector("dialog[open]").scrollTop = 0;
        });
      await top();
      for (let i = 0; i < 60; i++) {
        await page.mouse.wheel(0, 150);
      }
      await page.waitForTimeout(200);
      if ((await behind()).join() !== was) {
        wrong.push(`${at}: the page behind scrolled`);
      }
      wrong.push(
        ...say(
          `${at}, by wheel`,
          await buttons
            .last()
            .evaluate((el) => window.seen(el, "the last button")),
        ),
      );
    }
  }
  return wrong;
}

// NL5 (U3-83): no card is wider than its column; the setup and held cards fit their space; every button can be reached.
async function cardsFit(page) {
  const wrong = [];
  for (const px of [14, 28]) {
    for (const [state, card, column, whole, act] of [
      ["setup", ".setup-card", ".chat", ".main"],
      [
        "settings-held-60",
        ".held-config",
        ".settings-inner",
        ".settings-scroll",
      ],
      ["gate-card-judge", "[data-card]", ".rows", null],
      ["review-full", ".review-card", ".rows", null],
      ["review-tall", ".review-card", ".rows", null],
      [
        "table",
        '.main [role="alertdialog"]',
        ".chat",
        null,
        (p) => pressed(p, "Discard").click(),
      ],
    ]) {
      await goTo(page, state, px);
      await act?.(page);
      await page.waitForTimeout(250);
      const at = `${state} at ${px}`;
      wrong.push(...say(at, await cardButtonsSeen(page, card)));
      wrong.push(
        ...say(
          at,
          await page.evaluate(
            ([c, col, w]) => {
              const el = document.querySelector(c);
              const r = el.getBoundingClientRect();
              const space = document.querySelector(col).getBoundingClientRect();
              const room =
                w === null
                  ? Infinity
                  : document.querySelector(w).getBoundingClientRect().height;
              return [
                ...window.fits(),
                ...(r.left < space.left - 0.5 || r.right > space.right + 0.5
                  ? [
                      `the card is ${r.left} to ${r.right}, its column ${space.left} to ${space.right}`,
                    ]
                  : []),
                ...(r.height > room
                  ? [`the card is ${r.height} tall in ${room}`]
                  : []),
              ];
            },
            [card, column, whole],
          ),
        ),
      );
    }
  }
  return wrong;
}

// NL5, NL4 (U3-83, Q16): in a low window the changed-settings card fits its space, Acknowledge is in view at the page's top and while the card is on screen, and every change can be read.
async function heldLow(page) {
  const wrong = [];
  for (const px of [14, 28]) {
    for (const n of [5, 60]) {
      await goTo(page, `settings-held-${n}`, px);
      const at = `${n} changes at ${px}`;
      const now = () =>
        page.evaluate((count) => {
          const view = window.settingsView().getBoundingClientRect();
          const card = document.querySelector(".held-config");
          const r = card.getBoundingClientRect();
          const list = card.querySelector(".held-changes");
          const l = list.getBoundingClientRect();
          const words = document.createRange();
          words.selectNodeContents(list);
          const line = words.getClientRects()[0].height;
          const press = window.byName("Acknowledge", card);
          const p = press.getBoundingClientRect();
          return {
            on: Math.min(r.bottom, view.bottom) - Math.max(r.top, view.top),
            press: p.height,
            wrong: [
              ...(r.height > view.height
                ? [`the card is ${r.height} tall in ${view.height}`]
                : []),
              ...(list.children.length === count
                ? []
                : [`${list.children.length} changes`]),
              ...(l.height >= 2 * line - 1
                ? []
                : [`the list is ${l.height} tall, a line ${line}`]),
              ...(p.bottom > r.bottom + 0.5 || p.top < r.top - 0.5
                ? ["Acknowledge is outside the card"]
                : []),
            ],
            seen: window.seen(press, "Acknowledge"),
          };
        }, n);
      const top = await now();
      wrong.push(...say(`${at}, at the top`, [...top.wrong, ...top.seen]));
      const tall = await page.evaluate(() => {
        const v = window.settingsView();
        return v.scrollHeight - v.clientHeight;
      });
      for (let y = 40; y < Math.min(tall, 600); y += 40) {
        await page.evaluate((to) => {
          window.settingsView().scrollTop = to;
        }, y);
        await page.waitForTimeout(40);
        const got = await now();
        if (got.on >= 2 * got.press) {
          wrong.push(...say(`${at}, scrolled ${y}`, got.seen));
        }
      }
      await page.evaluate(() => {
        window.settingsView().scrollTop = 0;
      });
      for (const which of ["first", "last"]) {
        const change = page.locator(".held-changes > *")[which]();
        // Centred, since the pinned button covers a change that only just came into view.
        await change.evaluate((el) => el.scrollIntoView({ block: "center" }));
        await page.waitForTimeout(60);
        wrong.push(
          ...say(
            `${at}, the ${which} change`,
            await change.evaluate((el) => {
              const r = el.getBoundingClientRect();
              const on = document.elementFromPoint(
                r.left + 20,
                r.top + Math.min(r.height, 20) / 2,
              );
              return el.contains(on) ? [] : [`under ${on?.className}`];
            }),
          ),
        );
      }
      const spot = await page.locator(".held-changes").boundingBox();
      await page.mouse.move(spot.x + 40, spot.y + spot.height / 2);
      for (let i = 0; i < 40; i++) {
        await page.mouse.wheel(0, 100);
      }
      await page.waitForTimeout(200);
      const read = await page
        .locator(".held-changes")
        .evaluate((el) => el.scrollTop + el.clientHeight - el.scrollHeight);
      if (read < -1) {
        wrong.push(`${at}: the wheel stops ${-read} before the last change`);
      }
    }
  }
  return wrong;
}

// NL4, NL5 (U3-84): at SMALL each menu is inside the window, and End brings its last item into view.
async function smallMenus(page) {
  const wrong = [];
  const look = async (what) => {
    await page.waitForTimeout(200);
    const inside = await page.evaluate(() => {
      const el = document.querySelector('[role="menu"]');
      if (el === null) {
        return ["no menu"];
      }
      const r = el.getBoundingClientRect();
      return r.left >= 0 &&
        r.top >= 0 &&
        r.right <= window.innerWidth &&
        r.bottom <= window.innerHeight
        ? []
        : [`lies at ${r.left} ${r.top} ${r.right} ${r.bottom}`];
    });
    await page.keyboard.press("End");
    await page.waitForTimeout(60);
    const last = await page.evaluate(() => {
      const all = document.querySelectorAll('[role="menu"] [role^=menuitem]');
      return document.activeElement === all[all.length - 1]
        ? window.seen(document.activeElement, "the last item")
        : ["End isn't on the last item"];
    });
    wrong.push(...say(what, [...inside, ...last]));
    await page.keyboard.press("Escape");
  };
  await page.locator(MODE).click();
  await look("the mode menu");
  await goTo(page, "many-chats", 28);
  await slideOver(page);
  for (const where of ["first", "last"]) {
    await page.evaluate((w) => {
      const seen = [...document.querySelectorAll(".row-more")].filter((b) => {
        b.closest("li").querySelector(".chat-row");
        const r = b.getBoundingClientRect();
        return r.top >= 0 && r.bottom <= window.innerHeight;
      });
      seen.at(w === "first" ? 0 : -1).click();
    }, where);
    await look(`the ${where} row's menu`);
  }
  return wrong;
}

// Where the tall card's parts are, against the chat's visible area.
const tallNow = (page) =>
  page.evaluate(() => {
    const pane = document.querySelector(".rows");
    const view = pane.getBoundingClientRect();
    const card = document.querySelector("[data-ask-live]");
    if (card === null) {
      return null;
    }
    const r = card.getBoundingClientRect();
    const buttons = [...card.querySelectorAll(".actions button")];
    const rule = card.querySelector(".ask-rule");
    const block = card.querySelector(".ask-block");
    const seenIn = (el) => {
      const b = el.getBoundingClientRect();
      return b.top >= view.top - 1 && b.bottom <= view.bottom + 1;
    };
    return {
      top: r.top - view.top,
      bottom: r.bottom - view.bottom,
      height: r.height,
      view: view.height,
      buttons: buttons.map((b) => window.seen(b, b.textContent)).flat(),
      allButtons: buttons.every(seenIn),
      rule: rule === null ? null : seenIn(rule),
      ruleLines:
        rule === null
          ? 0
          : rule.clientHeight / parseFloat(getComputedStyle(rule).lineHeight),
      ruleScrolls: rule !== null && rule.scrollHeight > rule.clientHeight + 1,
      ruleText: rule?.textContent ?? "",
      line: parseFloat(getComputedStyle(block).lineHeight),
      foot: (rule ?? buttons[0]).getBoundingClientRect().top - view.top,
      scroll: pane.scrollTop,
      gap: pane.scrollHeight - pane.scrollTop - pane.clientHeight,
      pl1: document.querySelector(".waiting-line") !== null,
    };
  });
const scrollRows = async (page, top) => {
  await page.evaluate((y) => {
    document.querySelector(".rows").scrollTop = y;
  }, top);
  await page.waitForTimeout(200);
};

// NL5a (U3-85): a tall card opens at its top when the chat was at its end, or is opened with it waiting; elsewhere the chat keeps its place.
const tallOpens = (px) => async (page) => {
  const wrong = [];
  const atTop = async (what) => {
    await page.waitForTimeout(500);
    const now = await tallNow(page);
    if (now === null || Math.abs(now.top) > 1) {
      wrong.push(`${what}: the card's top is at ${now?.top}`);
    }
    if (now !== null && now.height <= now.view) {
      wrong.push(`${what}: the card isn't taller than the view`);
    }
  };
  await goTo(page, "running", px);
  await page.evaluate(() => window.tallAsk("80"));
  await atTop("live, at the end");
  await goTo(page, "ask-tall", px);
  await atTop("already waiting");
  await page.evaluate(() => window.openChat("c2"));
  await page.waitForTimeout(300);
  await page.evaluate(() => window.openChat("c1"));
  await atTop("opened again");
  for (const [how, run] of [
    ["Ctrl+J", () => page.keyboard.press("Control+j")],
    ["PL1's line", () => page.locator(".waiting-line").click()],
  ]) {
    await scrollRows(page, 0);
    await run();
    await atTop(how);
  }
  await goTo(page, "running", px);
  await scrollRows(page, 40);
  const was = await page.evaluate(
    () => document.querySelector(".rows").scrollTop,
  );
  await page.evaluate(() => window.tallAsk("80"));
  await page.waitForTimeout(500);
  const now = await page.evaluate(() => ({
    top: document.querySelector(".rows").scrollTop,
    pl1: document.querySelector(".waiting-line") !== null,
  }));
  if (Math.abs(now.top - was) > 1 || !now.pl1) {
    wrong.push(`scrolled up: ${JSON.stringify(now)}, was ${was}`);
  }
  await resize(page, 1440, 900);
  await goTo(page, "running", 14);
  await pushed(page, ASKED);
  await page.waitForTimeout(400);
  const short = await tallNow(page);
  if (short === null || short.gap > 32) {
    wrong.push(`a card that fits: ${short?.gap} from the end`);
  }
  return wrong;
};

// NL5a (U3-86, U3-87): scrolled from top to end, the buttons and the rule stay at the card's edge, and nothing is lost.
async function tallPinned(page) {
  const wrong = [];
  for (const [rule, boxed] of [
    ["1", false],
    ["80", true],
    ["word", true],
    ["none", null],
  ]) {
    await goTo(page, `ask-tall-${rule}`);
    const start = await tallNow(page);
    const end = start.scroll + start.height - start.view;
    for (const part of [0, 0.25, 0.5, 0.75, 1]) {
      await scrollRows(page, start.scroll + (end - start.scroll) * part);
      const now = await tallNow(page);
      const at = `rule ${rule}, at ${part}`;
      wrong.push(...say(at, now.buttons));
      if (now.rule === false) {
        wrong.push(`${at}: the rule isn't in view`);
      }
      if (boxed === true && (!now.ruleScrolls || now.ruleLines > 2.1)) {
        wrong.push(
          `${at}: the rule's box has ${now.ruleLines} lines, scrolls ${now.ruleScrolls}`,
        );
      }
      if (boxed === false && now.ruleScrolls) {
        wrong.push(`${at}: a short rule scrolls`);
      }
      if (boxed === null && now.rule !== null) {
        wrong.push(`${at}: a rule with none offered`);
      }
    }
    const clear = await page.evaluate(() => {
      const card = document.querySelector("[data-ask-live]");
      const blocks = [...card.querySelectorAll(".ask-block")];
      const last = blocks.at(-1).getBoundingClientRect();
      const foot = (
        card.querySelector(".ask-rule") ?? card.querySelector(".actions")
      ).getBoundingClientRect();
      return last.bottom <= foot.top + 1
        ? []
        : [`the command ends at ${last.bottom}, under ${foot.top}`];
    });
    wrong.push(...say(`rule ${rule}, at the end`, clear));
    if (boxed === true) {
      const box = page.locator(".ask-rule");
      const spot = await box.boundingBox();
      await page.mouse.move(spot.x + 40, spot.y + spot.height / 2);
      await page.mouse.wheel(0, 3000);
      await page.waitForTimeout(200);
      const atEnd = await box.evaluate(
        (el) => el.scrollTop + el.clientHeight >= el.scrollHeight - 1,
      );
      if (!atEnd) {
        wrong.push(`rule ${rule}: the wheel doesn't reach its end`);
      }
      await box.evaluate((el) => {
        el.scrollTop = 0;
      });
      for (let i = 0; i < 40; i++) {
        await page.keyboard.press("Tab");
        if (
          await box.evaluate(
            (el) =>
              document.activeElement === el ||
              el.contains(document.activeElement),
          )
        ) {
          break;
        }
      }
      await page.keyboard.press("End");
      await page.waitForTimeout(600);
      const byKey = await box.evaluate(
        (el) => el.scrollTop + el.clientHeight >= el.scrollHeight - 1,
      );
      if (!byKey) {
        wrong.push(`rule ${rule}: no key reaches its end`);
      }
      const words = await box.evaluate((el) => [
        el.scrollWidth > el.clientWidth + 1,
        el.textContent.includes("\u202e"),
      ]);
      if (words[0] || words[1]) {
        wrong.push(`rule ${rule}: cut or unescaped`);
      }
    }
  }
  for (const part of [0, 0.5, 1]) {
    await goTo(page, "ask-tall");
    const sent = asks(page);
    const now = await tallNow(page);
    await scrollRows(page, now.scroll + (now.height - now.view) * part);
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press("y");
    await page.waitForTimeout(150);
    if (sent("permission.answer") !== 1) {
      wrong.push(`y at ${part} sent ${sent("permission.answer")}`);
    }
  }
  return wrong;
}

// NL4, NL5a (U3-87): a long word in the reason (the card keeps 200 characters of it) and one of 1,000 in the rule wrap inside the card, its buttons pinned (14 px) or not (28 px).
async function tallWords(page) {
  const wrong = [];
  for (const [px, pinned] of [
    [14, true],
    [28, false],
  ]) {
    await goTo(page, "ask-tall-word", px);
    const now = await tallNow(page);
    if (now.allButtons !== pinned) {
      wrong.push(`at ${px}: buttons in view is ${now.allButtons}`);
    }
    wrong.push(
      ...say(
        `at ${px}`,
        await page.evaluate(() => {
          const card = document.querySelector("[data-ask-live]");
          const edge = card.getBoundingClientRect();
          const text = document.createRange();
          text.selectNodeContents(card);
          const out = [...text.getClientRects()].filter(
            (r) => r.right > edge.right + 1 || r.left < edge.left - 1,
          );
          return [
            ...(card.textContent.match(/w{150,}/g)?.length === 2
              ? []
              : ["the two long words aren't both there"]),
            ...(out.length > 0 ? [`${out.length} pieces of text run out`] : []),
            ...[
              card,
              ...card.querySelectorAll(".ask-rule"),
              document.querySelector(".rows"),
            ]
              .filter((el) => el.scrollWidth > el.clientWidth + 1)
              .map((el) => `${el.className} scrolls sideways`),
          ];
        }),
      ),
    );
  }
  return wrong;
}

// How many pixels differ between two pictures of the same size.
const pixelsApart = (page, a, b) =>
  page.evaluate(
    async (pair) => {
      const [x, y] = await Promise.all(
        pair.map(async (data) => {
          const img = new Image();
          img.src = `data:image/png;base64,${data}`;
          await img.decode();
          const canvas = new OffscreenCanvas(img.width, img.height);
          const to = canvas.getContext("2d");
          to.drawImage(img, 0, 0);
          return new Uint32Array(
            to.getImageData(0, 0, img.width, img.height).data.buffer,
          );
        }),
      );
      return x.filter((v, i) => v !== y[i]).length;
    },
    [a.toString("base64"), b.toString("base64")],
  );

// NL5a, N2 (U3-86): from the pinned part's top to the list's bottom edge, hiding the rest of the card changes nothing, so none of it shows there; Edge may redraw a pixel of a button's round corner.
async function tallClear(page) {
  const wrong = [];
  for (const rule of ["1", "80", "none"]) {
    await goTo(page, `ask-tall-${rule}`);
    const start = await tallNow(page);
    const end = start.scroll + start.height - start.view;
    for (const [where, top] of [
      ["the top", start.scroll],
      ["the middle", (start.scroll + end) / 2],
      ["the end", end],
    ]) {
      await scrollRows(page, top);
      const at = `rule ${rule}, at ${where}`;
      const box = await page.evaluate(() => {
        const view = document.querySelector(".rows").getBoundingClientRect();
        const card = document.querySelector("[data-ask-live]");
        const foot = card.querySelector(".ask-foot").getBoundingClientRect();
        const { left, width } = card.getBoundingClientRect();
        return { left, width, top: view.top, foot: foot.top, end: view.bottom };
      });
      const look = (from, to) =>
        page.screenshot({
          clip: { x: box.left, y: from, width: box.width, height: to - from },
          animations: "disabled",
          caret: "hide",
        });
      const both = async () => [
        await look(box.top, box.foot),
        await look(box.foot, box.end),
      ];
      const shown = await both();
      await page.evaluate(() => {
        const foot = document.querySelector("[data-ask-live] .ask-foot");
        for (
          let el = foot;
          !el.matches("[data-ask-live]");
          el = el.parentElement
        ) {
          for (const other of el.parentElement.children) {
            if (other !== el) {
              other.style.visibility = "hidden";
            }
          }
        }
      });
      const hidden = await both();
      await page.evaluate(() => {
        for (const el of document.querySelectorAll("[data-ask-live] *")) {
          el.style.visibility = "";
        }
      });
      if ((await pixelsApart(page, shown[0], hidden[0])) < 100) {
        wrong.push(
          `${at}: hiding the command changes nothing above the buttons`,
        );
      }
      if ((await pixelsApart(page, shown[1], hidden[1])) > 4) {
        wrong.push(`${at}: the card shows through or below the buttons`);
      }
    }
  }
  return wrong;
}

// NL5a (U3-88): pinned while four lines are left for the reason and the command, and not at all below that.
async function fourLines(page) {
  const wrong = [];
  for (const rule of ["1", "80", "word", "none"]) {
    await resize(page, 720, 700);
    await goTo(page, `ask-tall-${rule}`);
    let edge = null;
    for (let h = 700; h >= 200; h -= edge === null ? 10 : 1) {
      await page.setViewportSize({ width: 720, height: h });
      await page.waitForTimeout(40);
      const now = await tallNow(page);
      if (now === null) {
        wrong.push(`rule ${rule}: no card at ${h}`);
        break;
      }
      const start = now.top + now.scroll;
      await scrollRows(page, now.scroll + now.top);
      const at = await tallNow(page);
      const pinned = at.allButtons;
      if (!pinned) {
        if (edge === null && h < 690) {
          edge = h;
          h += 11;
          continue;
        }
        const room = at.view - (at.height - at.foot + at.top);
        if (room > 5 * at.line) {
          wrong.push(`rule ${rule} at ${h}: not pinned with ${room} left`);
        }
        break;
      }
      const room = at.foot;
      if (room < 3 * at.line) {
        wrong.push(`rule ${rule} at ${h}: pinned with ${room} left`);
        break;
      }
      if (start === undefined) {
        break;
      }
    }
    if (edge === null) {
      wrong.push(`rule ${rule}: never unpinned down to 200`);
      continue;
    }
    await scrollRows(page, 1e7);
    wrong.push(
      ...say(
        `rule ${rule}, below the edge`,
        await cardButtonsSeen(page, "[data-ask-live]"),
      ),
    );
  }
  await resize(page, 720, 480);
  await goTo(page, "ask-tall", 28);
  const small = await tallNow(page);
  await scrollRows(page, small.scroll + small.top);
  if ((await tallNow(page)).allButtons) {
    wrong.push("at SMALL the buttons are pinned");
  }
  return wrong;
}

// NL5a, N3 (U3-89): with the card pinned, things around it change and neither the focus nor the line at the top moves.
async function tallWhile(page) {
  const wrong = [];
  const deny = page.locator("[data-ask-live] .actions button").last();
  const CHANGES = {
    "eight lines typed": () =>
      page.locator(BOX).evaluate((el, text) => {
        const set = Object.getOwnPropertyDescriptor(
          HTMLTextAreaElement.prototype,
          "value",
        ).set;
        set.call(el, text);
        el.dispatchEvent(new Event("input", { bubbles: true }));
      }, lines(8)),
    "a message queued": () =>
      page.evaluate(() => {
        window.pushToApp("chat.queueChanged", {
          chatId: "c1",
          pending: [
            {
              queueId: "z1",
              spans: [{ text: "one waiting message", origin: "typed" }],
            },
          ],
          returned: [],
        });
      }),
    "a taller window": () => resize(page, 720, 2400),
    "a lower window": () => resize(page, 720, 300),
    "text doubled": () => textSize(page, 28),
  };
  for (const [what, run] of Object.entries(CHANGES)) {
    const sent = asks(page);
    await resize(page, 720, 480);
    await goTo(page, "ask-tall");
    await deny.evaluate((el) => {
      el.focus({ preventScroll: true });
    });
    const before = await tallNow(page);
    await page.evaluate(() => window.takeMoves?.());
    await run();
    await page.waitForTimeout(400);
    const now = await tallNow(page);
    if (!(await deny.evaluate((el) => el === document.activeElement))) {
      wrong.push(`${what}: Deny lost the focus`);
    }
    if (sent("permission.answer") !== 0) {
      wrong.push(`${what}: answered`);
    }
    if (now.height > now.view && Math.abs(now.top - before.top) > 1) {
      wrong.push(`${what}: the top went from ${before.top} to ${now.top}`);
    }
    const moves = await page.evaluate(() => window.takeMoves?.() ?? []);
    if (moves.length > 0) {
      wrong.push(`${what}: ${moves.map((m) => m.el).join()} moved`);
    }
  }
  await resize(page, 720, 480);
  await goTo(page, "ask-tall");
  await pushed(page, {
    type: "permissionAnswered",
    askId: "tall1",
    answer: "allowOnce",
  });
  await pushed(page, {
    type: "messageStarted",
    messageId: "after",
    role: "model",
  });
  for (let i = 0; i < 30; i++) {
    await pushed(page, {
      type: "textDelta",
      messageId: "after",
      partIndex: 0,
      text: `line ${i}\n\n`,
    });
  }
  await page.waitForTimeout(400);
  const gap = await page.evaluate(() => {
    const el = document.querySelector(".rows");
    return el.scrollHeight - el.scrollTop - el.clientHeight;
  });
  if (gap > 32) {
    wrong.push(`after the answer the chat is ${gap} from its end`);
  }
  return wrong;
}

// NL6 (U3-90): code, tables and diffs scroll in their own box, by key too; words, paths and links wrap; nothing else scrolls sideways.
async function longContent(page) {
  await page.evaluate((word) => {
    window.pushToApp("chat.stateChanged", {
      chatId: "c1",
      state: "running",
      lastSeq: 900,
      pendingAsk: false,
      title: word,
    });
  }, "unbroken".repeat(38));
  await scrollRows(page, 1e7);
  const wrong = [];
  const look = async (what) => {
    wrong.push(
      ...say(
        what,
        await page.evaluate(() => {
          const bad = window.fits();
          for (const el of document.querySelectorAll(".main *")) {
            const css = getComputedStyle(el);
            if (
              el.scrollWidth > el.clientWidth + 1 &&
              el.clientWidth > 0 &&
              /auto|scroll/.test(css.overflowX) &&
              el.closest(
                "pre, .table-scroll, .md-table, .diff, table, .tool-detail, .review-diff, textarea",
              ) === null &&
              el.querySelector(":scope > table") === null
            ) {
              bad.push(`${el.className || el.tagName} scrolls sideways`);
            }
          }
          for (const el of document.querySelectorAll(
            ".main pre, .main .md table",
          )) {
            const box = el.matches("table") ? el.parentElement : el;
            if (
              box.scrollWidth > box.clientWidth + 1 &&
              box.tabIndex < 0 &&
              box.querySelector("button, a") === null
            ) {
              box.focus();
            }
          }
          return bad;
        }),
      ),
    );
  };
  await look("the end");
  await scrollRows(page, 0);
  await look("the top");
  const seen = await page.evaluate(() => {
    const text = document.querySelector(".main").textContent;
    return ["A word:", "A path:", "A link:"].filter((t) => !text.includes(t));
  });
  await scrollRows(page, 300);
  const later = await page.evaluate(() =>
    document.querySelector(".main").textContent.includes("A link:"),
  );
  return seen.length > 0 && !later
    ? [...wrong, "the answer isn't drawn"]
    : wrong;
}

// FD1, FD4, N2 (U3-96): the dot is left of a cut title, neutral, 3:1 against each row it can lie on, and changes no row's height.
const dotLooks = (forced) => async (page) => {
  const rowHeight = () =>
    page
      .locator('[data-chat="c2"]')
      .evaluate((el) => el.getBoundingClientRect().height);
  const live = (state, seq, o = {}) =>
    page.evaluate(
      ([s, n, more]) => {
        window.pushToApp("chat.stateChanged", {
          chatId: "c2",
          state: s,
          lastSeq: n,
          pendingAsk: false,
          title: "a long title ".repeat(16).slice(0, 200),
          ...more,
        });
      },
      [state, seq, o],
    );
  if ((await sideNow(page)) === "hidden") {
    await slideOver(page);
  }
  await live("idle", 900);
  await page.waitForTimeout(150);
  const plain = await rowHeight();
  await live("running", 901);
  await live("idle", 902);
  await page.waitForTimeout(150);
  const wrong = [];
  if (Math.abs((await rowHeight()) - plain) > 0.5 && plain > 0) {
    wrong.push(`the row went from ${plain} to ${await rowHeight()}`);
  }
  const look = async (what) =>
    wrong.push(
      ...say(
        what,
        await page.evaluate((f) => {
          const row = document.querySelector('[data-chat="c2"]');
          const dot = row.querySelector(".finished-dot");
          const title = row.querySelector(".chat-title");
          if (dot === null) {
            return ["no dot"];
          }
          const [d, t] = [dot, title].map((el) => el.getBoundingClientRect());
          const rgb = (c) =>
            c
              .match(/[\d.]+/g)
              .slice(0, 3)
              .map(Number);
          const light = (c) => {
            const [r, g, b] = rgb(c).map((v) => {
              const x = v / 255;
              return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
            });
            return 0.2126 * r + 0.7152 * g + 0.0722 * b;
          };
          let back = dot;
          while (
            /rgba\(.*, 0\)|transparent/.test(
              getComputedStyle(back).backgroundColor,
            )
          ) {
            back = back.parentElement;
          }
          const css = getComputedStyle(dot);
          const colour = css.borderLeftColor;
          const [a, b] = [
            light(colour),
            light(getComputedStyle(back).backgroundColor),
          ].sort((x, y) => y - x);
          const ratio = (a + 0.05) / (b + 0.05);
          return [
            ...window.seen(dot, "the dot"),
            ...(d.right < t.left ? [] : [`it touches the title: ${d.right}`]),
            ...(title.scrollWidth > title.clientWidth
              ? []
              : ["the title isn't cut"]),
            ...(ratio >= 3 ? [] : [`${ratio.toFixed(2)}:1`]),
            ...(!f && colour === window.tokenColour("--accent")
              ? ["it has the accent's colour"]
              : []),
            ...(row.querySelector(".state") === null
              ? []
              : ["a pill beside the dot"]),
          ];
        }, forced),
      ),
    );
  await look("resting");
  await page.locator('[data-chat="c2"] .chat-row').hover();
  await look("hovered");
  await live("stopped", 903);
  await page.waitForTimeout(100);
  if ((await page.locator('[data-chat="c2"] .finished-dot').count()) > 0) {
    wrong.push("a dot beside the stopped pill");
  }
  return wrong;
};

// IC3, IC4 (U3-42, 46, 49 for the sidebar): narrow it slides in over 200 ms and closes at once; a row in its first frame acts once.
const slideMoves = (reduced) => async (page) => {
  await watchMoves(page);
  await page.evaluate((on) => {
    window.everyMove = on;
  }, reduced);
  const wrong = [
    ...(await movesOf(
      page,
      "sliding in",
      reduced ? 0 : 1,
      () => page.keyboard.press("Control+b"),
      200,
    )),
    ...(await movesOf(page, "closing", 0, () => page.keyboard.press("Escape"))),
  ];
  await page.keyboard.press("Control+b");
  const got = await page.evaluate(
    () =>
      new Promise((done) => {
        const row = document.querySelector('[data-chat="c2"] .chat-row');
        row.click();
        requestAnimationFrame(() => {
          done([
            document.querySelector(".sidebar") === null,
            document.querySelector(".main").inert,
          ]);
        });
      }),
  );
  return got[0] && !got[1] ? wrong : [...wrong, "a press while it slides in"];
};

// M5 (m5-memory-view-tests.md): the four sizes of its cases, and what every state must keep in view.
const MEMORY_SIZES = [
  [720, 480, 14],
  [1000, 700, 14],
  [1440, 900, 14],
  [720, 480, 28],
];
const MEMORY_STATES = [
  ["memory-list", ["Back"]],
  ["memory-user", ["Back"]],
  ["memory-deep", ["Back"]],
  ["memory-marks", ["Back"]],
  ["memory-one", ["Back"]],
  ["memory-version", ["Back"]],
  ["memory-deleted", ["Back"]],
  ["memory-empty", ["Back"]],
  ["memory-held", ["Back", "Undo the change"]],
  ["memory-held-problems", ["Back", "Undo the change"]],
  ["memory-held-unexpected", ["Back", "Undo the change"]],
  ["memory-held-first", ["Back", "Start memory fresh"]],
  ["memory-absent", ["Back", "Undo the change"]],
  ["memory-foreign", ["Back", "Undo the change"]],
  ["memory-diff", ["Back", "Undo the change"]],
  ["memory-broken", ["Back", "Check again", "Start memory fresh"]],
  ["memory-broken-problems", ["Back", "Check again", "Start memory fresh"]],
  ["memory-broken-extra", ["Back", "Check again"]],
  ["memory-broken-link", ["Back", "Check again"]],
  ["memory-broken-shared", ["Back", "Check again"]],
  ["memory-broken-cut", ["Back", "Check again"]],
  ["memory-restore-blank", ["Back", "Restore", "Discard changes"]],
  ["memory-failed", ["Back"]],
  ["memory-failed-form", ["Back", "Save"]],
  ["memory-undo", ["Cancel", "Undo the change"], "dialog[open]"],
  ["memory-fresh", ["Cancel", "Start fresh"], "dialog[open]"],
  ["memory-drafts", ["Back"]],
  ["memory-add", ["Back", "Save"]],
  ["memory-edit", ["Back", "Save"]],
  ["memory-refused", ["Back", "Save"]],
  ["memory-changed", ["Back", "Save"]],
  ["memory-form-held", ["Back", "Save"]],
  ["memory-restore", ["Back", "Restore"]],
  ["memory-restore-exists", ["Back", "Restore"]],
  ["memory-links", ["Back", "Save"]],
  ["memory-move", ["Back", "Save"]],
  ["memory-arrange", ["Back", "Save"]],
  ["memory-group", ["Back", "Save"]],
  ["memory-picker", ["Cancel"], "dialog[open]"],
  ["memory-delete", ["Cancel", "Delete"], "dialog[open]"],
];
const eachMemorySize = async (page, run, sizes = MEMORY_SIZES) => {
  const wrong = [];
  for (const [w, h, px] of sizes) {
    await resize(page, w, h);
    wrong.push(...say(`${w}x${h} at ${px}`, await run(px, w, h)));
  }
  return wrong;
};
const memoryAt = async (page, s, px) => {
  await goTo(page, s, px);
  await page.waitForTimeout(400);
};
const scrollMemory = async (page, to) => {
  await page.evaluate((y) => {
    window.settingsView().scrollTop = y;
  }, to);
  await page.waitForTimeout(150);
};
const placeOf = (page, selector) =>
  page.evaluate((q) => {
    const r = document.querySelector(q)?.getBoundingClientRect();
    return r === undefined ? null : [r.left, r.top, r.right, r.bottom];
  }, selector);
const sameSpot = (a, b) =>
  a !== null && b !== null && a.every((x, i) => Math.abs(x - b[i]) <= 1);

// KB8, LO1, LO2 (T-M5-102, 186): sideways, buttons whole and apart, the ways out in view, and room for the content.
function memoryHolds([names, inside]) {
  const wrong = window.fits();
  const root = document.querySelector(inside ?? ".memory");
  for (const el of root.querySelectorAll("*")) {
    if (
      el.scrollWidth > el.clientWidth + 1 &&
      getComputedStyle(el).overflowX !== "visible" &&
      el.closest(".sr-only, .memory-body pre, .memory-body .md-table") === null
    ) {
      wrong.push(
        `${el.className || el.tagName} scrolls sideways: ${el.scrollWidth} in ${el.clientWidth}`,
      );
    }
  }
  const areas = [root, ...root.querySelectorAll(".settings-scroll")].map(
    (area) =>
      [...area.querySelectorAll("button")]
        .filter(
          (b) =>
            b.closest(".settings-scroll, .save-bar, .page-top, dialog") ===
            (area.matches(".settings-scroll")
              ? area
              : b.closest(".save-bar, .page-top, dialog")),
        )
        .map((b) => {
          const r = b.getBoundingClientRect();
          const list = b.closest(".memory-picks")?.getBoundingClientRect();
          const [top, bottom] = [
            Math.max(r.top, list?.top ?? r.top),
            Math.min(r.bottom, list?.bottom ?? r.bottom),
          ];
          return [
            b,
            { left: r.left, right: r.right, width: r.width, top, bottom },
          ];
        })
        .filter(([, r]) => r.width > 0 && r.bottom > r.top)
        .sort(([, a], [, b]) => a.top - b.top),
  );
  for (const all of areas) {
    all.forEach(([b, r], i) => {
      for (let j = i + 1; j < all.length && all[j][1].top < r.bottom - 1; j++) {
        const o = all[j][1];
        if (o.left < r.right - 1 && r.left < o.right - 1) {
          wrong.push(
            `"${b.textContent.slice(0, 20)}" covers "${all[j][0].textContent.slice(0, 20)}"`,
          );
        }
      }
    });
  }
  for (const name of names) {
    wrong.push(...window.seen(window.byName(name, root), name));
  }
  if (inside === undefined) {
    const room = window.settingsView().getBoundingClientRect().height;
    if (room < 180) {
      wrong.push(`${room} px left for the content`);
    }
  }
  return wrong;
}

const memoryFits = async (page) => {
  const wrong = [];
  const { width, height } = page.viewportSize();
  const px = await page.evaluate(() =>
    parseFloat(getComputedStyle(document.documentElement).fontSize),
  );
  for (const [state, names, inside] of MEMORY_STATES) {
    await memoryAt(page, state, px);
    for (const end of inside === undefined ? [0, 1e7] : [0]) {
      await scrollMemory(page, end);
      wrong.push(
        ...say(
          `${width}x${height} at ${px}, ${state}, ${end === 0 ? "top" : "end"}`,
          await page.evaluate(memoryHolds, [names, inside]),
        ),
      );
    }
  }
  return [...new Set(wrong)];
};

// Every visible character inside the block's width, no height hidden, and only the text and its escapes in it.
function writtenWraps() {
  const pre = document.querySelector(".memory-written");
  if (pre === null) {
    return ["no as-written block"];
  }
  const wrong = [];
  const box = pre.getBoundingClientRect();
  const out = [];
  const walk = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) {
    for (const { index } of walk.currentNode.data.matchAll(/\S/g)) {
      const range = document.createRange();
      range.setStart(walk.currentNode, index);
      range.setEnd(walk.currentNode, index + 1);
      const r = range.getBoundingClientRect();
      if (r.left < box.left - 1 || r.right > box.right + 1) {
        out.push(index);
      }
    }
  }
  if (out.length > 0 || pre.scrollWidth > pre.clientWidth) {
    wrong.push(`as written: ${out.length} characters past the block's sides`);
  }
  if (pre.scrollHeight > pre.clientHeight + 1) {
    wrong.push("as written: the block hides lines");
  }
  if (!/x{400}/.test(pre.textContent) || !pre.textContent.includes("+ signs")) {
    wrong.push("as written: a long line isn't whole");
  }
  if ([...pre.querySelectorAll("*")].some((el) => !el.matches(".esc"))) {
    wrong.push("as written: more than the text in the block");
  }
  const view = window.settingsView();
  view.scrollTop = 1e7;
  if (
    pre.getBoundingClientRect().bottom > view.getBoundingClientRect().bottom
  ) {
    wrong.push("as written: its end can't be reached");
  }
  return wrong;
}

// KB8, ES6 (T-M5-102): the block wraps, and the ways in from a closed sidebar.
const memoryNarrow = (page) =>
  eachMemorySize(
    page,
    async (px) => {
      const wrong = [];
      await memoryAt(page, "memory-version", px);
      wrong.push(...(await page.evaluate(writtenWraps)));
      wrong.push(...(await isSide(page, "at first", "hidden")));
      await slideOver(page);
      for (const button of [".group-memory", ".memory-open"]) {
        await page.locator(button).first().scrollIntoViewIfNeeded();
        wrong.push(
          ...(await page.evaluate(
            (q) => window.seen(document.querySelector(q), q),
            button,
          )),
        );
      }
      return wrong;
    },
    [
      [720, 480, 14],
      [720, 480, 28],
    ],
  );

// KB8 (T-M5-102): the two boxes that may scroll sideways, by keyboard alone, and the same body as written.
const memoryBoxes = (page) =>
  eachMemorySize(
    page,
    async (px) => {
      const wrong = [];
      await memoryAt(page, "memory-one", px);
      for (const q of ["pre", ".md-table"]) {
        const box = page.locator(`.memory-body ${q}`).last();
        const at = () =>
          box.evaluate((el) => ({
            left: el.scrollLeft,
            cut: el.scrollWidth > el.clientWidth + 1,
            bar: el.offsetHeight - el.clientHeight,
            on: document.activeElement === el,
            ring:
              getComputedStyle(el).outlineStyle !== "none" &&
              parseFloat(getComputedStyle(el).outlineWidth) > 0,
          }));
        if (!(await at()).cut) {
          wrong.push(`${q} doesn't scroll in its own box`);
          continue;
        }
        await page.locator(".page-strip .back").focus();
        for (let i = 0; i < 40 && !(await at()).on; i++) {
          await page.keyboard.press("Tab");
        }
        await page.waitForTimeout(400);
        for (let i = 0; i < 4; i++) {
          await page.keyboard.press("ArrowRight");
        }
        for (let i = 0; i < 30 && (await at()).left === 0; i++) {
          await page.waitForTimeout(100);
        }
        const { left, bar, on, ring } = await at();
        wrong.push(
          ...(on ? [] : [`${q}: Tab doesn't reach it`]),
          ...(ring ? [] : [`${q}: no focus ring`]),
          ...(left > 0 ? [] : [`${q}: the arrow keys don't scroll it`]),
          ...(bar > 2 ? [] : [`${q}: nothing shows that it is cut`]),
        );
      }
      wrong.push(...(await page.evaluate(() => window.fits())));
      await page
        .locator(".memory-switch button", { hasText: "As written" })
        .click();
      wrong.push(...(await page.evaluate(writtenWraps)));
      wrong.push(...(await page.evaluate(memoryHolds, [["Back"]])));
      return wrong;
    },
    [
      [720, 480, 14],
      [720, 480, 28],
    ],
  );

// LO1 (T-M5-185): one column for the header, the content and the bar, and only the content moves.
const memoryColumn = (page) =>
  eachMemorySize(page, async (px) => {
    const wrong = [];
    for (const state of [
      "memory-list",
      "memory-one",
      "memory-held",
      "memory-edit",
      "memory-links",
    ]) {
      await memoryAt(page, state, px);
      const edges = await page.evaluate(() =>
        [
          ".page-strip .settings-head-inner",
          ".page-strip .back",
          ".memory-title",
          ".settings-inner",
          ".save-bar-inner",
        ].flatMap((q) => {
          const el = document.querySelector(q);
          if (el === null || el.getClientRects().length === 0) {
            return [];
          }
          const range = el.getBoundingClientRect();
          const css = getComputedStyle(el);
          return [
            [
              q,
              range.left + parseFloat(css.paddingLeft),
              range.right - parseFloat(css.paddingRight),
            ],
          ];
        }),
      );
      const [, left, right] = edges.find(([q]) => q === ".settings-inner");
      for (const [q, a, b] of edges) {
        if (
          Math.abs(a - left) > 1 ||
          (q.endsWith("inner") && Math.abs(b - right) > 1)
        ) {
          wrong.push(
            `${state}, ${q}: ${a} to ${b}, content ${left} to ${right}`,
          );
        }
      }
      const fixed = [".page-strip .back", ".save-bar"];
      const before = await Promise.all(fixed.map((q) => placeOf(page, q)));
      await scrollMemory(page, 1e7);
      const after = await Promise.all(fixed.map((q) => placeOf(page, q)));
      fixed.forEach((q, i) => {
        if (before[i] !== null && !sameSpot(before[i], after[i])) {
          wrong.push(`${state}: ${q} moved, ${before[i]} to ${after[i]}`);
        }
      });
    }
    return wrong;
  });

// LO7, HC7, KB3 (T-M5-187): what scrolls away under 600 px, and what the bar and the dialogs keep.
const memoryLow = (page) =>
  eachMemorySize(
    page,
    async (px, w, h) => {
      const wrong = [];
      const low = h < 600;
      for (const state of [
        "memory-list",
        "memory-one",
        "memory-version",
        "memory-edit",
      ]) {
        await memoryAt(page, state, px);
        await scrollMemory(page, 1e7);
        wrong.push(
          ...say(
            state,
            await page.evaluate((away) => {
              const found = window.seen(
                window.byName("Back", document.querySelector(".memory")),
                "Back",
              );
              const h1 = document.querySelector(".memory h1");
              const gone =
                window.seen(h1, "").length > 0 &&
                h1.getBoundingClientRect().bottom <=
                  window.settingsView().getBoundingClientRect().top + 1;
              if (gone !== away) {
                found.push(`the heading is ${gone ? "gone" : "in place"}`);
              }
              const line = document.querySelector(".memory-version-line");
              return line === null
                ? found
                : [...found, ...window.seen(line, "the version's line")];
            }, low),
          ),
        );
      }
      await memoryAt(page, "memory-undo", px);
      wrong.push(
        ...(await page.evaluate((away) => {
          const found = [];
          const above = document.querySelector(".memory-above-undo");
          const text = above?.textContent ?? "";
          const shown = above !== null && above.getClientRects().length > 0;
          if (text === "" || shown === away) {
            found.push(`the line above Undo is ${shown ? "there" : "gone"}`);
          }
          const said = document.querySelector("dialog[open] p");
          if (said === null || said.getClientRects().length === 0) {
            found.push("the undo dialog has no text");
          }
          return found;
        }, low)),
      );
      for (const state of ["memory-undo", "memory-fresh", "memory-delete"]) {
        await memoryAt(page, state, px);
        wrong.push(
          ...say(
            state,
            await page.evaluate((away) => {
              const box = document.querySelector("dialog[open]");
              const head = box.querySelector("h1, h2");
              const by = document.getElementById(
                box.getAttribute("aria-labelledby"),
              );
              const name = by?.textContent ?? box.getAttribute("aria-label");
              const found =
                head !== null && name === head.textContent
                  ? []
                  : [`the dialog's name is ${name}`];
              const scroller = [box, ...box.querySelectorAll("*")].find(
                (el) =>
                  el.scrollHeight > el.clientHeight + 1 &&
                  /auto|scroll/.test(getComputedStyle(el).overflowY),
              );
              const before = head.getBoundingClientRect().top;
              if (scroller !== undefined) {
                scroller.scrollTop = 1e6;
                const moved = before - head.getBoundingClientRect().top;
                if (away && Math.abs(moved - scroller.scrollTop) > 1) {
                  found.push(`the heading stays: ${moved}`);
                }
              }
              for (const b of box.querySelectorAll(".actions button")) {
                found.push(...window.seen(b, b.textContent));
              }
              return found;
            }, low),
          ),
        );
      }
      return wrong;
    },
    [
      [1000, 599, 14],
      [720, 480, 28],
      [1000, 600, 14],
    ],
  );

// LO8 (T-M5-188): a dialog grows with the text, and keeps a margin in a small window.
const memoryDialogs = (page) =>
  eachMemorySize(
    page,
    async (px, w, h) => {
      const wrong = [];
      for (const state of ["memory-undo", "memory-fresh", "memory-delete"]) {
        await memoryAt(page, state, px);
        const [left, top, right, bottom] = await placeOf(page, "dialog[open]");
        const wide = right - left;
        if (w === 1440 && Math.abs(wide - 31.43 * px) > 1) {
          wrong.push(`${state} is ${wide} wide, not ${31.43 * px}`);
        }
        if (left < 4 || top < 4 || right > w - 4 || bottom > h - 4) {
          wrong.push(`${state} at ${[left, top, right, bottom]}`);
        }
      }
      return wrong;
    },
    [
      [1440, 900, 14],
      [1440, 900, 28],
      [720, 480, 14],
      [720, 480, 28],
    ],
  );

// LO4 (T-M5-189): twelve levels, each further in, in smaller steps after the sixth.
const memoryDeep = (page) =>
  eachMemorySize(page, async (px) => {
    await memoryAt(page, "memory-deep", px);
    await page
      .locator('[aria-level="12"] > .tree-row')
      .scrollIntoViewIfNeeded();
    return page.evaluate(() => {
      const at = [...document.querySelectorAll(".tree-main")]
        .slice(0, 12)
        .map((el) => el.getBoundingClientRect().left);
      const steps = at.slice(1).map((x, i) => x - at[i]);
      const wrong = steps.every((x) => x > 0) ? [] : [`steps ${steps}`];
      if (Math.max(...steps.slice(5)) >= Math.min(...steps.slice(0, 5))) {
        wrong.push(`steps after the sixth level: ${steps}`);
      }
      const last = document.querySelector('[aria-level="12"] .memory-name');
      return [
        ...wrong,
        ...window.seen(last, "the last title"),
        ...window.fits(),
      ];
    });
  });

// LO3, ES9 (T-M5-190): only Out of date has an edge, the rest is muted, and no title takes a mark's place.
const memoryMarks = (page) =>
  eachMemorySize(page, async (px, w) => {
    await memoryAt(page, "memory-marks", px);
    return page.evaluate((wide) => {
      const wrong = [];
      const look = (el) => {
        const css = getComputedStyle(el);
        return [css.color, css.fontSize, css.borderTopWidth].join();
      };
      const muted = window.tokenColour("--muted");
      const rows = [...document.querySelectorAll(".tree-row")];
      if (document.querySelector(".memory-mark.stale") === null) {
        wrong.push("nothing is out of date, so this proves nothing");
      }
      for (const row of rows) {
        const name = row.querySelector(".memory-name");
        const marks = [...row.querySelectorAll(".memory-mark")];
        const t = name.getBoundingClientRect();
        for (const mark of marks) {
          const m = mark.getBoundingClientRect();
          const what = `${name.textContent.slice(0, 12)}, ${mark.textContent}`;
          const css = getComputedStyle(mark);
          const edge = css.borderTopWidth !== "0px";
          const stale = mark.classList.contains("stale");
          if (edge !== stale || (!stale && css.color !== muted)) {
            wrong.push(`${what}: edge ${edge}, ${css.color}`);
          }
          if (look(mark) === look(name)) {
            wrong.push(`${what}: looks like the title`);
          }
          const under = m.top >= t.bottom - 1;
          if (!under && m.left < t.right) {
            wrong.push(`${what}: the title reaches it`);
          }
          const long = name.textContent.length === 80;
          if (wide < 1440 && long && !under) {
            wrong.push(`${what}: not under a long title`);
          }
          if (wide >= 1000 && !long && under) {
            wrong.push(`${what}: under a short title`);
          }
        }
      }
      return wrong;
    }, w);
  });

// HC5, HC7 (T-M5-171, 172): problems that arrive don't move what is read, and one press reaches Accept.
async function memoryCard(page) {
  const wrong = [];
  await memoryAt(page, "memory-held-late", 14);
  const fourth = page.locator(".memory-change").nth(3);
  await fourth.evaluate((el) => {
    el.scrollIntoView({ block: "center" });
  });
  await page.waitForTimeout(200);
  const before = await fourth.boundingBox();
  await page.evaluate(() => {
    window.memoryWorld.endCheck();
  });
  await page.waitForTimeout(400);
  const after = await fourth.boundingBox();
  if (Math.abs(before.y - after.y) > 1) {
    wrong.push(`the fourth change moved from ${before.y} to ${after.y}`);
  }
  if ((await page.locator(".memory-block li").count()) === 0) {
    wrong.push("no problem arrived, so this proves nothing");
  }
  for (const [w, h, px] of [
    [1000, 700, 14],
    [720, 480, 28],
  ]) {
    await resize(page, w, h);
    await memoryAt(page, "memory-held", px);
    const undo = () =>
      page.evaluate(() =>
        window.seen(
          window.byName("Undo the change", document.querySelector(".save-bar")),
          "Undo",
        ),
      );
    wrong.push(...(await undo()));
    await pressed(page, "Go to the end of the change").click();
    await page.waitForTimeout(300);
    wrong.push(
      ...say(`${w}x${h} at ${px}, after the press`, [
        ...(await undo()),
        ...(await page.evaluate(() =>
          window.seen(document.querySelector("[data-accept]"), "Accept"),
        )),
        ...((await pressed(page, "Go to the end of the change").count()) === 0
          ? []
          : ["the button is still there"]),
      ]),
    );
  }
  return wrong;
}

// HC4, KB6 (T-M5-173): wrapped lines stay out of the sign's column, and a long change is drawn whole.
const memoryDiff = (page) =>
  eachMemorySize(page, async (px) => {
    await memoryAt(page, "memory-diff", px);
    const wrong = await page.evaluate(() => {
      const found = [];
      let wraps = 0;
      const first = [];
      const rest = [];
      for (const row of document.querySelectorAll(".memory-diff > span")) {
        const range = document.createRange();
        const texts = [];
        const walk = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
        while (walk.nextNode()) {
          texts.push(walk.currentNode);
        }
        range.setStart(texts[0], Math.min(2, texts[0].length));
        range.setEnd(texts.at(-1), texts.at(-1).length);
        const lines = new Map();
        for (const r of range.getClientRects()) {
          if (r.width > 0) {
            const y = Math.round(r.top);
            lines.set(y, Math.min(lines.get(y) ?? Infinity, r.left));
          }
        }
        const [start, ...others] = [...lines].sort(([a], [b]) => a - b);
        if (start !== undefined) {
          first.push(start[1]);
          rest.push(...others.map(([, x]) => x));
          wraps += others.length;
        }
      }
      if (wraps === 0) {
        found.push("nothing wraps, so this proves nothing");
      }
      if (Math.min(...rest) <= Math.max(...first)) {
        found.push(
          `a wrapped part starts at ${Math.min(...rest)}, a line at ${Math.max(...first)}`,
        );
      }
      for (const box of document.querySelectorAll(".memory-diff")) {
        if (
          box.scrollHeight > box.clientHeight + 1 ||
          box.scrollWidth > box.clientWidth + 1
        ) {
          found.push(
            `a change scrolls in its own box: ${box.scrollHeight} in ${box.clientHeight}`,
          );
        }
      }
      return found;
    });
    const last = page.locator(".memory-diff > span", { hasText: "line 400" });
    await last.scrollIntoViewIfNeeded();
    return [
      ...wrong,
      ...(await last.evaluate((el) => window.seen(el, "line 400"))),
    ];
  });

// HC6 (T-M5-61): Accept stays where it is while its press runs and after svapna refuses it.
const memoryAccept = (page) =>
  eachMemorySize(page, async (px) => {
    await memoryAt(page, "memory-diff", px);
    await scrollMemory(page, 0);
    await page.locator("[data-accept]").evaluate((el) => {
      el.scrollIntoView({ block: "center" });
    });
    await page.waitForTimeout(200);
    const top = async () => (await placeOf(page, "[data-accept]"))[1];
    const words = () => page.locator("[data-accept]").textContent();
    const [before, name] = [await top(), await words()];
    await page.locator("[data-accept]").click();
    await page.waitForTimeout(250);
    const [during, busy] = [await top(), await words()];
    await page.waitForTimeout(800);
    const [after, again] = [await top(), await words()];
    const wrong = [];
    if (busy === name || again !== name) {
      wrong.push(`the button says ${name}, ${busy}, ${again}`);
    }
    if ((await page.locator(".memory-end .memory-danger").count()) === 0) {
      wrong.push("the refusal isn't beside Accept");
    }
    if (Math.abs(during - before) > 1 || Math.abs(after - before) > 1) {
      wrong.push(`Accept is at ${before}, ${during}, ${after}`);
    }
    return wrong;
  });

// TR7, LD7 (T-M5-18): the answer the user came for is on screen first.
const memoryEmpty = (page) =>
  eachMemorySize(page, async (px) => {
    await memoryAt(page, "memory-empty-plain", px);
    return page.evaluate(() =>
      window.seen(
        [...document.querySelectorAll(".memory p")].find(
          (p) => p.textContent === "No memories in this project yet.",
        ),
        "the empty list's line",
      ),
    );
  });

// FM5, LO6, KB5 (T-M5-179, 182): long texts whole in their boxes, and a refusal brought into view.
// UN1 (T-M5-204): the path wraps in its block, and Copy is beside it unless it was cut.
const memoryFound = (page) =>
  eachMemorySize(page, async (px) => {
    const wrong = [];
    for (const what of ["extra", "link", "shared", "cut"]) {
      await memoryAt(page, `memory-broken-${what}`, px);
      wrong.push(
        ...say(
          what,
          await page.evaluate((cut) => {
            const block = document.querySelector(".memory-found");
            const path = block?.querySelector(".memory-path") ?? null;
            if (path === null) {
              return ["no path"];
            }
            const found = [];
            const box = block.getBoundingClientRect();
            const range = document.createRange();
            range.selectNodeContents(path);
            const lines = [...range.getClientRects()];
            if (path.textContent.length !== 1024) {
              found.push(`${path.textContent.length} characters of the path`);
            }
            if (new Set(lines.map((r) => Math.round(r.top))).size < 2) {
              found.push("the path is on one line, so this proves nothing");
            }
            if (
              lines.some(
                (r) => r.left < box.left - 1 || r.right > box.right + 1,
              )
            ) {
              found.push("the path leaves its block");
            }
            const long = [...document.querySelectorAll(".memory p")].some(
              (p) => p.textContent === "This path is longer than svapna shows.",
            );
            if (long !== cut) {
              found.push("the line under a cut path is wrong");
            }
            if ((block.querySelector("button") === null) !== cut) {
              found.push("the copy button is wrong");
            }
            const copy = block.querySelector("button");
            if (copy !== null) {
              copy.scrollIntoView({ block: "center" });
              found.push(...window.seen(copy, "Copy"));
            }
            return found;
          }, what === "cut"),
        ),
      );
    }
    return wrong;
  });

// UN1 (T-M5-204): four spaces in a row are as wide as four.
const memorySpaces = async (page) => {
  await memoryAt(page, "memory-broken-spaces", 14);
  return page.evaluate(() => {
    const path = document.querySelector(".memory-found .memory-path");
    const text = document
      .createTreeWalker(path, NodeFilter.SHOW_TEXT)
      .nextNode();
    const wide = (from, to) => {
      const range = document.createRange();
      range.setStart(text, from);
      range.setEnd(text, to);
      return range.getBoundingClientRect().width;
    };
    const at = text.data.indexOf("    ");
    const [spaces, letters] = [wide(at, at + 4), wide(at - 3, at)];
    return at > 0 && Math.abs(spaces - (letters * 4) / 3) <= 1
      ? []
      : [`four spaces are ${spaces} wide, three letters ${letters}`];
  });
};

// FM8, LO7 (T-M5-204): under 600 px the lines go with the heading and only Back stays; at 600 all stay.
const memoryFailedLow = (page) =>
  eachMemorySize(
    page,
    async (px, w, h) => {
      const wrong = [];
      for (const state of ["memory-failed", "memory-failed-form"]) {
        await memoryAt(page, state, px);
        const all = [".page-strip .back", ".memory-failed", ".memory h1"];
        const before = await Promise.all(all.map((q) => placeOf(page, q)));
        await scrollMemory(page, 1e7);
        const after = await Promise.all(all.map((q) => placeOf(page, q)));
        const stays = all.map((_, i) => sameSpot(before[i], after[i]));
        const moved = (i) => before[i][1] - after[i][1];
        if (
          !stays[0] ||
          stays[1] !== h >= 600 ||
          stays[2] !== stays[1] ||
          Math.abs(moved(1) - moved(2)) > 1
        ) {
          wrong.push(
            `${state}: Back, the line and the heading stay: ${stays.join(", ")}`,
          );
        }
      }
      return wrong;
    },
    [
      [1000, 599, 14],
      [720, 480, 28],
      [1000, 600, 14],
    ],
  );

// FM8 (T-M5-204): two lines, each wrapped under the last, on Back's edge and in the page's own colour.
const memoryFailed = (page) =>
  eachMemorySize(page, async (px) => {
    const wrong = [];
    for (const state of ["memory-failed", "memory-failed-form", "held"]) {
      await memoryAt(page, state === "held" ? "memory-failed" : state, px);
      if (state === "held") {
        await page.evaluate(() => {
          window.memoryWorld.tell({
            state: "held",
            live: { kind: "at", commit: "b".repeat(40) },
          });
        });
        await page.waitForTimeout(400);
      }
      wrong.push(
        ...say(
          state,
          await page.evaluate(() => {
            const lines = [...document.querySelectorAll(".memory-failed")];
            if (lines.length !== 2) {
              return [`${lines.length} lines`];
            }
            const found = window.fits();
            const left = (el) => {
              const css = getComputedStyle(el);
              return (
                el.getBoundingClientRect().left + parseFloat(css.paddingLeft)
              );
            };
            const back = left(document.querySelector(".page-strip .back"));
            const content = left(document.querySelector(".settings-inner"));
            const own = getComputedStyle(
              document.querySelector(".memory h1"),
            ).color;
            let above = document
              .querySelector(".page-strip .back")
              .getBoundingClientRect().bottom;
            for (const line of lines) {
              const r = line.getBoundingClientRect();
              const at = left(line);
              if (Math.abs(at - back) > 1 || Math.abs(at - content) > 1) {
                found.push(`at ${at}, Back ${back}, the content ${content}`);
              }
              if (r.top < above - 1) {
                found.push(`starts at ${r.top}, over ${above}`);
              }
              if (line.scrollWidth > line.clientWidth + 1) {
                found.push("is wider than its line");
              }
              const { color } = getComputedStyle(line);
              if (color !== own) {
                found.push(`${color}, the page ${own}`);
              }
              above = r.bottom;
            }
            const h1 = document.querySelector(".memory h1");
            const top = h1.getBoundingClientRect().top;
            if (h1.getClientRects().length > 0 && top < above - 1) {
              found.push(`the heading at ${top}, over ${above}`);
            }
            return found;
          }),
        ),
      );
    }
    return wrong;
  });

// FM5 (T-M5-204): each link of FM-22 brings its box into view, with the cursor in it.
const memoryNeeds = (page) =>
  eachMemorySize(
    page,
    async (px) => {
      const wrong = [];
      await memoryAt(page, "memory-restore-blank", px);
      for (const [i, name] of [
        "a title",
        "a summary",
        "when to open it",
      ].entries()) {
        await scrollMemory(page, 1e7);
        await page
          .locator(".memory-why button", { hasText: name })
          .click({ timeout: 2000 });
        await page.waitForTimeout(400);
        wrong.push(
          ...say(
            name,
            await page.evaluate((key) => {
              const box = document.activeElement;
              if (box?.dataset.focus !== key) {
                return [
                  `the focus is on ${box?.dataset.focus ?? box?.tagName}`,
                ];
              }
              const { top, bottom } = box.getBoundingClientRect();
              const view = window.settingsView().getBoundingClientRect();
              const from = document
                .querySelector(".page-strip")
                .getBoundingClientRect().bottom;
              const to = document
                .querySelector(".save-bar")
                .getBoundingClientRect().top;
              return top < Math.max(from, view.top) - 1 || bottom > to + 1
                ? [`at ${top} to ${bottom}, the view ${from} to ${to}`]
                : [];
            }, ["memory-title", "memory-summary", "memory-openWhen"][i]),
          ),
        );
      }
      return wrong;
    },
    [
      [720, 480, 14],
      [720, 480, 28],
    ],
  );

const memoryForm = (page) =>
  eachMemorySize(
    page,
    async (px) => {
      const wrong = [];
      for (const state of ["memory-add", "memory-edit"]) {
        await memoryAt(page, state, px);
        wrong.push(
          ...say(
            state,
            await page.evaluate(() => {
              const boxes = [...document.querySelectorAll("textarea")].filter(
                (b) => b.value.length === 200 || b.value.length === 160,
              );
              return [
                ...(boxes.length === 2 ? [] : [`${boxes.length} long texts`]),
                ...boxes
                  .filter((b) => b.scrollHeight > b.clientHeight + 1)
                  .map(
                    (b) => `a box shows ${b.clientHeight} of ${b.scrollHeight}`,
                  ),
              ];
            }),
          ),
        );
      }
      for (const next of ["refused", "changed", "gone"]) {
        await memoryAt(page, "memory-edit", px);
        await page.evaluate((to) => {
          window.memoryWorld.next = to;
        }, next);
        await scrollMemory(page, 1e7);
        await page.locator(".save-bar button").first().click();
        await page.waitForTimeout(400);
        wrong.push(
          ...say(
            `after Save, ${next}`,
            await page.evaluate((what) => {
              const el = document.querySelector(
                what === "refused" ? "[data-problem]" : "[data-notice]",
              );
              if (el === null) {
                return ["nothing arrived, so this proves nothing"];
              }
              const words = { changed: /changed/, gone: /deleted/ }[what];
              if (words !== undefined && !words.test(el.textContent)) {
                return [`it says "${el.textContent}"`];
              }
              const view = window.settingsView().getBoundingClientRect();
              const { top, bottom } = el.getBoundingClientRect();
              const from = document
                .querySelector(".page-strip")
                .getBoundingClientRect().bottom;
              const to = Math.min(
                view.bottom,
                document.querySelector(".save-bar").getBoundingClientRect().top,
              );
              const whole = bottom - top <= to - from;
              return [
                ...(top >= from - 1 &&
                (whole ? bottom <= to + 1 : top < to - 40)
                  ? []
                  : [
                      `it is at ${top} to ${bottom}, the view ${from} to ${to}`,
                    ]),
                ...(el.contains(document.activeElement)
                  ? []
                  : ["the focus isn't on it"]),
              ];
            }, next),
          ),
        );
      }
      return wrong;
    },
    [
      [720, 480, 28],
      [1000, 700, 14],
    ],
  );

// LO5, DR3 (T-M5-175): both choices and both buttons are in view when the dialog opens.
const memoryChoices = (page) =>
  eachMemorySize(
    page,
    async (px) => {
      await memoryAt(page, "memory-delete-three", px);
      return page.evaluate(() => {
        const box = document.querySelector("dialog[open]");
        const choices = [...box.querySelectorAll('input[type="radio"]')];
        return [
          ...(choices.length === 2 ? [] : [`${choices.length} choices`]),
          ...choices.flatMap((c, i) =>
            window.seen(c.closest("label"), `choice ${i + 1}`),
          ),
          ...["Cancel", "Delete"].flatMap((n) =>
            window.seen(window.byName(n, box), n),
          ),
        ];
      });
    },
    [[720, 480, 14]],
  );

// DR2 (T-M5-146): what changed is said directly above the buttons, wherever the lists are scrolled to.
const memoryAgain = (page) =>
  eachMemorySize(
    page,
    async (px) => {
      await memoryAt(page, "memory-delete", px);
      await page.evaluate(() => {
        window.memoryWorld.tell({ commit: "c".repeat(40) });
      });
      await page.waitForTimeout(400);
      return page.evaluate(async () => {
        const box = document.querySelector("dialog[open]");
        const wrong = [];
        for (const to of [0, 1e7]) {
          for (const el of [box, ...box.querySelectorAll("*")]) {
            el.scrollTop = to;
          }
          await new Promise((done) => setTimeout(done, 100));
          const line = [...box.querySelectorAll("p.memory-danger")].at(-1);
          const buttons = ["Cancel", "Delete"].map((n) =>
            window.byName(n, box),
          );
          const at = `scrolled to ${to}`;
          wrong.push(
            ...window.seen(line, `${at}, the line`),
            ...buttons.flatMap((b, i) => window.seen(b, `${at}, button ${i}`)),
          );
          if (line !== undefined) {
            const gap =
              buttons[0].getBoundingClientRect().top -
              line.getBoundingClientRect().bottom;
            if (gap < 0 || gap > 40) {
              wrong.push(`${at}: ${gap} between the line and the buttons`);
            }
          }
        }
        return wrong;
      });
    },
    [
      [720, 480, 28],
      [720, 480, 14],
    ],
  );

// Rows are drawn as they come near, so a link in the chat's middle is reached by scrolling up to it.
const chatLink = async (page, key) => {
  const link = page.locator(`[data-from="${key}"]`);
  for (let i = 0; i < 120 && (await link.count()) === 0; i++) {
    await page.evaluate(() => {
      document.querySelector(".rows").scrollTop -= 250;
    });
    await page.waitForTimeout(40);
  }
  return link;
};
// `memoryTasks` has six events for each task, the last of them its end.
const helpedKey = (task, at) => `helped:s${task * 6}:${at}`;
const inChat = (page) =>
  page.evaluate(() => {
    const box = document.querySelector(".rows").getBoundingClientRect();
    const el = document.activeElement;
    const r = el.getBoundingClientRect();
    return {
      from: el.dataset.from ?? el.tagName,
      top: Math.round(r.top - box.top),
      whole: r.top >= box.top - 1 && r.bottom <= box.bottom + 1,
    };
  });

// TL1, TL2, ES9 (T-M5-153, 154, 186): 50 memories with the longest titles, under every line of svapna's own, folded and open.
const memoryTaskLine = (page) =>
  eachMemorySize(page, async (px) => {
    await memoryAt(page, "memory-tasks", px);
    const key = helpedKey(3, 0);
    await (await chatLink(page, key)).scrollIntoViewIfNeeded();
    const look = () =>
      page.evaluate((first) => {
        const wrong = window.fits();
        const line = document
          .querySelector(`[data-from="${first}"]`)
          .closest(".task-helped");
        const divider = line.closest(".task-divider");
        const box = divider.getBoundingClientRect();
        const muted = window.tokenColour("--muted");
        const links = [...line.querySelectorAll("button")];
        if (links.length !== 50) {
          wrong.push(`${links.length} links`);
        }
        for (const el of [line, ...line.querySelectorAll("*")]) {
          const css = getComputedStyle(el);
          if (el.closest(".sr-only") !== null) {
            continue;
          }
          for (const r of el.getClientRects()) {
            if (r.left < box.left - 1 || r.right > box.right + 1) {
              wrong.push(`"${el.textContent.slice(0, 20)}" leaves the divider`);
            }
          }
          if (css.textOverflow === "ellipsis" || css.webkitLineClamp > 0) {
            wrong.push(`"${el.textContent.slice(0, 20)}" is cut`);
          }
        }
        if (getComputedStyle(line).color !== muted) {
          wrong.push(`the line is ${getComputedStyle(line).color}`);
        }
        const mono = links.filter(
          (b) =>
            getComputedStyle(b).fontFamily.toLowerCase().includes("mono") ||
            getComputedStyle(b).fontFamily.toLowerCase().includes("consolas"),
        );
        if (
          mono.length !== 10 ||
          mono.some((b) => b.textContent.includes('"'))
        ) {
          wrong.push(`${mono.length} ids in monospace`);
        }
        const top = line.getBoundingClientRect().top;
        for (const el of divider.children) {
          if (el !== line && el.getBoundingClientRect().bottom > top + 1) {
            wrong.push(`${el.className} is under the agent's line`);
          }
        }
        return wrong;
      }, key);
    const wrong = say("folded", await look());
    await page.evaluate((first) => {
      const divider = document
        .querySelector(`[data-from="${first}"]`)
        .closest(".task-divider");
      for (const fold of divider.querySelectorAll('[aria-expanded="false"]')) {
        fold.click();
      }
    }, key);
    await page.waitForTimeout(300);
    return [...wrong, ...say("open", await look())];
  });

// SN5, SN7 (T-M5-30): one quiet line under the message that started its task, with no edge and no box.
const memoryTaskNotice = (page) =>
  eachMemorySize(page, async (px) => {
    await memoryAt(page, "memory-tasks", px);
    const wrong = [];
    for (const taskId of ["t12", "t4", "t2"]) {
      const link = await chatLink(page, `notice:${taskId}`);
      if ((await link.count()) === 0) {
        wrong.push(`${taskId}: no notice`);
        continue;
      }
      await link.scrollIntoViewIfNeeded();
      wrong.push(
        ...say(
          taskId,
          await link.evaluate((button) => {
            const found = window.fits();
            const row = button.closest(".row");
            const slot = row.closest(".row-slot");
            const message = [...slot.querySelectorAll("*")].find(
              (e) => e.children.length === 0 && /^Job \d+$/.test(e.textContent),
            );
            if (message === undefined) {
              return ["not in its message's place"];
            }
            if (
              row.getBoundingClientRect().top <
              message.getBoundingClientRect().bottom
            ) {
              found.push("not under the message");
            }
            const css = getComputedStyle(row);
            if (css.color !== window.tokenColour("--muted")) {
              found.push(`it is ${css.color}`);
            }
            const edges = ["Top", "Right", "Bottom", "Left"].filter(
              (side) => css[`border${side}Width`] !== "0px",
            );
            if (
              edges.length > 0 ||
              css.backgroundColor !== "rgba(0, 0, 0, 0)"
            ) {
              found.push(`a box of its own: ${edges} ${css.backgroundColor}`);
            }
            return found;
          }),
        ),
      );
    }
    return wrong;
  });

// TL3, KB2 (T-M5-155): Back lands on the link that opened the memory, in view.
const memoryTaskBack = (page) =>
  eachMemorySize(page, async (px) => {
    const wrong = [];
    for (const [task, at] of [
      [1, 1],
      [3, 0],
      [3, 49],
      [6, 0],
      [12, 1],
      [4, null],
    ]) {
      await memoryAt(page, "memory-tasks", px);
      const key = at === null ? `notice:t${task}` : helpedKey(task, at);
      const link = await chatLink(page, key);
      if ((await link.count()) === 0) {
        wrong.push(`${key}: not in the chat`);
        continue;
      }
      await link.focus();
      await page.waitForTimeout(150);
      await page.keyboard.press("Enter");
      await page.waitForTimeout(400);
      if ((await page.locator(".memory").count()) === 0) {
        wrong.push(`${key}: opened nothing`);
        continue;
      }
      await pressed(page, "Back").click();
      await page.waitForTimeout(1200);
      const now = await inChat(page);
      if (now.from !== key || !now.whole) {
        wrong.push(`${key}: ${JSON.stringify(now)}`);
      }
      await page.waitForTimeout(600);
      const later = await inChat(page);
      if (Math.abs(later.top - now.top) > 1) {
        wrong.push(`${key}: moved after it had landed`);
      }
    }
    return wrong;
  });

// TR6, ND5 (T-M5-38, 48): numbers that come late move nothing, in either order; on the list, nor do ones that fail.
const memoryLateCounts = (page) =>
  eachMemorySize(page, async (px) => {
    const wrong = [];
    const tops = () =>
      page.evaluate(() =>
        [
          ...document.querySelectorAll(
            '.memory [role="treeitem"], .memory h2, .memory button',
          ),
        ]
          .filter((e) => e.textContent !== "Use")
          .map((e) => [
            e.textContent.slice(0, 16),
            Math.round(e.getBoundingClientRect().top),
          ]),
      );
    const steps = [
      ["both come", ["project", "full"], ["user", "full"]],
      ["the user scope first", ["user", "full"], ["project", "full"]],
      ["the project's fails", ["project", "fail"], ["user", "full"]],
      ["both fail", ["project", "fail"], ["user", "fail"]],
    ];
    for (const where of ["list", "memory"]) {
      const own = steps.filter(
        ([, ...answers]) =>
          where === "list" || !answers.some(([, how]) => how === "fail"),
      );
      for (const [what, ...answers] of own) {
        await memoryAt(page, "memory-empty", px);
        await memoryAt(page, "memory-list", px);
        await page.evaluate(() => {
          window.memoryWorld.counting = "wait";
          window.openMemoryList();
        });
        await page.waitForTimeout(400);
        if (where === "memory") {
          await page.locator(".tree-row").first().click();
          await page.waitForTimeout(400);
        }
        const before = await tops();
        for (const [of, how] of answers) {
          await page.evaluate(
            ([scope, answer]) => {
              window.memoryWorld.giveCounts(scope, answer);
            },
            [of, how],
          );
          await page.waitForTimeout(150);
          const now = await tops();
          const moved = before.findIndex((b, i) => b[1] !== now[i]?.[1]);
          if (moved >= 0 || now.length !== before.length) {
            wrong.push(
              `${where}, ${what}, ${of} ${how}: "${before[moved]?.[0]}" from ${before[moved]?.[1]} to ${now[moved]?.[1]}`,
            );
            break;
          }
        }
        const text = await page.locator(".memory").textContent();
        if (
          text.includes("finished task") !==
          (answers[0][0] === "user" || answers[0][1] === "full")
        ) {
          wrong.push(`${where}, ${what}: the numbers aren't as they should be`);
        }
      }
    }
    return wrong;
  });

// LO3, TR3 (T-M5-190): the counts are muted and have no edge, and a title is told apart from them.
const memoryCountMarks = (page) =>
  eachMemorySize(page, async (px, w) => {
    await memoryAt(page, "memory-list", px);
    return page.evaluate((wide) => {
      const wrong = [];
      const muted = window.tokenColour("--muted");
      let seen = 0;
      for (const row of document.querySelectorAll(".tree-row")) {
        const name = row.querySelector(".memory-name");
        const mark = [...row.querySelectorAll(".memory-mark")].at(-1);
        const what = name.textContent.slice(0, 12);
        if (!/^opened 50, declared 50/.test(mark?.textContent ?? "")) {
          wrong.push(`${what}: no counts at the end`);
          continue;
        }
        seen += 1;
        const css = getComputedStyle(mark);
        if (css.color !== muted || css.borderTopWidth !== "0px") {
          wrong.push(`${what}: ${css.color}, edge ${css.borderTopWidth}`);
        }
        const title = getComputedStyle(name);
        if (title.color === css.color && title.fontSize === css.fontSize) {
          wrong.push(`${what}: the title looks like the counts`);
        }
        const t = name.getBoundingClientRect();
        const m = mark.getBoundingClientRect();
        const under = m.top >= t.bottom - 1;
        if (!under && m.left < t.right) {
          wrong.push(`${what}: the title reaches the counts`);
        }
        if (wide <= 1000 && name.textContent.length === 80 && !under) {
          wrong.push(`${what}: not under a long title`);
        }
        if (m.right > row.getBoundingClientRect().right + 1) {
          wrong.push(`${what}: the counts leave the row`);
        }
      }
      if (seen < 5) {
        wrong.push(`only ${seen} rows with counts`);
      }
      return wrong;
    }, w);
  });

// LN8 (T-M5-183): the mark of a user memory, at the right in a wide window and under a long title in a small one.
const memoryUserMarks = (page) =>
  eachMemorySize(
    page,
    async (px, w) => {
      const wrong = [];
      for (const state of ["memory-arrange", "memory-links", "memory-group"]) {
        await memoryAt(page, state, px);
        wrong.push(
          ...say(
            state,
            await page.evaluate((wide) => {
              const found = [];
              const rows = [
                ...document.querySelectorAll(
                  ".memory-form li, .memory-form label",
                ),
              ].filter(
                (r) =>
                  r.querySelector(".memory-name") &&
                  r.querySelector(".memory-note"),
              );
              if (rows.length === 0) {
                return ["no user memory in the list, so this proves nothing"];
              }
              for (const row of rows) {
                const t = row
                  .querySelector(".memory-name")
                  .getBoundingClientRect();
                const m = row
                  .querySelector(".memory-note")
                  .getBoundingClientRect();
                const under = m.top >= t.bottom - 1;
                const short =
                  row.querySelector(".memory-name").textContent.length < 80;
                const covers = !under && m.left < t.right;
                if (covers || (wide ? short && under : !short && !under)) {
                  found.push(
                    `the mark at ${m.left},${m.top}, the title to ${t.right},${t.bottom}`,
                  );
                }
              }
              return found;
            }, w >= 1000),
          ),
        );
      }
      return wrong;
    },
    [
      [1000, 700, 14],
      [720, 480, 28],
    ],
  );

// LO1 (T-M5-185): the page's own button keeps its style in every state, and is dimmed as an off Save is.
const memoryPrimary = async (page) => {
  const wrong = [];
  const look = () =>
    page.evaluate(() => {
      const all = [...document.querySelectorAll(".memory .primary")];
      const css = all.length === 1 ? getComputedStyle(all[0]) : null;
      return css === null
        ? [`${all.length} primary buttons`]
        : [css.backgroundColor, css.color, css.opacity];
    });
  await memoryAt(page, "memory-arrange", 14);
  const off = (await look()).join();
  for (const state of ["memory-list", "memory-one", "memory-version"]) {
    await memoryAt(page, state, 14);
    const on = (await look()).join();
    if (on === off || !on.endsWith(",1")) {
      wrong.push(`${state}: on is ${on}, an off Save is ${off}`);
    }
    await page.evaluate(() => {
      window.memoryWorld.tell({ state: "held", live: { kind: "absent" } });
    });
    await page.waitForTimeout(300);
    const held = (await look()).join();
    await page.evaluate(() => {
      window.memoryWorld.tell({ state: "ok" });
      window.setConnection("reconnecting");
    });
    await page.waitForTimeout(300);
    const dropped = (await look()).join();
    if (held !== off || dropped !== off) {
      wrong.push(`${state}: held ${held}, dropped ${dropped}, Save ${off}`);
    }
  }
  return wrong;
};

// LO3 (T-M5-190): the mark of a draft has an edge, isn't drawn as a title, and no title reaches it.
const memoryDraftMarks = (page) =>
  eachMemorySize(page, async (px) => {
    await memoryAt(page, "memory-drafts", px);
    await page
      .locator(".tree-row", { hasText: "Unsaved changes" })
      .first()
      .waitFor({ timeout: 5000 })
      .catch(() => undefined);
    return page.evaluate(() => {
      const wrong = [];
      const own = [...document.querySelectorAll(".tree-row")].filter((r) =>
        r.textContent.includes("Unsaved changes"),
      );
      if (own.length === 0) {
        wrong.push("no row has a draft, so this proves nothing");
      }
      for (const row of own) {
        const name = row.querySelector(".memory-name");
        const mark = [...row.querySelectorAll(".memory-mark")].find(
          (m) => m.textContent === "Unsaved changes",
        );
        const css = getComputedStyle(mark);
        if (css.borderTopWidth === "0px") {
          wrong.push("the draft's mark has no edge");
        }
        if (css.fontSize === getComputedStyle(name).fontSize) {
          wrong.push("the draft's mark looks like a title");
        }
        const t = name.getBoundingClientRect();
        const m = mark.getBoundingClientRect();
        if (m.top < t.bottom - 1 && m.left < t.right) {
          wrong.push(`the title reaches the mark at ${m.left}`);
        }
      }
      return wrong;
    });
  });

// B4 CV1, CV4, PP2: the changes page scrolls as one and down only, each line wraps beside its one number, and Back, the title and the row it shows first are in view.
async function changesFit(page) {
  const fits = () =>
    page.evaluate(() => {
      const bad = [];
      const el = document.querySelector(".changes-page");
      const { right } = el.getBoundingClientRect();
      if (el.scrollWidth > el.clientWidth) {
        bad.push(`it scrolls sideways: ${el.scrollWidth} > ${el.clientWidth}`);
      }
      for (const part of el.querySelectorAll("*")) {
        const { overflowX, overflowY } = getComputedStyle(part);
        if (
          [overflowX, overflowY].some((o) => /auto|scroll/.test(o)) &&
          (part.scrollHeight > part.clientHeight + 1 ||
            part.scrollWidth > part.clientWidth + 1)
        ) {
          bad.push(`a part of it scrolls: ${part.className || part.tagName}`);
        }
        const box = part.getBoundingClientRect();
        if (box.width > 0 && box.right > right + 0.5) {
          bad.push(`${part.className || part.tagName} passes its edge`);
        }
      }
      for (const line of el.querySelectorAll(".change-line:not(.apart)")) {
        const [n, sign, text] = line.children;
        const at = [n, sign, text].map((c) => c.getBoundingClientRect());
        if (
          line.children.length !== 3 ||
          !/^\d+$/.test(n.textContent) ||
          at[0].right > at[1].left + 0.5 ||
          at[1].right > at[2].left + 0.5
        ) {
          bad.push(`a line isn't number, sign, text: ${line.textContent}`);
        }
        const want = line.matches(".add")
          ? "+"
          : line.matches(".del")
            ? "-"
            : " ";
        if (sign.textContent !== want) {
          bad.push(`a line's sign is ${sign.textContent}, not ${want}`);
        }
      }
      return [...new Set(bad)];
    });
  const wrong = await fits();
  const seen = await page.evaluate(() => {
    const el = document.querySelector(".changes-page");
    const view = el.getBoundingClientRect();
    const isIn = (e) => {
      const box = e.getBoundingClientRect();
      return box.top >= view.top - 1 && box.bottom <= view.bottom + 1;
    };
    const first = el.querySelector(".change-head.open .fold");
    const must =
      first === null
        ? [
            el.querySelector(".back"),
            el.querySelector("h1"),
            el.querySelector(".change-head"),
          ]
        : [first];
    return must
      .filter((e) => e !== null && !isIn(e))
      .map((e) => {
        const { top, bottom } = e.getBoundingClientRect();
        const at = `${top - view.top} to ${bottom - view.top} of ${view.height}`;
        return `${e.textContent.slice(0, 40)} isn't in view at first: ${at}`;
      });
  });
  wrong.push(...seen);
  await page
    .locator(".changes-page")
    .evaluate((el) => el.scrollTo(0, el.scrollHeight));
  await page.waitForTimeout(200);
  wrong.push(...(await fits()));
  return wrong;
}

// B4 PP1: while its lines scroll, an open file's row stays at the top, on one line, with the file's name whole, and gives way to the next row.
async function changesRowStays(page) {
  const wrong = [];
  const look = () =>
    page.evaluate(() => {
      const el = document.querySelector(".changes-page");
      const head = el.querySelector(".change-head.open");
      const code = head.querySelector("code");
      const name = code.lastElementChild;
      const view = el.getBoundingClientRect();
      const box = head.getBoundingClientRect();
      const hit = document.elementFromPoint(
        box.left + box.width / 2,
        Math.max(box.top, view.top) + 6,
      );
      const next = el.querySelector("li:has(.open) + li");
      // A button's line height is "normal"; a second line would make it more than twice the letters' size.
      const size = Number.parseFloat(getComputedStyle(code).fontSize);
      return {
        top: Math.round(box.top - view.top),
        next: Math.round(next.getBoundingClientRect().top - view.top),
        lines: code.getBoundingClientRect().height < 2 * size ? 1 : 2,
        isCut: name.scrollWidth > name.clientWidth + 1,
        isOnTop: head.contains(hit),
      };
    });
  await page.evaluate(() => {
    const el = document.querySelector(".changes-page");
    const lines = el.querySelectorAll(".change-line");
    const middle = lines[Math.floor(lines.length / 2)];
    el.scrollTop +=
      middle.getBoundingClientRect().top - el.getBoundingClientRect().top - 120;
  });
  await page.waitForTimeout(200);
  const stuck = await look();
  if (Math.abs(stuck.top) > 1 || !stuck.isOnTop) {
    wrong.push(`the row doesn't stay at the top: ${JSON.stringify(stuck)}`);
  }
  if (stuck.lines !== 1 || stuck.isCut) {
    wrong.push(`its path isn't one line: ${JSON.stringify(stuck)}`);
  }
  await page.evaluate(() => {
    const el = document.querySelector(".changes-page");
    const next = el.querySelector("li:has(.open) + li");
    el.scrollTop +=
      next.getBoundingClientRect().top - el.getBoundingClientRect().top;
  });
  await page.waitForTimeout(200);
  const after = await look();
  // At the page's end the next row can't reach the top.
  if (after.next <= 1 && after.top > -1) {
    wrong.push(`the row covers the next one: ${JSON.stringify(after)}`);
  }
  return wrong;
}

// B4 CV3: real Tab presses; Back, the one stop of the files at the row the page was opened from, then what is after the list.
async function changesTabs(page) {
  const wrong = [];
  const at = () =>
    page.evaluate(() => {
      const el = document.activeElement;
      const row = el.closest("[data-path]");
      return row === null ? el.textContent.trim() : row.dataset.path;
    });
  const first = await at();
  await page.keyboard.press("Shift+Tab");
  const before = await at();
  await page.keyboard.press("Tab");
  const again = await at();
  if (before !== "Back" || again !== first) {
    wrong.push(`from ${first}: Shift+Tab to ${before}, Tab to ${again}`);
  }
  await page.keyboard.press("ArrowDown");
  const next = await at();
  await page.keyboard.press("ArrowUp");
  if (next === first || (await at()) !== first) {
    wrong.push(`the arrow keys go from ${first} to ${next} and ${await at()}`);
  }
  return wrong;
}

// B4 CV9: "Show" can be reached and pressed, and the focus is on the file's row after it.
async function changesShow(page) {
  const wrong = [];
  const row = page.locator('[data-path="private/notes.md"]');
  const button = row.getByRole("button", { name: "Show", exact: true });
  if ((await row.locator(".change-line").count()) > 0) {
    wrong.push("the text shows before Show");
  }
  await button.scrollIntoViewIfNeeded();
  const isCovered = await button.evaluate((el) => {
    const box = el.getBoundingClientRect();
    return !el.contains(
      document.elementFromPoint(
        box.left + box.width / 2,
        box.top + box.height / 2,
      ),
    );
  });
  if (isCovered) {
    wrong.push("Show is covered");
  }
  await button.click();
  await page.waitForTimeout(200);
  if ((await row.locator(".change-line").count()) === 0) {
    wrong.push("Show shows nothing");
  }
  const isOnRow = await row
    .locator(".fold")
    .evaluate((el) => el === document.activeElement);
  if (!isOnRow) {
    wrong.push("after Show the focus isn't on the file's row");
  }
  return wrong;
}

// B7 CD1 to CD3: a waiting plan ends with Accept, the small menu and the line under them, whole and in view, above the message box.
const planEnd = (page) =>
  page.evaluate(() => {
    const wrong = window.fits();
    const card = document
      .querySelector("[data-card] .plan-text")
      ?.closest("[data-card]");
    if (card === null || card === undefined) {
      return [...wrong, "no plan that waits"];
    }
    const [accept, after] = card.querySelectorAll(".actions button");
    const box = document.querySelector(".composer textarea");
    wrong.push(
      ...window.seen(accept, "Accept"),
      ...window.seen(after, "the small menu's button"),
      ...window.seen(card.querySelector(":scope > .quiet"), "the line"),
      ...window.seen(box, "the message box"),
    );
    const edge = card.getBoundingClientRect();
    for (const part of card.querySelectorAll(".plan-text *")) {
      const at = part.getBoundingClientRect();
      const isOwn = part.closest("pre, table, .md-table") !== null;
      if (!isOwn && at.width > 0 && at.right > edge.right + 0.5) {
        wrong.push(`${part.tagName} leaves the card: ${at.right}`);
      }
    }
    return [...new Set(wrong)];
  });

// B7 CD1, CD3: reached by Tab from the text, the small menu opens inside the window, each of its entries is reached by key, Escape gives the focus back, and only Accept accepts.
async function planFits(page) {
  await scrollRows(page, 1e7);
  const wrong = say("the end", await planEnd(page));
  const after = page.locator("[data-card] .plan-anchor > button");
  await page.locator("[data-card] .actions > button").first().focus();
  await page.keyboard.press("Tab");
  const focus = await after.evaluate((el) => {
    const { outlineStyle, outlineWidth } = getComputedStyle(el);
    return {
      isOn: el === document.activeElement,
      isShown: outlineStyle !== "none" && outlineWidth !== "0px",
    };
  });
  if (!focus.isOn || !focus.isShown) {
    wrong.push(`Tab after Accept: ${JSON.stringify(focus)}`);
  }
  await page.keyboard.press("Enter");
  await page.waitForTimeout(200);
  const entries = page.locator('.plan-menu [role="menuitemradio"]');
  const names = ["Ask:", "Accept edits:", "Auto:"];
  await page.keyboard.press("Home");
  for (const name of names) {
    const fault = await page.evaluate((want) => {
      const el = document.activeElement;
      return el.textContent.startsWith(want)
        ? window.seen(el, want)
        : [`${want} isn't reached: ${el.textContent.slice(0, 40)}`];
    }, name);
    wrong.push(...say("the small menu", fault));
    await page.keyboard.press("ArrowDown");
  }
  if ((await entries.count()) !== names.length) {
    wrong.push(`the small menu has ${await entries.count()} entries`);
  }
  const menu = await page.evaluate(() => {
    const r = document.querySelector(".plan-menu").getBoundingClientRect();
    const isIn =
      r.left >= 0 &&
      r.top >= 0 &&
      r.right <= window.innerWidth &&
      r.bottom <= window.innerHeight;
    return isIn
      ? []
      : [
          `leaves the window: ${[r.left, r.top, r.right, r.bottom].map(Math.round).join(" ")}`,
        ];
  });
  wrong.push(...say("the small menu", menu));
  await page.keyboard.press("Escape");
  await page.waitForTimeout(200);
  if (!(await after.evaluate((el) => el === document.activeElement))) {
    wrong.push("Escape doesn't give the focus back");
  }
  return wrong;
}

// B7 CD4: Ctrl+J leads from the end of a long plan to its title, and nothing leaves the window there.
async function planShown(page) {
  const wrong = await planFits(page);
  await scrollRows(page, 1e7);
  await page.keyboard.press("Control+j");
  await page.waitForTimeout(500);
  const top = await page.evaluate(() => [
    ...window.fits(),
    ...window.seen(
      document.querySelector("[data-card] [data-card-start]"),
      "the title",
    ),
  ]);
  return [...wrong, ...say("after Ctrl+J", top)];
}

// B7 CD5: an answered plan is one line that opens the text, with no Accept in it.
async function planFolded(page) {
  const wrong = [];
  for (const words of ["Plan not accepted", "You accepted this plan"]) {
    const fold = page.locator("button[aria-expanded]", { hasText: words });
    if ((await fold.count()) !== 1) {
      wrong.push(`${await fold.count()} lines say ${words}`);
      continue;
    }
    await fold.click();
    await page.waitForTimeout(200);
    const bad = await fold.evaluate((el) => {
      const text = el.closest("[data-row]").querySelector(".plan-text");
      const names = [...text.querySelectorAll("button")].map((b) =>
        b.textContent.trim(),
      );
      return [
        ...window.fits(),
        ...(text.getBoundingClientRect().height > 0 ? [] : ["it stays shut"]),
        ...(names.includes("Accept") ? ["it has Accept"] : []),
      ];
    });
    wrong.push(...say(words, bad));
  }
  return wrong;
}

// B5 FL1, FL2, TL5: how full the chat is and the model's level are whole beside the mode, and the message box stays in view.
const fullShown = (page, want) =>
  page.evaluate((words) => {
    const wrong = window.fits();
    const label = document.querySelector(".status-line .chat-full");
    if (label?.textContent !== words) {
      return [...wrong, `the label says ${label?.textContent}`];
    }
    if (label.scrollWidth > label.clientWidth + 1) {
      wrong.push("the label is cut");
    }
    const parts = {
      "the label": label,
      "the level": document.querySelector(".model-level"),
      "the mode": document.querySelector("button.mode:not(.model)"),
      "the message box": document.querySelector(".composer textarea"),
    };
    for (const [name, el] of Object.entries(parts)) {
      wrong.push(...window.seen(el, name));
    }
    return wrong;
  }, want);

const fullSoon = (page) =>
  fullShown(page, "Chat 92% full. Start a new chat soon.");

// B5 SU9: while the summary is written, its line and Stop are in view too.
async function summaryWorks(page) {
  await scrollRows(page, 1e7);
  const wrong = await fullShown(page, "Chat 78% full");
  const more = await page.evaluate(() => {
    const line = document.querySelector(".row.working");
    const stop = [...document.querySelectorAll("button")].find(
      (b) => b.textContent.trim() === "Stop",
    );
    if (!line?.textContent.startsWith("Summarising older messages\u2026")) {
      return [`the line says ${line?.textContent}`];
    }
    return [
      ...window.seen(line, "the line"),
      ...(stop === undefined ? ["no Stop"] : window.seen(stop, "Stop")),
    ];
  });
  return [...wrong, ...more];
}

// B5 SU10: a long summary opens and folds by key, nothing of it leaves its row, and its end can be reached.
async function summaryOpens(page) {
  const look = () =>
    page.evaluate(() => {
      const wrong = window.fits();
      const text = document.querySelector(".plan-text");
      const edge = text?.closest(".row").getBoundingClientRect();
      for (const part of text?.querySelectorAll("*") ?? []) {
        const at = part.getBoundingClientRect();
        const isOwn = part.closest("pre, table, .md-table") !== null;
        if (!isOwn && at.width > 0 && at.right > edge.right + 0.5) {
          wrong.push(`${part.tagName} leaves the row: ${at.right}`);
        }
      }
      return [...new Set(wrong)];
    });
  const wrong = say("folded", await look());
  const show = page.getByRole("button", { name: "Show summary" });
  await show.focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(200);
  wrong.push(...say("open", await look()));
  await scrollRows(page, 1e7);
  const end = await page.evaluate(() => {
    const last = document.querySelector(".plan-text p:last-of-type");
    return last === null ? ["no text"] : window.seen(last, "its last words");
  });
  wrong.push(...say("the end", end), ...say("the end", await look()));
  const hide = page.getByRole("button", { name: "Hide summary" });
  await hide.focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(200);
  if ((await page.locator(".plan-text").count()) !== 0) {
    wrong.push("it doesn't fold");
  }
  return wrong;
}

// B4 CV6: the links on a gate card and on a review card's rows stay inside their card and push no path off it.
async function changesLinks(page) {
  const folded = page.locator(".review-section > .fold[aria-expanded=false]");
  for (let left = await folded.count(); left > 0; left -= 1) {
    await folded.first().click();
  }
  await page.waitForTimeout(200);
  return page.evaluate(() => {
    const links = [
      ...document.querySelectorAll('.file-link[data-from^="change:"]'),
    ];
    const bad = links.flatMap((link) => {
      const card = link.closest(".review-card, [data-card]");
      const parts = [
        link,
        ...(link.closest("li")?.querySelectorAll("code") ?? []),
      ];
      const { left, right } = card.getBoundingClientRect();
      return parts
        .map((part) => part.getBoundingClientRect())
        .filter((b) => b.width === 0 || b.left < left || b.right > right + 0.5)
        .map(() => `${link.dataset.from} leaves its card`);
    });
    return links.length === 0 ? ["no link to the changes page"] : bad;
  });
}

// B4 PP5 to PP11, NT2: the notes' bar, or the question in its place, stands under the page with all its buttons whole, in one row and under its words in a narrow window; there is one Send at most.
const notesFit = (page) =>
  page.evaluate(() => {
    const bad = [];
    const bar = document.querySelector(".notes-bar");
    const el = document.querySelector(".changes-page");
    const box = bar.getBoundingClientRect();
    const view = el.getBoundingClientRect();
    const foot = document.querySelector("footer.statusbar");
    if (view.bottom > box.top + 1) {
      bad.push("the bar covers the page");
    }
    if (Math.abs(box.bottom - foot.getBoundingClientRect().top) > 1) {
      bad.push("the bar isn't at the bottom");
    }
    if (el.scrollWidth > el.clientWidth || bar.scrollWidth > bar.clientWidth) {
      bad.push("it scrolls sideways");
    }
    const buttons = [...bar.querySelectorAll("button")];
    const at = buttons.map((b) => b.getBoundingClientRect());
    buttons.forEach((b, i) => {
      const hit = document.elementFromPoint(
        at[i].left + at[i].width / 2,
        at[i].top + at[i].height / 2,
      );
      if (
        !b.contains(hit) ||
        at[i].right > box.right ||
        at[i].left < box.left
      ) {
        bad.push(`${b.textContent} isn't whole in view`);
      }
    });
    if (at.some((a) => Math.abs(a.top - at[0].top) > 1)) {
      bad.push("its buttons aren't in one row");
    }
    if (buttons.filter((b) => b.textContent === "Send").length > 1) {
      bad.push("there are two Send buttons");
    }
    const words = bar.querySelector(".note-says, .confirm p");
    const said = words.getBoundingClientRect();
    const rem = Number.parseFloat(
      getComputedStyle(document.documentElement).fontSize,
    );
    if (view.width < 30 * rem && said.bottom > at[0].top + 1) {
      bad.push("its words aren't above its buttons");
    }
    if (said.height === 0 || words.scrollWidth > words.clientWidth + 1) {
      bad.push("its words are cut");
    }
    for (const line of document.querySelectorAll(".change-line")) {
      const next = line.nextElementSibling;
      const has = next?.classList.contains("note") === true;
      if ((getComputedStyle(line).boxShadow !== "none") !== has) {
        bad.push(`a line's mark is wrong: ${line.textContent.slice(0, 40)}`);
      }
    }
    for (const note of document.querySelectorAll(".note")) {
      const { right } = note.getBoundingClientRect();
      if (right > view.right || note.scrollWidth > note.clientWidth) {
        bad.push("a note passes its edge");
      }
    }
    return [...new Set(bad)];
  });

const notesWritten = (page) =>
  page.locator(".notes-bar").waitFor({ timeout: 5000 });

// What is between the open file's row and the bar, and the part of `selector` that is seen there.
const notesSeen = (page, selector) =>
  page.evaluate((sel) => {
    const el =
      sel === null ? document.activeElement : document.querySelector(sel);
    const box = el.getBoundingClientRect();
    const view = document
      .querySelector(".changes-page")
      .getBoundingClientRect();
    const head = document
      .querySelector(".change-head.open")
      .getBoundingClientRect();
    const top = Math.max(box.top, view.top, head.bottom);
    return {
      seen: Math.round(Math.min(box.bottom, view.bottom) - top),
      whole: Math.round(box.height),
      line: Number.parseFloat(getComputedStyle(el).lineHeight),
    };
  }, selector);

async function changesNotes(page) {
  await notesWritten(page);
  await page.waitForTimeout(300);
  const wrong = await notesFit(page);
  const all = page.locator(".notes-bar button", { hasText: "Delete all" });
  if ((await all.count()) > 0) {
    await all.click();
    await page.locator(".notes-bar [role=alertdialog]").waitFor();
    wrong.push(...(await notesFit(page)).map((w) => `Delete all: ${w}`));
    await page.keyboard.press("Escape");
  }
  await page
    .locator(".changes-page")
    .evaluate((el) => el.scrollTo(0, el.scrollHeight));
  await page.waitForTimeout(200);
  wrong.push(...(await notesFit(page)).map((w) => `at the end: ${w}`));
  return wrong;
}

// B4 NT1, job walk: an open field shows at least a line of its words between the file's row and the bar, also under the longest line.
async function changesNoteField(page) {
  await notesWritten(page);
  await page.waitForTimeout(300);
  const wrong = [];
  const look = async (where) => {
    const { seen, line } = await notesSeen(page, ".note textarea");
    if (seen < line) {
      wrong.push(
        `${where}: ${seen} px of the field are seen, a line is ${line}`,
      );
    }
  };
  await look("as written");
  const longest = await page.evaluate(() => {
    const lines = [...document.querySelectorAll(".change-line[data-at]")];
    lines.sort((a, b) => b.textContent.length - a.textContent.length);
    lines[0].focus();
    return lines[0].textContent.length;
  });
  if (longest < 1000) {
    wrong.push(`the longest line has ${longest} characters`);
  }
  await page.keyboard.press("Enter");
  await page.waitForTimeout(200);
  await look("under the longest line");
  return wrong;
}

// B4 NT7 (T-B4-60): with a real mouse, marked text can be copied without its numbers and opens no field, nor does the click that ends the mark; the next click does.
async function changesMark(page) {
  await notesWritten(page);
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  const wrong = [];
  const fields = () => page.locator(".note textarea").count();
  const spot = async (n) => {
    const text = page.locator(".change-line[data-at] .change-text").nth(n);
    await text.scrollIntoViewIfNeeded();
    const box = await text.boundingBox();
    return [box.x + 4, box.y + box.height / 2, box.x + box.width / 2];
  };
  const last = (await page.locator(".change-line[data-at]").count()) - 2;
  await spot(last);
  const from = await spot(last - 3);
  const to = await spot(last - 1);
  await page.mouse.move(from[0], from[1]);
  await page.mouse.down();
  await page.mouse.move(to[2], to[1], { steps: 5 });
  await page.mouse.up();
  const marked = await page.evaluate(() => String(window.getSelection()));
  if (marked.trim() === "" || /\d/.test(marked)) {
    wrong.push(`the marked text is ${JSON.stringify(marked.slice(0, 80))}`);
  }
  if ((await fields()) > 0) {
    wrong.push("marking text opens a field");
  }
  await page.mouse.click(from[0], from[1]);
  if ((await fields()) > 0) {
    wrong.push("the click that ends the mark opens a field");
    await page.keyboard.press("Escape");
  }
  await page.waitForTimeout(600);
  await page.mouse.click(from[0], from[1]);
  if ((await fields()) !== 1) {
    wrong.push("a plain click opens no field");
  }
  return wrong;
}

// B4 NT6 (T-B4-66): real keys go from the file's row through its lines to a field and back, and what has the focus is in view.
async function changesNoteKeys(page) {
  await notesWritten(page);
  await page.waitForTimeout(300);
  const wrong = [];
  const at = (sel) =>
    page.evaluate((s) => document.activeElement.matches(s), sel);
  const look = async (where) => {
    const { seen, whole } = await notesSeen(page, null);
    if (seen < whole - 1) {
      wrong.push(`${where}: ${seen} of ${whole} px are seen`);
    }
  };
  await page.evaluate(() => {
    document.querySelector(".change-head.open .fold").focus();
  });
  await page.keyboard.press("Tab");
  // The notes above the lines' one stop have "Edit" and "Delete", stops of their own.
  for (let i = 0; i < 6 && (await at(".note button")); i += 1) {
    await look(`a note's button ${i + 1}`);
    await page.keyboard.press("Tab");
  }
  if (!(await at(".change-line[data-at]"))) {
    wrong.push("Tab doesn't go from the row to its lines");
  }
  for (const key of ["ArrowDown", "ArrowUp"]) {
    for (let i = 0; i < 12; i += 1) {
      await page.keyboard.press(key);
      if (!(await at(".change-line[data-at]"))) {
        wrong.push(`${key} leaves the lines`);
      }
      if (
        i > 2 &&
        (await page.evaluate(() => document.activeElement.textContent.length)) <
          200
      ) {
        await look(`${key} ${i + 1}`);
      }
    }
  }
  for (let i = 0; i < 8; i += 1) {
    await page.keyboard.press("ArrowDown");
  }
  const line = await page.evaluate(() => document.activeElement.dataset.at);
  await page.keyboard.press("Enter");
  if (!(await at("textarea"))) {
    wrong.push("Enter opens no field");
  }
  await page.keyboard.type("words");
  await page.keyboard.press("Control+Enter");
  const back = await page.evaluate(() => document.activeElement.dataset.at);
  if (line === undefined || back !== line) {
    wrong.push(`after Ctrl+Enter the focus is at ${back}, not ${line}`);
  }
  return [...new Set(wrong)];
}

// B4 FN2 (T-B4-82): a file's name in an answer looks as other code until the pointer or the focus is on it, and stays in its answer.
async function changesNames(page) {
  const wrong = [];
  const link = page.locator(".answer .file-name").first();
  await link.scrollIntoViewIfNeeded();
  const look = () =>
    link.evaluate((el) => {
      const box = el.getBoundingClientRect();
      const answer = el.closest(".answer").getBoundingClientRect();
      return {
        lined: getComputedStyle(el).textDecorationLine,
        inside: box.left >= answer.left - 1 && box.right <= answer.right + 1,
        height: el.closest("p").getBoundingClientRect().height,
      };
    });
  const plain = await look();
  await link.hover();
  const hovered = await look();
  await page.mouse.move(1, 1);
  await page.keyboard.press("Tab");
  await link.focus();
  const focused = await look();
  if (plain.lined !== "none") {
    wrong.push("the name looks like a link at first");
  }
  for (const [how, { lined, height }] of Object.entries({ hovered, focused })) {
    if (lined !== "underline" || height !== plain.height) {
      wrong.push(`${how}: ${lined}, ${height} px high, not ${plain.height}`);
    }
  }
  if (!plain.inside) {
    wrong.push("the name leaves its answer");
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
          ":is(.dream-lined, .field textarea:not(.one-line, .dream-lined > *))",
          '.field input[type="number"]',
        ],
        others: [
          [".sidebar", "Right"],
          [".entry-form", "Top"],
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
        others: [
          [".chat-header", "Bottom"],
          [".statusbar", "Top"],
        ],
      },
    },
    {
      name: `70-fields-key-${scheme}`,
      s: "key",
      w: 1440,
      h: 900,
      scheme,
      check: fieldEdges,
      arg: { fields: [".card .key-input"], others: [[".card", "Top"]] },
    },
    {
      name: `99-controls-form-${scheme}`,
      s: "form",
      w: 1440,
      h: 900,
      scheme,
      act: (page) => page.locator(".entry-line input").first().check(),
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
      act: (page) => page.locator(".fold.inline").last().click(),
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
  ...[
    [1000, 900],
    [720, 480],
  ].map(([w, h]) => ({
    name: `79-composer-grows-${w}`,
    s: "table",
    w,
    h,
    steps: composerGrows,
  })),
  {
    name: "80-composer-follows",
    s: "table",
    w: 1000,
    h: 800,
    steps: composerFollows,
  },
  ...[true, false].map((end) => ({
    name: `81-chat-holds-${end ? "end" : "middle"}`,
    s: "gate-card-far",
    w: 1000,
    h: 600,
    steps: chatHolds(end),
  })),
  {
    name: "82-composer-box",
    s: "table",
    w: 1000,
    h: 800,
    steps: insideTheBox,
  },
  {
    name: "83-mode-menu-small",
    s: "table",
    w: 720,
    h: 480,
    steps: menuAbove,
  },
  ...["light", "dark"].map((scheme) => ({
    name: `84-mode-menu-${scheme}`,
    s: "table",
    w: 1000,
    h: 800,
    scheme,
    steps: menuAbove,
  })),
  { name: "85-copy", s: "stopped", w: 1000, h: 800, steps: copyShows },
  {
    name: "86-waiting-line",
    s: "gate-card-far",
    w: 1000,
    h: 700,
    steps: lineMovesNothing,
  },
  ...["light", "dark"].map((scheme) => ({
    name: `87-waiting-look-${scheme}`,
    s: "scroll",
    w: 1000,
    h: 700,
    scheme,
    act: (page) =>
      page.evaluate(() => {
        document.querySelector(".rows").scrollTop = 0;
      }),
  })),
  ...[1000, 1440].map((w) => ({
    name: `92-waiting-column-${w}`,
    s: "scroll",
    w,
    h: 700,
    act: (page) =>
      page.evaluate(() => {
        document.querySelector(".rows").scrollTop = 0;
      }),
    check: oneColumn,
    arg: { column: ".composer-box", parts: [".waiting-line"], bar: ".rows" },
  })),
  ...[
    [1440, 900],
    [720, 480],
  ].map(([w, h]) => ({
    name: `98-back-lines-up-${w}`,
    s: "settings",
    w,
    h,
    steps: backLinesUp,
  })),
  ...[720, 1000, 1440].flatMap((w) => [
    {
      name: `95-no-sidebar-chat-${w}`,
      s: "chat",
      w,
      h: 800,
      steps: sidebarHidden({
        column: ".rows-inner",
        parts: [".chat-header-inner", ".composer-box"],
        bar: ".rows",
      }),
    },
    {
      name: `96-no-sidebar-settings-${w}`,
      s: "settings",
      w,
      h: 800,
      act: (page) => page.getByLabel("Completion criteria").fill("changed"),
      steps: sidebarHidden({
        column: ".settings-inner",
        parts: [
          ".page-strip .settings-head-inner",
          ".settings-head .settings-head-inner",
          ".save-bar-inner",
        ],
        bar: ".settings-body",
      }),
    },
    {
      name: `97-no-sidebar-form-${w}`,
      s: "form",
      w,
      h: 800,
      steps: sidebarHidden({
        column: ".settings-inner",
        parts: [".save-bar-inner"],
        bar: ".settings-body",
      }),
    },
  ]),
  ...[
    [1000, 700],
    [720, 480],
  ].flatMap(([w, h]) => [
    ...[60, 2].map((n) => ({
      name: `93-held-${n}-changes-${w}`,
      s: `settings-held-${n}`,
      w,
      h,
      steps: heldCard(n),
    })),
    {
      name: `94-section-links-${w}`,
      s: "settings",
      w,
      h,
      steps: sectionLinks,
    },
  ]),
  {
    name: "88-new-chat",
    s: "setup",
    w: 1000,
    h: 800,
    check: newChat,
    arg: { centred: true },
  },
  {
    name: "89-new-chat-small",
    s: "setup",
    w: 720,
    h: 480,
    check: newChat,
    arg: { centred: false },
  },
  ...[1000, 1440].map((w) => ({
    name: `90-setup-column-${w}`,
    s: "setup",
    w,
    h: 800,
    check: oneColumn,
    arg: { column: ".composer-box", parts: [".setup-card"], bar: ".rows" },
  })),
  ...["light", "dark"].map((scheme) => ({
    name: `91-setup-edge-${scheme}`,
    s: "setup",
    w: 1000,
    h: 800,
    scheme,
    check: setupEdge,
  })),
  ...["settings", "form"].flatMap((s) => [
    ...["light", "dark", "forced"].map((look) => ({
      name: `100-keys-${s}-${look}`,
      s,
      w: 1000,
      h: 800,
      scheme: look === "dark" ? "dark" : "light",
      forcedColors: look === "forced" ? "active" : "none",
      steps: byKey,
    })),
    {
      name: `102-forced-${s}`,
      s,
      w: 1440,
      h: 2600,
      forcedColors: "active",
      act: (page) =>
        s === "form"
          ? page.getByRole("button", { name: "Tick all" }).click()
          : undefined,
      check: systemEdges,
      arg: { off: true },
    },
  ]),
  ...[undefined, "28px"].flatMap((rootFont) => {
    const size = rootFont === undefined ? "100" : "200";
    const small = { w: 720, h: 480, rootFont };
    return [
      {
        name: `101-longest-field-${size}`,
        s: "settings",
        ...small,
        steps: longestField,
        check: insideColumn,
        arg: {
          column: ".settings-inner",
          parts: [
            ".field-label",
            ".field textarea",
            ".field-error",
            ".field-hidden",
            ".field .help",
            ".choice-options label",
          ],
        },
      },
      {
        name: `103-long-entries-form-${size}`,
        s: "form",
        ...small,
        look: async (page, arg) => [
          ...(await page.evaluate(longEntries, arg)),
          ...(await page.evaluate(insideColumn, {
            column: ".settings-inner",
            parts: [".entry", ".entry code", ".entry button"],
          })),
        ],
        arg: { entry: ".entry", text: "code" },
      },
      {
        name: `103-long-entries-globs-${size}`,
        s: "settings",
        ...small,
        act: async (page) => {
          for (const glob of await page.getByLabel("Test files").all()) {
            if (await glob.evaluate((el) => el.tagName === "TEXTAREA")) {
              await glob.fill("x".repeat(200));
            }
          }
        },
        look: async (page, arg) => [
          ...(await page.evaluate(longEntries, arg)),
          ...(await page.evaluate(insideColumn, {
            column: ".settings-inner",
            parts: [".entry", ".entry textarea", ".entry button"],
          })),
        ],
        arg: { entry: ".entry:has(textarea)", text: "textarea" },
      },
      {
        name: `103-long-entries-rules-${size}`,
        s: "settings",
        ...small,
        look: async (page, arg) => [
          ...(await page.evaluate(longEntries, arg)),
          ...(await page.evaluate(insideColumn, {
            column: ".settings-inner",
            parts: ["tbody td:first-child", "tbody button"],
          })),
        ],
        arg: { entry: ".main tbody tr", text: "code" },
      },
      {
        name: `104-headings-${size}`,
        s: "settings",
        w: 1440,
        h: 900,
        steps: (page) => headingLooks(page, { rootFont: rootFont ?? "14px" }),
      },
      {
        name: `108-card-headings-${size}`,
        s: "settings",
        w: 1440,
        h: 900,
        steps: (page) => cardHeadings(page, { rootFont }),
      },
      ...["long-fold", "gate-strip-long"].map((s) => ({
        name: `109-longest-${s}-${size}`,
        s,
        ...small,
        steps: longestFolds,
        check: insideColumn,
        arg: { column: ".rows", parts: [".row"] },
      })),
      ...[
        ["review-full", ".review-card", ".rows"],
        ["gate-card-long", "[data-card]", ".rows"],
        ["settings-held-60", ".held-config", ".settings-inner"],
      ].map(([s, card, column]) => ({
        name: `110-full-${s}-${size}`,
        s,
        ...small,
        steps: fullCard(card, column),
      })),
    ];
  }),
  ...["light", "dark", "forced"].map((look) => ({
    name: `105-card-weights-${look}`,
    s: "setup",
    w: 1440,
    h: 900,
    scheme: look === "dark" ? "dark" : "light",
    forcedColors: look === "forced" ? "active" : "none",
    steps: (page) => cardWeights(page, { forced: look === "forced" }),
  })),
  ...["light", "dark"].flatMap((scheme) => [
    ...EVERY.map((states, i) => ({
      name: `106-accent-${scheme}-${i}`,
      s: states[0],
      w: 1440,
      h: 900,
      scheme,
      steps: noAccentIn(states),
    })),
    {
      name: `106-accent-goes-${scheme}`,
      s: "chat",
      w: 1440,
      h: 900,
      scheme,
      steps: accentGoes,
    },
    ...["chat", "review-open", "gate-card", "settings", "form", "delete"].map(
      (s) => ({
        name: `107-accent-buttons-${s}-${scheme}`,
        s,
        w: 1440,
        h: 900,
        scheme,
        steps: noAccentOn([s]),
      }),
    ),
  ]),
  ...[
    ["shell", false],
    ["review", true],
    ["gate-card", true],
    ["notices", true],
    ["delete", true],
  ].map(([s, off]) => ({
    name: `102-forced-${s}`,
    s,
    w: 1440,
    h: 900,
    forcedColors: "active",
    check: systemEdges,
    arg: { off },
  })),
  ...[
    [1000, 700],
    [1440, 900],
  ].map(([w, h]) => ({
    name: `111-many-notices-${w}`,
    s: "many-notices",
    w,
    h,
    steps: manyNotices,
  })),
  ...["light", "dark", "forced"].flatMap((look) =>
    [1, 2].map((scale) => ({
      name: `112-icons-${look}-${scale}00`,
      s: "chat",
      w: 1440,
      h: 900,
      scheme: look === "dark" ? "dark" : "light",
      forcedColors: look === "forced" ? "active" : "none",
      steps: allIconLooks(
        ["chat", "gate-strip", "notices", "long-path"],
        scale,
      ),
    })),
  ),
  {
    name: "178-diff-heights",
    s: "running",
    w: 720,
    h: 480,
    steps: diffHeights,
  },
  ...Object.entries({
    "113-icon-presses": ["notices", iconPresses],
    "114-moves": ["table", whatMoves(false)],
    "115-closes-at-once": ["table", closesAtOnce],
    "116-fades-once": ["table", fadesOnce],
    "117-out-of-sight": ["table", outOfSight],
    "118-two-at-once": ["running", twoAtOnce],
    "119-first-frame": ["table", firstFrame],
    "120-nothing-moves": ["table", nothingMoves],
  }).map(([name, [s, steps]]) => ({ name, s, w: 1440, h: 900, steps })),
  ...["middle", "end", "streaming", "top"].flatMap((where) =>
    ["mouse", "Enter"].map((by) => ({
      name: `121-fold-stays-${where}-${by}`,
      s: "long-chat",
      w: 1440,
      h: 900,
      steps: foldStays(where, by),
    })),
  ),
  {
    name: "122-reduced-motion",
    s: "table",
    w: 1440,
    h: 900,
    reducedMotion: "reduce",
    steps: whatMoves(true),
  },
  ...Object.entries({
    "123-narrow-limit": ["table", narrowLimit],
    "124-starts-hidden": ["table", startsHidden],
    "125-lies-over": ["table", liesOver],
    "126-sidebar-keys": ["table", sidebarKeys],
    "127-dialogs-over": ["table", dialogsOver],
    "128-resize-live": ["running", resizeWhileLive],
    "129-layer-light": ["table", layerLooks(false)],
    "129-layer-dark": ["table", layerLooks(false), { scheme: "dark" }],
    "129-layer-forced": ["table", layerLooks(true), { forcedColors: "active" }],
    "131-worst-pile": ["waiting-two", worstPile],
    "132-gives-way": ["new-ready", givesWay],
    "133-peeks": ["table", peeks],
    "134-one-area": ["waiting-two", oneArea],
    "135-low-pages": ["settings", lowPages],
    "136-status-line": ["status-long", statusLine],
    "137-dialogs-fit": ["delete", dialogsFit],
    "138-cards-fit": ["setup", cardsFit],
    "138-held-low": ["settings-held-5", heldLow],
    "139-small-menus": ["table", smallMenus, { rootFont: "28px" }],
    "140-tall-opens-100": ["running", tallOpens(14)],
    "140-tall-opens-200": ["running", tallOpens(28)],
    "141-tall-pinned": ["ask-tall", tallPinned],
    "141-tall-words": ["ask-tall-word", tallWords],
    "141-tall-clear-light": ["ask-tall", tallClear],
    "141-tall-clear-dark": ["ask-tall", tallClear, { scheme: "dark" }],
    "141-tall-clear-forced": [
      "ask-tall",
      tallClear,
      { forcedColors: "active" },
    ],
    "142-four-lines": ["ask-tall", fourLines],
    "143-tall-while": ["ask-tall", tallWhile],
    "144-long-content-small": [
      "long-content",
      longContent,
      { rootFont: "28px" },
    ],
    "144-long-content-large": [
      "long-content",
      longContent,
      { w: 2560, h: 1440 },
    ],
    "146-slide": ["table", slideMoves(false)],
    "146-slide-reduced": [
      "table",
      slideMoves(true),
      { reducedMotion: "reduce" },
    ],
  }).map(([name, [s, steps, more]]) => ({
    name,
    s,
    w: 720,
    h: 480,
    steps,
    ...more,
  })),
  ...["light", "dark"].map((scheme) => ({
    name: `180-not-sent-${scheme}`,
    s: "not-sent",
    w: 720,
    h: 480,
    scheme,
    steps: notSent,
  })),
  ...["light", "dark"].map((scheme) => ({
    name: `181-try-again-${scheme}`,
    s: "stopped-outage",
    w: 720,
    h: 480,
    scheme,
    steps: goOnAgain([
      ["stopped-outage", "Try again"],
      ["stopped-rate", "Try again"],
    ]),
  })),
  ...["light", "dark"].flatMap((scheme) =>
    Object.entries({
      "182-resume": [
        "stopped-restart",
        goOnAgain([["stopped-restart", "Resume"]]),
      ],
      "183-newest": ["newest", jumpToNewest],
      "184-keys": ["keys", keyList],
      "185-path": ["stopped", pathParts],
      "187-rename": ["rename", renameChat],
    }).map(([name, [s, steps]]) => ({
      name: `${name}-${scheme}`,
      s,
      w: 720,
      h: 480,
      scheme,
      steps,
    })),
  ),
  {
    name: "186-tool-details",
    s: "long-chat",
    w: 1000,
    h: 700,
    steps: toolDetails,
  },
  ...[
    "settings",
    "settings-held",
    "settings-held-2",
    "settings-held-60",
    "settings-unreadable",
    "settings-auto",
    "form",
  ].map((s) => ({
    name: `178-back-stays-${s}`,
    s,
    w: 720,
    h: 480,
    steps: backStays(s),
  })),
  ...["settings", "form", "memory-list", "memory-version"].flatMap((s) =>
    [14, 28].map((px) => ({
      name: `179-line-at-edges-${s}-${px}`,
      s,
      w: 1000,
      h: 680,
      steps: lineAtEdges(s, px),
    })),
  ),
  ...["light", "dark", "forced"].flatMap((look) =>
    [
      [1440, 900, 14],
      [1440, 900, 28],
      [720, 480, 14],
    ].map(([w, h, px]) => ({
      name: `145-dot-${look}-${w}-${px}`,
      s: "table",
      w,
      h,
      rootFont: `${px}px`,
      scheme: look === "dark" ? "dark" : "light",
      forcedColors: look === "forced" ? "active" : "none",
      steps: dotLooks(look === "forced"),
    })),
  ),
  ...SIZES.flatMap(([w, h, px]) =>
    [0, 1, 2, 3].map((part) => ({
      name: `130-pass-mark-${w}x${h}-${px}-${part}`,
      s: "table",
      w,
      h,
      rootFont: `${px}px`,
      steps: passMark(PASS_MARK.filter((_, i) => i % 4 === part)),
    })),
  ),
  ...[0, 1, 2, 3].map((part) => ({
    name: `130-pass-mark-dark-${part}`,
    s: "table",
    w: 720,
    h: 480,
    rootFont: "28px",
    scheme: "dark",
    steps: passMark(PASS_MARK.filter((_, i) => i % 4 === part)),
  })),
  ...["light", "dark"].flatMap((scheme) =>
    MEMORY_SIZES.map(([w, h, px]) => ({
      name: `150-memory-fits-${w}x${h}-${px}-${scheme}`,
      s: "memory-list",
      w,
      h,
      rootFont: `${px}px`,
      scheme,
      steps: memoryFits,
    })),
  ),
  ...Object.entries({
    "151-memory-narrow": memoryNarrow,
    "152-memory-column": memoryColumn,
    "153-memory-low": memoryLow,
    "154-memory-dialogs": memoryDialogs,
    "155-memory-deep": memoryDeep,
    "156-memory-marks-light": memoryMarks,
    "156-memory-marks-dark": memoryMarks,
    "157-memory-card": memoryCard,
    "158-memory-diff": memoryDiff,
    "159-memory-accept": memoryAccept,
    "160-memory-empty": memoryEmpty,
    "161-memory-boxes": memoryBoxes,
    "162-memory-form": memoryForm,
    "163-memory-choices": memoryChoices,
    "164-memory-user-marks": memoryUserMarks,
    "165-memory-primary-light": memoryPrimary,
    "165-memory-primary-dark": memoryPrimary,
    "167-memory-again": memoryAgain,
    "168-memory-task-line": memoryTaskLine,
    "169-memory-task-notice": memoryTaskNotice,
    "170-memory-task-back": memoryTaskBack,
    "171-memory-late-counts": memoryLateCounts,
    "173-memory-found-light": memoryFound,
    "173-memory-found-dark": memoryFound,
    "174-memory-failed-light": memoryFailed,
    "174-memory-failed-dark": memoryFailed,
    "175-memory-needs": memoryNeeds,
    "176-memory-spaces": memorySpaces,
    "177-memory-failed-low": memoryFailedLow,
    "172-memory-count-marks-light": memoryCountMarks,
    "172-memory-count-marks-dark": memoryCountMarks,
    "166-memory-draft-marks-light": memoryDraftMarks,
    "166-memory-draft-marks-dark": memoryDraftMarks,
  }).map(([name, steps]) => ({
    name,
    s: "memory-list",
    w: 1000,
    h: 700,
    scheme: name.endsWith("dark") ? "dark" : "light",
    steps,
  })),
  ...["light", "dark"].flatMap((scheme) =>
    [
      "changes",
      "changes-hidden",
      "changes-long",
      "changes-many",
      "changes-card",
      "changes-held",
      "changes-over",
      "changes-failed",
    ].flatMap((s) =>
      MEMORY_SIZES.map(([w, h, px]) => ({
        name: `190-${s}-${w}-${px}-${scheme}`,
        s,
        w,
        h,
        rootFont: `${px}px`,
        opensLarge: true,
        scheme,
        steps: changesFit,
      })),
    ),
  ),
  ...["light", "dark"].flatMap((scheme) =>
    ["changes-note", "changes-notes", "changes-leave", "changes-moved"].flatMap(
      (s) =>
        MEMORY_SIZES.map(([w, h, px]) => ({
          name: `195-${s}-${w}-${px}-${scheme}`,
          s,
          w,
          h,
          rootFont: `${px}px`,
          scheme,
          steps: changesNotes,
        })),
    ),
  ),
  ...[14, 28].flatMap((px) =>
    Object.entries({
      "191-changes-row": ["changes", changesRowStays],
      "191-changes-row-long": ["changes-long", changesRowStays],
      "192-changes-tabs": ["changes", changesTabs],
      "192-changes-tabs-card": ["changes-card", changesTabs],
      "193-changes-show": ["changes-hidden", changesShow],
      "194-changes-links-gate": ["stage1", changesLinks],
      "194-changes-links-review": ["review-inspect", changesLinks],
      "194-changes-links-full": ["review-full", changesLinks],
      "196-changes-note-field": ["changes-note", changesNoteField],
      "197-changes-note-mark": ["changes-note", changesMark],
      "198-changes-note-keys": ["changes-notes", changesNoteKeys],
      "199-changes-names": ["stage1-settled", changesNames],
    }).map(([name, [s, steps]]) => ({
      name: `${name}-${px}`,
      s,
      w: 720,
      h: 480,
      rootFont: `${px}px`,
      steps,
    })),
  ),
  ...["light", "dark"].flatMap((scheme) =>
    Object.entries({
      "200-plan": planFits,
      "201-plan-long": planShown,
      "202-plan-answered": planFolded,
      "203-summary-working": summaryWorks,
      "204-summary-made": summaryOpens,
      "205-summary-full": fullSoon,
    }).flatMap(([name, steps]) =>
      MEMORY_SIZES.map(([w, h, px]) => ({
        name: `${name}-${w}-${px}-${scheme}`,
        s: name.slice(4),
        w,
        h,
        rootFont: `${px}px`,
        scheme,
        steps,
      })),
    ),
  ),
  ...DREAM_SHOTS,
];

const only = values.only.split(",").filter((x) => x !== "");
const { chromium } = await import(
  values.playwright === undefined
    ? "playwright-core"
    : pathToFileURL(join(values.playwright, "index.mjs")).href
);
const site = values.url === undefined ? await ownSite() : undefined;
const url = values.url ?? `http://127.0.0.1:${site.server.address().port}`;
const out =
  values.out ??
  join(process.env.RUNNER_TEMP ?? tmpdir(), "svapna-ui-checks", "features");
mkdirSync(out, { recursive: true });
// Headless Edge hides scrollbars unless told not to; the app's window shows them.
const browser = await chromium.launch({
  channel: "msedge",
  ignoreDefaultArgs: ["--hide-scrollbars"],
});
async function ownSite() {
  const dir = mkdtempSync(join(tmpdir(), "svapna-preview-"));
  await buildPreview(dir);
  return { dir, server: await serve(dir, await appPolicy()) };
}

const failures = [];
const retried = [];

async function take(shot) {
  let context;
  try {
    context = await openContext(shot);
    return await check(shot, await context.newPage());
  } finally {
    await context?.close().catch(() => undefined);
  }
}

function openContext(shot) {
  return browser.newContext({
    viewport: { width: shot.w, height: shot.h },
    colorScheme: shot.scheme ?? "light",
    forcedColors: shot.forcedColors ?? "none",
    reducedMotion: shot.reducedMotion ?? "no-preference",
    deviceScaleFactor: 1,
    // Some checks read their own screenshot inside the page; ui-checks.mjs tests the policy.
    bypassCSP: true,
    locale: "en-GB",
    timezoneId: "UTC",
  });
}

async function check(shot, page) {
  await page.addInitScript(installSeen);
  await page.addInitScript(installPathCut);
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
  // The page chooses what it shows first when it opens, so there the text has its size from the start.
  if (shot.opensLarge === true) {
    await page.addInitScript((size) => {
      new MutationObserver((_, watch) => {
        if (document.documentElement !== null) {
          document.documentElement.style.fontSize = size;
          watch.disconnect();
        }
      }).observe(document, { childList: true });
    }, shot.rootFont);
  }
  await page.goto(`${url}/preview/index.html?s=${shot.s}`);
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
  if (shot.steps !== undefined) {
    errors.push(...(await shot.steps(page)));
  }
  if (shot.check !== undefined) {
    errors.push(...(await page.evaluate(shot.check, shot.arg)));
  }
  if (shot.look !== undefined) {
    errors.push(...(await shot.look(page, shot.arg)));
  }
  const file = join(out, `${shot.name}.png`);
  // On its own it keeps only the shots of failed checks.
  if (errors.length > 0 || values.out !== undefined) {
    await page.screenshot({ path: file });
  }
  if (errors.length > 0) {
    return errors.slice(0, 3).join(" | ");
  }
  console.log(values.out === undefined ? `PASS ${shot.name}` : `SHOT ${file}`);
  return null;
}

const queue = SHOTS.filter(
  (shot) => only.length === 0 || only.some((o) => shot.name.includes(o)),
);
const total = queue.length;
async function work() {
  for (let shot = queue.shift(); shot !== undefined; shot = queue.shift()) {
    let fault;
    try {
      fault = await take(shot);
    } catch (e) {
      // Only a page that crashed or never loaded is tried again, alone; a check that found a fault is not.
      const lost = /Target crashed|ERR_ABORTED|page\.goto: Timeout/;
      if (lost.test(String(e)) && !shot.again) {
        retried.push({ ...shot, again: true });
        console.log(`AGAIN ${shot.name}: ${String(e).split("\n")[0]}`);
        continue;
      }
      fault = String(e).split("\n")[0];
    }
    if (fault !== null) {
      failures.push(`${shot.name}: ${fault}`);
      console.log(`FAIL ${failures.at(-1)}`);
    }
  }
}
try {
  await Promise.all(Array.from({ length: Number(values.pages) }, work));
  queue.push(...retried);
  await work();
} finally {
  await browser.close();
  if (site !== undefined) {
    site.server.close();
    rmSync(site.dir, { recursive: true, force: true });
  }
}
if (total === 0) {
  console.log(`FAIL no shot matches --only=${values.only}`);
}
const again = retried.map((shot) => shot.name).join(", ");
const summary = `${total} checks, ${failures.length} failed${again === "" ? "" : `, tried again: ${again}`}`;
console.log(summary);
if (process.env.GITHUB_STEP_SUMMARY) {
  const list = failures.map((f) => `- FAIL ${f}`).join("\n");
  appendFileSync(
    process.env.GITHUB_STEP_SUMMARY,
    `\n### Feature checks\n\n${summary}\n${list}\n`,
  );
}
process.exit(failures.length > 0 || total === 0 ? 1 : 0);
