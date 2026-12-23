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
      const body = document.querySelector(".settings-body");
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
        column: ".settings-head-inner",
        parts: [".held-config"],
        bar: ".settings-body",
      })),
    ];
  };
}

// UI-1 SP5 (U1-57): a press brings the heading below the links, which stay in view to the page's end.
async function sectionLinks(page) {
  const wrong = [];
  const row = () =>
    page.evaluate(() => {
      const r = document
        .querySelector(".section-links")
        .getBoundingClientRect();
      return { top: r.top, bottom: r.bottom };
    });
  const links = page.locator(".section-links [role=link]");
  const count = await links.count();
  if (count !== 4) {
    wrong.push(`${count} links`);
  }
  for (let i = 0; i < count; i += 1) {
    const name = await links.nth(i).textContent();
    await links.nth(i).click();
    await page.waitForTimeout(400);
    const { bottom } = await row();
    const at = await page.evaluate(() => {
      const el = document.activeElement;
      const r = el.getBoundingClientRect();
      const view = document
        .querySelector(".settings-body")
        .getBoundingClientRect();
      return {
        text: el.textContent,
        top: r.top,
        bottom: r.bottom,
        end: view.bottom,
      };
    });
    if (at.text !== name) {
      wrong.push(`${name}: focus on ${at.text}`);
    }
    if (at.top < bottom - 1 || at.bottom > at.end + 1) {
      wrong.push(`${name}: at ${at.top}, links end at ${bottom}`);
    }
  }
  await page.evaluate(() => {
    const body = document.querySelector(".settings-body");
    body.scrollTop = body.scrollHeight;
  });
  await page.waitForTimeout(100);
  const end = await row();
  if (end.top < 0 || end.bottom <= end.top) {
    wrong.push(`at the page's end the links are at ${end.top}`);
  }
  return wrong;
}

// UI-1 LY2 (U1-79): Back's text starts where the title and the links do, and its focus ring is whole.
async function backLinesUp(page) {
  await page.keyboard.press("Shift");
  await page.locator(".settings-head .back").focus();
  return page.evaluate(() => {
    const wrong = [];
    const textLeft = (selector) => {
      const range = document.createRange();
      range.selectNodeContents(document.querySelector(selector));
      return range.getBoundingClientRect().left;
    };
    const title = textLeft(".settings-head h1");
    for (const part of [".back", ".section-links [role=link]"]) {
      const left = textLeft(`.settings-head ${part}`);
      if (Math.abs(left - title) > 1) {
        wrong.push(`${part} text at ${left}, title at ${title}`);
      }
    }
    const back = document.querySelector(".settings-head .back");
    const style = getComputedStyle(back);
    const ring =
      parseFloat(style.outlineWidth) + parseFloat(style.outlineOffset);
    if (style.outlineStyle === "none" || !(ring > 0)) {
      wrong.push("Back has no focus ring, so this proves nothing");
    }
    const head = document
      .querySelector(".settings-head")
      .getBoundingClientRect();
    const box = back.getBoundingClientRect();
    if (box.left - ring < head.left || box.top - ring < head.top) {
      wrong.push(
        `the ring starts at ${box.left - ring}, ${box.top - ring}, the header at ${head.left}, ${head.top}`,
      );
    }
    return wrong;
  });
}

// UI-1 SB1 (U1-66): with the sidebar hidden the main pane spans the window, nothing scrolls sideways, and the column keeps its edges.
function sidebarHidden(column) {
  return async (page) => {
    await page.keyboard.press("Control+b");
    await page.waitForTimeout(200);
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

// UI-1 MO4 (U1-28): the menu lies above the mode button and inside the window.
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
      ...(items.length === 3 ? [] : [`${items.length} items`]),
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
    '.main button, dialog[open] button, .main textarea, .main input[type="number"]',
  )) {
    if (el.matches(".rows .fold, .new-here, .composer-text")) {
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
      looks[el.disabled ? "off" : "on"].add(style.color);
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

// Opens each state in turn on one page, with the shot's own text size.
async function eachState(page, states, look, rootFont) {
  const wrong = [];
  for (const s of states) {
    await page.goto(page.url().replace(/s=.*/, `s=${s}`));
    await page.waitForTimeout(900);
    if (rootFont !== undefined) {
      await page.evaluate((size) => {
        document.documentElement.style.fontSize = size;
      }, rootFont);
      await page.waitForTimeout(200);
    }
    wrong.push(...(await look(s)).map((w) => `${s}: ${w}`));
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

// Counts what the page asked of the mock relay.
function asks(page) {
  const list = [];
  page.on("console", (m) => {
    const [, method] = /^relay (\S+)/.exec(m.text()) ?? [];
    if (method !== undefined) {
      list.push(method);
    }
  });
  return (method) => list.filter((m) => m === method).length;
}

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

// MOVES: what animates between two looks, without the working dot and the waiting line's delay, which are older than UI-3.
async function watchMoves(page) {
  await page.addInitScript(() => {
    const seen = new WeakSet();
    const moves = [];
    const look = () => {
      for (const a of document.getAnimations()) {
        const old = ["working-pulse", "show-late"].includes(a.animationName);
        if (seen.has(a) || (old && !window.everyMove)) {
          continue;
        }
        seen.add(a);
        const el = a.effect.target;
        const props = a.effect.getKeyframes().flatMap((k) => Object.keys(k));
        moves.push({
          el: `${el.className} ${el.textContent.slice(0, 40)}`,
          ms: a.effect.getTiming().duration,
          props: [...new Set(props)].filter(
            (p) =>
              !["offset", "computedOffset", "easing", "composite"].includes(p),
          ),
        });
      }
    };
    const frame = () => {
      look();
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
    window.takeMoves = () => {
      look();
      return moves.splice(0);
    };
  });
  await page.reload();
  await page.waitForTimeout(900);
}

// What moved during `run`; `want` is how many moves there should be, each of opacity or position over `ms`.
async function movesOf(page, what, want, run, ms = 120) {
  await page.evaluate(() => window.takeMoves());
  await run();
  await page.waitForTimeout(350);
  const moves = await page.evaluate(() => window.takeMoves());
  const wrong = moves
    .filter(
      (m) =>
        m.ms !== ms ||
        m.props.some((p) => !["opacity", "transform", "translate"].includes(p)),
    )
    .map((m) => `${what}: ${m.el} moves ${m.props.join()} for ${m.ms}`);
  return moves.length === want
    ? wrong
    : [
        ...wrong,
        `${what}: ${moves.length} moves, not ${want}: ${moves.map((m) => m.el).join("; ")}`,
      ];
}

const ASKED = {
  type: "permissionAsked",
  askId: "live1",
  callId: "k4",
  tool: "edit_file",
  summary: "src/a.ts",
  reasons: ["defaultAsk"],
  alwaysAllow: null,
  offers: ["allowOnce", "deny"],
  description: null,
};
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
const pushed = (page, ...events) =>
  page.evaluate((list) => window.pushEvent(...list), events);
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

// UI-3 IC4, N3 (U3-46): in the first frame something is drawn, a press on it acts once, and it doesn't move afterwards.
async function firstFrame(page) {
  await watchMoves(page);
  const sent = asks(page);
  const wrong = [];
  const PRESSES = [
    ["running", "[data-ask-live] button", "permission.answer", "push"],
    ["running", "[data-ask-live] button", "permission.answer", "y"],
    ["table", '[role="menu"] button', "chat.create", ".sidebar .row-more"],
    ["review", ".review-card ul .fold", "review.diff", ".review-card .fold"],
  ];
  for (const [state, what, method, how] of PRESSES) {
    wrong.push(
      ...(await eachState(page, [state], async () => {
        await page.evaluate(() => document.activeElement?.blur());
        const before = sent(method);
        const [first, last, hit] = await page.evaluate(
          ([selector, by, event]) =>
            new Promise((done) => {
              const live = by === "push" || by === "y";
              const place = (el) => {
                const r = el.getBoundingClientRect();
                return [r.left, r.top, r.width, r.height];
              };
              let tries = 0;
              const frame = () => {
                const el = document.querySelector(selector);
                if (el === null) {
                  tries++;
                  if (tries > 120) {
                    done([null, null, false]);
                  } else {
                    requestAnimationFrame(frame);
                  }
                  return;
                }
                const at = place(el);
                const top = document.elementFromPoint(
                  at[0] + at[2] / 2,
                  at[1] + at[3] / 2,
                );
                const found = top !== null && el.contains(top);
                if (by === "y") {
                  document.body.dispatchEvent(
                    new KeyboardEvent("keydown", { key: "y", bubbles: true }),
                  );
                } else if (found) {
                  top.dispatchEvent(
                    new MouseEvent("click", { bubbles: true, detail: 1 }),
                  );
                }
                window.setTimeout(() => {
                  done([at, el.isConnected ? place(el) : null, found]);
                }, 300);
              };
              if (live) {
                window.pushEvent(event);
              } else {
                document.querySelector(by).click();
              }
              requestAnimationFrame(frame);
            }),
          [what, how, ASKED],
        );
        const count = sent(method) - before;
        const moved =
          last !== null && [0, 1].some((i) => Math.abs(first[i] - last[i]) > 1);
        return [
          ...(hit ? [] : [`${how}: nothing to press in the first frame`]),
          ...(count === 1 ? [] : [`${how}: ${method} sent ${count} times`]),
          ...(moved
            ? [`${how}: the button went from ${first} to ${last}`]
            : []),
        ];
      })),
    );
  }
  return wrong;
}

// UI-3 IC4, A3 (U3-47): nothing moves while an answer streams, while a long chat opens or scrolls, or when a chat with a card opens.
async function nothingMoves(page) {
  await watchMoves(page);
  const words =
    "Here is a plan.\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n```ts\nconst a = 1;\nconst b = 2;\n```\n\nThat is all of it, and it goes on for a while so that two hundred pieces are sent.";
  return [
    ...(await eachState(page, ["running"], () =>
      movesOf(page, "streaming", 0, async () => {
        await pushed(page, {
          type: "messageStarted",
          messageId: "m9",
          role: "model",
        });
        for (let i = 0; i < 200; i++) {
          await pushed(page, {
            type: "textDelta",
            messageId: "m9",
            partIndex: 0,
            text: words[i % words.length],
          });
        }
      }),
    )),
    ...(await movesOf(page, "opening a long chat", 0, async () => {
      await page.goto(page.url().replace(/s=.*/, "s=long-chat"));
      await page.waitForTimeout(1500);
    })),
    ...(await movesOf(page, "scrolling it", 0, async () => {
      for (let i = 0; i < 400; i++) {
        const top = await page.evaluate(() => {
          const rows = document.querySelector(".rows");
          rows.scrollBy(0, -rows.clientHeight / 2);
          return rows.scrollTop;
        });
        await page.waitForTimeout(16);
        if (top <= 0) {
          break;
        }
      }
    })),
    ...(await movesOf(page, "opening a chat with a card", 0, async () => {
      await page.goto(page.url().replace(/s=.*/, "s=chat"));
      await page.waitForTimeout(1200);
    })),
  ];
}

// UI-3 IC4, N3 (U3-48): the line of a fold with 300 lines under it stays under the pointer in every frame while it opens.
const foldStays = (where, by) => async (page) => {
  const live = where === "streaming";
  const away = where === "middle" || where === "top";
  await page.goto(
    page.url().replace(/s=.*/, `s=${live ? "long-chat-live" : "long-chat"}`),
  );
  await page.waitForTimeout(1200);
  if (away) {
    await page.evaluate(() => {
      const rows = document.querySelector(".rows");
      rows.scrollTo(0, rows.scrollHeight / 2);
    });
    await page.waitForTimeout(400);
  }
  const groups = page.locator(".tool-group .fold");
  const mid = Math.floor((await groups.count()) / 2);
  await (away ? groups.nth(mid) : groups.last()).click();
  await page.waitForTimeout(400);
  const line = page.locator(".row.tool .fold").last();
  if ((await line.count()) === 0) {
    return ["no tool line"];
  }
  if (where === "top") {
    await line.evaluate((el) => {
      const rows = document.querySelector(".rows");
      rows.scrollBy(
        0,
        el.getBoundingClientRect().top - rows.getBoundingClientRect().top,
      );
    });
    await page.waitForTimeout(300);
  }
  const held = await line.elementHandle();
  const box = await held.boundingBox();
  const spot = [box.x + 30, box.y + box.height / 2];
  await page.mouse.move(...spot);
  await held.evaluate((el) => {
    window.tops = [];
    const start = performance.now();
    const frame = () => {
      window.tops.push(el.isConnected ? el.getBoundingClientRect().top : 1e6);
      if (performance.now() - start < 700) {
        requestAnimationFrame(frame);
      }
    };
    frame();
  });
  if (by === "Enter") {
    await held.evaluate((el) => {
      el.focus({ preventScroll: true });
    });
    await page.keyboard.press("Enter");
  } else {
    await page.mouse.down();
    await page.mouse.up();
  }
  await page.waitForTimeout(900);
  return held.evaluate((el, [x, y]) => {
    const { tops } = window;
    const far = Math.max(...tops.map((t) => Math.abs(t - tops[0])));
    const tall = document.querySelector(".tool-detail")?.scrollHeight ?? 0;
    return [
      ...(el.getAttribute("aria-expanded") === "true" ? [] : ["not open"]),
      ...(tops.length > 20 ? [] : [`only ${tops.length} frames`]),
      ...(far <= 1 ? [] : [`the line moved by ${far}`]),
      ...(el.contains(document.elementFromPoint(x, y))
        ? []
        : ["the pointer is off the line"]),
      ...(tall > 200 ? [] : [`the content is ${tall} tall`]),
    ];
  }, spot);
};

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
      arg: { fields: [".card input"], others: [[".card", "Top"]] },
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
        parts: [".settings-head-inner", ".save-bar-inner"],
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
      arg: { off: s === "settings" },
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
      reducedMotion: shot.reducedMotion ?? "no-preference",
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
    if (shot.steps !== undefined) {
      errors.push(...(await shot.steps(page)));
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
