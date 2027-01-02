// The browser part of b8-pictures-tests.md for ui-shots.mjs: T-PC-41 to 44, in the `pictures` states of the preview.
const SIZES = [14, 28];
const MOST_HIGH = 160;
// What the worst case leaves of the chat at least, a line and its gap.
const LEAST_CHAT = 32;
const RUNS = 200;
const shape = (width, height, number) => ({
  id: `shape-${width}-${height}-${number}`,
  number,
  type: "image/png",
  width,
  height,
  bytes: 1000,
  sha256: String(number).padStart(64, "0"),
});
const nameOf = ({ number, width, height }) =>
  `Picture ${number}, ${width} by ${height}`;
const said = (id, text, pictures, origin = "typed") => ({
  type: "userMessage",
  messageId: id,
  spans: [{ text, origin }],
  ...(pictures === undefined ? {} : { pictures }),
});
const push = (page, events) =>
  page.evaluate((list) => globalThis.pushEvent(...list), events);
const loaded = (page, name) =>
  page
    .locator(`.sent-picture[aria-label="${name}"] img`)
    .evaluate((img) => img.decode());

// Runs in the page: what of a sent picture breaks WI2's sizes.
function sizesOf(most) {
  const { document } = globalThis;
  const wrong = [];
  const all = [...document.querySelectorAll(".sent-picture")];
  for (const el of all) {
    const name = el.getAttribute("aria-label");
    const message = el.closest(".sent-pictures").parentElement;
    const [box, inside] = [el, message].map((e) => e.getBoundingClientRect());
    if (box.height > most + 0.5) {
      wrong.push(`${name} is ${box.height} px high`);
    }
    if (box.left < inside.left - 0.5 || box.right > inside.right + 0.5) {
      wrong.push(
        `${name}: ${box.left} to ${box.right}, its message ${inside.left} to ${inside.right}`,
      );
    }
    if (box.width < 24 || box.height < 24) {
      wrong.push(`${name} is ${box.width}x${box.height}, hard to hit`);
    }
  }
  return { wrong, count: all.length };
}

const WIDE = shape(2576, 200, 31);
const TALL = shape(200, 2576, 32);

// T-PC-41 (WI2, WI3): every shape is at most 160 px high and inside its message.
async function kindsFit(page) {
  const shapes = [WIDE, TALL, shape(12, 12, 33), shape(800, 600, 34)];
  await push(page, [said("u31", "Of every shape.", shapes)]);
  await loaded(page, nameOf(shapes.at(-1)));
  const { wrong, count } = await page.evaluate(sizesOf, MOST_HIGH);
  if (count < 2) {
    wrong.push(`${count} pictures`);
  }
  wrong.push(...(await page.evaluate(() => globalThis.fits())));
  return wrong;
}

// Runs in the page: whether the large picture is whole, undistorted and inside the window's width.
function largeNow(name) {
  const { document, innerWidth, innerHeight } = globalThis;
  const img = document.querySelector(".large-picture img");
  if (img === null) {
    return [`${name}: no large picture`];
  }
  const wrong = img.alt === name ? [] : [`${name}: its name is "${img.alt}"`];
  const r = img.getBoundingClientRect();
  const isWhole =
    r.left >= 0 &&
    r.right <= innerWidth &&
    r.top >= 0 &&
    r.bottom <= innerHeight;
  if (!isWhole) {
    wrong.push(
      `${name}: ${[r.left, r.top, r.right, r.bottom].map(Math.round)}`,
    );
  }
  const [is, want] = [
    img.clientWidth / img.clientHeight,
    img.naturalWidth / img.naturalHeight,
  ];
  if (Math.abs(is / want - 1) > 0.05) {
    wrong.push(`${name}: pulled out of shape, ${is} not ${want}`);
  }
  return wrong;
}

// A run goes in the chat; its Stop.
async function runs(page) {
  await push(page, [{ type: "taskState", taskId: "t2", state: "running" }]);
  await page.evaluate(() =>
    globalThis.pushToApp("chat.stateChanged", {
      chatId: "c1",
      state: "running",
      lastSeq: 1000,
      pendingAsk: false,
      pendingReviewId: null,
      pendingGateCardId: null,
    }),
  );
  const stop = page.getByRole("button", { name: "Stop", exact: true });
  await stop.waitFor();
  return stop;
}

// T-PC-41 (WI2, WI3): large by mouse and by keyboard while a run goes; Escape closes it alone and the focus goes back.
async function large(page) {
  const wrong = [];
  const asked = [];
  page.on("console", (m) => {
    if (m.type() === "debug") {
      asked.push(m.text());
    }
  });
  await push(page, [said("u31", "A wide one and a tall one.", [WIDE, TALL])]);
  const stop = await runs(page);
  for (const picture of [WIDE, TALL]) {
    const name = nameOf(picture);
    await loaded(page, name);
    const button = page.locator(`.sent-picture[aria-label="${name}"]`);
    for (const how of ["click", "Enter", "Space"]) {
      await button.scrollIntoViewIfNeeded();
      if (how === "click") {
        await button.click();
      } else {
        await button.focus();
        await page.keyboard.press(how);
      }
      await page.locator("dialog[open]").waitFor();
      await page.waitForTimeout(150);
      wrong.push(...(await page.evaluate(largeNow, name)));
      await page.keyboard.press("Escape");
      await page.locator("dialog[open]").waitFor({ state: "detached" });
      const isBack = await button.evaluate(
        (el) => el === globalThis.document.activeElement,
      );
      if (!isBack) {
        wrong.push(`${name}, ${how}: the focus isn't back on it`);
      }
    }
  }
  if (!(await stop.isVisible()) || asked.some((a) => a.includes("cancel"))) {
    wrong.push("Escape stopped the run");
  }
  return wrong;
}

// T-PC-41 (WI3): the keyboard alone opens a picture, uses it again and gets to the delete; both answers are in view, Keep it goes back to the large view, and Escape closes it all with nothing deleted.
async function byKeys(page) {
  const wrong = [];
  const asked = [];
  page.on("console", (m) => asked.push(m.text()));
  const button = page.locator(".sent-picture").first();
  const tabTo = async (name) => {
    for (let i = 0; i < 6; i += 1) {
      const now = await page.evaluate(() =>
        globalThis.document.activeElement.textContent.trim(),
      );
      if (now === name) {
        return;
      }
      await page.keyboard.press("Tab");
    }
    wrong.push(`Tab doesn't reach ${name}`);
  };
  await button.focus();
  await page.keyboard.press("Enter");
  await tabTo("Use again");
  await page.keyboard.press("Enter");
  await page.locator(".box-picture:not(.reading)").waitFor();
  await button.focus();
  await page.keyboard.press("Enter");
  await tabTo("Delete picture");
  await page.keyboard.press("Enter");
  const question = page.getByText("Delete this picture?");
  const dialog = page.locator("dialog[open]");
  await question.waitFor();
  wrong.push(
    ...(await dialog.evaluate((root) =>
      ["Keep it", "Delete picture"].flatMap((name) =>
        globalThis.seen(globalThis.byName(name, root), name),
      ),
    )),
  );
  await tabTo("Keep it");
  await page.keyboard.press("Enter");
  await question.waitFor({ state: "detached" });
  if (!(await dialog.isVisible())) {
    wrong.push("Keep it closed the large view");
  }
  await tabTo("Delete picture");
  await page.keyboard.press("Enter");
  await question.waitFor();
  await page.keyboard.press("Escape");
  await dialog.waitFor({ state: "detached" });
  const isBack = await button.evaluate(
    (el) => el === globalThis.document.activeElement,
  );
  if (!isBack) {
    wrong.push("after Escape in the question the focus isn't back");
  }
  if (asked.some((a) => a.includes("chat.deletePicture"))) {
    wrong.push("Escape or Keep it deleted the picture");
  }
  return wrong;
}

const twoHundred = (hasPictures) =>
  Array.from({ length: RUNS }, (_, i) =>
    said(
      `many${i}`,
      `Message ${i + 1} of them.`,
      hasPictures ? [shape(800, 600, i + 100)] : undefined,
    ),
  );
const LAST = `Message ${RUNS} of them.`;

// Runs in the page before its own code: which `blob:` addresses are in use.
function countAddresses() {
  const { URL } = globalThis;
  const inUse = new Set();
  const [make, giveBack] = [URL.createObjectURL, URL.revokeObjectURL];
  URL.createObjectURL = (blob) => {
    const made = make.call(URL, blob);
    inUse.add(made);
    return made;
  };
  URL.revokeObjectURL = (address) => {
    inUse.delete(address);
    giveBack.call(URL, address);
  };
  globalThis.addressesInUse = () => inUse.size;
}

// Runs in the page: the milliseconds from opening the chat until its last message is laid out in view.
function opening(last) {
  const { document, performance, MessageChannel } = globalThis;
  return new Promise((done, fail) => {
    const { port1, port2 } = new MessageChannel();
    const from = performance.now();
    port1.onmessage = () => {
      const rows = document.querySelector(".rows")?.getBoundingClientRect();
      const found = [...document.querySelectorAll(".rows .bubble")].find(
        (el) => el.textContent === last,
      );
      const r = found?.getBoundingClientRect();
      if (rows && r && r.height > 0 && r.top < rows.bottom && r.top > 0) {
        done(performance.now() - from);
      } else if (performance.now() - from > 10_000) {
        fail(new Error("the chat never showed its last message"));
      } else {
        port2.postMessage(null);
      }
    };
    globalThis.openChat("c1");
    port2.postMessage(null);
  });
}

const leave = async (page) => {
  await page.evaluate(() => globalThis.openChat("c2"));
  await page.waitForTimeout(250);
};

// A second page beside the shot's own, with 200 messages, with or without a picture each.
async function manyPage(page, hasPictures) {
  const its = await page.context().newPage();
  const asked = [];
  its.on("console", (m) => {
    if (m.type() === "debug" && m.text().startsWith("relay chat.picture ")) {
      asked.push(m.text());
    }
  });
  await its.addInitScript(countAddresses);
  await its.goto(page.url());
  await its.waitForTimeout(900);
  await push(its, twoHundred(hasPictures));
  await its.waitForTimeout(400);
  await leave(its);
  return { its, asked };
}

// T-PC-42 (WI4): a chat with 200 pictures opens as fast as its twin without, the best of three within 10%; a busy machine gets more tries, for a minute.
async function opensAsFast(page) {
  const sides = [await manyPage(page, true), await manyPage(page, false)];
  const best = [Infinity, Infinity];
  const end = Date.now() + 60_000;
  for (let round = 0; Date.now() < end; round += 1) {
    for (const [i, { its }] of sides.entries()) {
      await its.bringToFront();
      best[i] = Math.min(best[i], await its.evaluate(opening, LAST));
      await its.waitForTimeout(150);
      await leave(its);
    }
    if (round >= 2 && best[0] <= best[1] * 1.1) {
      return [];
    }
  }
  return [
    `${best[0].toFixed(1)} ms with pictures, ${best[1].toFixed(1)} without`,
  ];
}

// Runs in the page: where each picture in view stands now, by its name.
function placesNow() {
  const { document } = globalThis;
  const rows = document.querySelector(".rows").getBoundingClientRect();
  return Object.fromEntries(
    [...document.querySelectorAll(".sent-picture")]
      .map((el) => [el, el.getBoundingClientRect()])
      .filter(([, r]) => r.bottom > rows.top && r.top < rows.bottom)
      .map(([el, r]) => [el.getAttribute("aria-label"), [r.top, r.height]]),
  );
}

// Ten visits to the chat: what stays in use when it is left, and how much the page grew from the third to the tenth.
async function tenVisits(its) {
  const wrong = [];
  const seen = [];
  await its.bringToFront();
  const client = await its.context().newCDPSession(its);
  for (let visit = 0; visit < 10; visit += 1) {
    await its.evaluate(opening, LAST);
    await its.waitForTimeout(300);
    await leave(its);
    const left = await its.evaluate(() => globalThis.addressesInUse());
    if (left !== 0) {
      wrong.push(`visit ${visit}: ${left} addresses are still in use`);
    }
    await client.send("HeapProfiler.collectGarbage");
    const { nodes } = await client.send("Memory.getDOMCounters");
    const { usedSize } = await client.send("Runtime.getHeapUsage");
    seen.push({ nodes, usedSize });
  }
  const [early, late] = [seen[2], seen[9]];
  const heap = late.usedSize - early.usedSize;
  return { wrong, nodes: late.nodes - early.nodes, heap };
}

// T-PC-42 (WI4, WI5): only pictures near the view are asked for, no line moves when one arrives, and ten visits leave nothing behind.
async function manyStaySmall(page) {
  const wrong = [];
  const { its, asked } = await manyPage(page, true);
  await its.bringToFront();
  asked.length = 0;
  await its.evaluate(opening, LAST);
  await its.waitForTimeout(400);
  await leave(its);
  if (asked.length === 0 || asked.length > 40) {
    wrong.push(`${asked.length} pictures asked for when the chat opened`);
  }
  const other = await manyPage(page, false);
  const [grown, usual] = [await tenVisits(its), await tenVisits(other.its)];
  wrong.push(...grown.wrong);
  if (grown.nodes > usual.nodes || grown.heap > usual.heap + 400_000) {
    wrong.push(`grown: ${JSON.stringify([grown, usual])}`);
  }
  await its.bringToFront();
  await its.evaluate(opening, LAST);
  await its.locator(".rows").hover();
  for (let i = 0; i < 40; i += 1) {
    await its.mouse.wheel(0, -700);
    await its.waitForTimeout(30);
    const before = await its.evaluate(placesNow);
    await its.waitForTimeout(90);
    const after = await its.evaluate(placesNow);
    for (const [name, [top, height]] of Object.entries(before)) {
      const now = after[name];
      if (now && Math.abs(now[0] - top) + Math.abs(now[1] - height) > 1) {
        wrong.push(`${name} moved from ${top} to ${now[0]}`);
      }
    }
  }
  return wrong;
}

const OWN = "https://pictures.invalid/x.png";

// T-PC-43 (WI5): an address in an answer, a tool's output and a pasted text, the address of a picture on screen too: nothing is asked for, no picture shows, its text stands there.
async function noneFromAddress(page) {
  const wrong = [];
  const asked = [];
  page.on("request", (r) => asked.push(r.url()));
  const shown = await page
    .locator(".sent-picture img")
    .first()
    .getAttribute("src");
  const before = await page.locator("img").count();
  const sources = [OWN, shown, "data:image/png;base64,iVBORw0KGgo="];
  const text = [
    ...sources.map((of, i) => `![words${i}](${of})`),
    ...sources.map((of) => `<img src="${of}" alt="a tag">`),
    `[a link](${OWN}?link)`,
  ].join("\n\n");
  const messageId = "m43";
  const call = { callId: "k43", name: "read_file" };
  const args = { path: "notes.md" };
  await push(page, [
    { type: "messageStarted", messageId, role: "model" },
    { type: "textDelta", messageId, partIndex: 0, text },
    { type: "partEnd", messageId, partIndex: 0 },
    { type: "toolCall", messageId, partIndex: 1, ...call, args },
    { type: "messageEnded", messageId, finishReason: "STOP" },
    { type: "toolResult", ...call, outcome: "ok", display: text },
    said("u43", text, undefined, "pasted"),
  ]);
  await page.waitForTimeout(500);
  const folds = page.locator('.rows [aria-expanded="false"]');
  for (let i = (await folds.count()) - 1; i >= 0; i -= 1) {
    await folds.nth(i).click();
  }
  await page.waitForTimeout(500);
  const now = await page.evaluate(() => ({
    images: globalThis.document.querySelectorAll("img").length,
    text: globalThis.document.querySelector(".rows").textContent,
  }));
  if (asked.length > 0) {
    wrong.push(`asked for ${asked.join(", ").slice(0, 300)}`);
  }
  if (now.images !== before) {
    wrong.push(`${now.images} pictures, not ${before}`);
  }
  for (const i of [0, 1, 2]) {
    const times = now.text.split(`words${i}`).length - 1;
    if (times < 3) {
      wrong.push(`words${i} stands there ${times} times, not 3`);
    }
  }
  return wrong;
}

// Runs in the page: which of these pictures the page's policy lets in.
async function whatLoads(sources) {
  const { Blob, Image, URL, document } = globalThis;
  const blocked = [];
  document.addEventListener("securitypolicyviolation", (e) => {
    blocked.push(e.effectiveDirective);
  });
  const own = URL.createObjectURL(
    new Blob(
      ['<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>'],
      {
        type: "image/svg+xml",
      },
    ),
  );
  const load = (src) =>
    new Promise((done) => {
      const img = new Image();
      img.onload = () => done(true);
      img.onerror = () => done(false);
      img.src = src;
    });
  const isBlobIn = await load(own);
  const isIn = [];
  for (const source of sources) {
    isIn.push(await load(source));
  }
  return { isBlobIn, isIn, blocked };
}

// T-PC-43 (WI5): with the app's own policy on, a picture comes from `blob:` alone.
async function policyHolds(page) {
  const context = await page.context().browser().newContext();
  try {
    const its = await context.newPage();
    await its.goto(page.url());
    const sources = [OWN, "data:image/gif;base64,R0lGODlhAQABAAAAACw="];
    const got = await its.evaluate(whatLoads, sources);
    const isHeld =
      got.isBlobIn &&
      got.isIn.every((x) => !x) &&
      got.blocked.join() === "img-src,img-src";
    return isHeld ? [] : [JSON.stringify(got)];
  } finally {
    await context.close();
  }
}

const WARNING =
  "svapna can't check a picture for passwords or keys before it is sent.";

// Runs in the page: what the message box doesn't show whole.
function boxShows({ names, lines }) {
  const { document, innerHeight } = globalThis;
  const wrong = globalThis.fits();
  const composer = document.querySelector(".composer-box").parentElement;
  for (const name of names) {
    wrong.push(...globalThis.seen(globalThis.byName(name), name));
  }
  for (const el of composer.querySelectorAll("*")) {
    if (
      el.scrollWidth > el.clientWidth + 1 &&
      /auto|scroll/.test(globalThis.getComputedStyle(el).overflowX)
    ) {
      wrong.push(`${el.className} scrolls sideways`);
    }
  }
  for (const line of lines) {
    const el = [...document.querySelectorAll(".main p, .main span, .main div")]
      .filter((e) => e.textContent.replace(/\s+/g, " ").includes(line))
      .at(-1);
    const r = el?.getBoundingClientRect();
    if (!r || r.height === 0 || r.top < 0 || r.bottom > innerHeight) {
      wrong.push(`"${line}" isn't in view`);
    }
  }
  const field = document.querySelector(".composer textarea");
  const lineHigh = parseFloat(globalThis.getComputedStyle(field).lineHeight);
  if (field.clientHeight < lineHigh - 1) {
    wrong.push(`${field.clientHeight} px left for the text`);
  }
  for (const el of document.querySelectorAll(".box-picture")) {
    const r = el.getBoundingClientRect();
    if (Math.abs(r.height - 48) > 0.5) {
      wrong.push(`a picture in the box is ${r.height} px high`);
    }
  }
  return wrong;
}

// T-PC-44 (WI1, WI6): the worst case shows the box, its button and the model's name, and each x takes its own picture out, by mouse and by keyboard.
async function worstHolds(page) {
  const names = [".composer textarea", "Stop", ".composer .model"];
  const refusal = "A message takes at most 5 pictures";
  const wrong = await page.evaluate(boxShows, {
    names,
    lines: [WARNING, refusal],
  });
  const { chat } = await page.evaluate(roomNow);
  if (chat < LEAST_CHAT) {
    wrong.push(`${chat} px left for the chat`);
  }
  const outs = page.locator(".box-picture .picture-out");
  const numbers = () => page.locator(".picture-number").allTextContents();
  const all = await numbers();
  if (all.length !== 5) {
    wrong.push(`${all.length} pictures in the box`);
  }
  for (let i = 0; i < all.length; i += 1) {
    const out = outs.nth(i);
    await out.scrollIntoViewIfNeeded();
    const unseen = await out.evaluate(
      (el, n) => globalThis.seen(el, `the x of ${n}`),
      all[i],
    );
    const { width, height } = await out.boundingBox();
    wrong.push(...unseen);
    if (width < 24 || height < 24) {
      wrong.push(`the x of ${all[i]} is ${width}x${height}`);
    }
  }
  await outs.nth(2).click();
  await outs.nth(0).focus();
  await page.keyboard.press("Enter");
  const left = (await numbers()).join();
  if (left !== [all[1], all[3], all[4]].join()) {
    wrong.push(`left after two were taken out: ${left}`);
  }
  return wrong;
}

// Runs in the page: how the chat, the pictures in the box, the text and the lines under it share the room.
function roomNow() {
  const { document, getComputedStyle } = globalThis;
  const isShown = (selector) => {
    const el = document.querySelector(selector);
    return (
      el !== null &&
      el.getClientRects().length > 0 &&
      getComputedStyle(el).opacity === "1"
    );
  };
  const [chat, row, text] = [".rows", ".box-pictures", ".composer-text"].map(
    (selector) => document.querySelector(selector).getBoundingClientRect(),
  );
  return {
    chat: chat.height,
    isBeside:
      row.right <= text.left && row.top < text.bottom && text.top < row.bottom,
    isAbove: row.bottom <= text.top,
    isWarned: isShown(".picture-warning"),
  };
}

// T-PC-44, T-PC-40 (WI1, WI6, MG8, SE1): Send, the model's name and the lines are in view. In a low chat the picture stands beside the text, the chat keeps 180 px, and the warning makes room for a line that stops Send.
const sendHolds = (isLow, line) => async (page) => {
  const isWarned = !isLow || line === undefined;
  const wrong = await page.evaluate(boxShows, {
    names: [".composer textarea", "Send", ".composer .model"],
    lines: [
      ...(isWarned ? [WARNING] : []),
      ...(line === undefined ? [] : [line]),
    ],
  });
  const now = await page.evaluate(roomNow);
  if (Math.round(now.chat) < 180) {
    wrong.push(`${now.chat} px left for the chat`);
  }
  if (isLow ? !now.isBeside : !now.isAbove) {
    wrong.push(`the picture isn't ${isLow ? "beside" : "above"} the text`);
  }
  if (now.isWarned !== isWarned) {
    wrong.push(`the warning is ${now.isWarned ? "shown" : "hidden"}`);
  }
  return wrong;
};

// T-PC-44 (WI1, WI6): of 17 pictures each x is reached by mouse and by keyboard, the row scrolls down in a low chat and never sideways, Send stays in view and is on again with five.
const manyReached = (isLow) => async (page) => {
  const wrong = [];
  const outs = page.locator(".box-picture .picture-out");
  const count = await outs.count();
  if (count !== 17) {
    wrong.push(`${count} pictures in the box`);
  }
  const seen = (el) => globalThis.seen(el, el.getAttribute("aria-label"));
  for (let i = 0; i < count; i += 1) {
    await outs.nth(i).scrollIntoViewIfNeeded();
    wrong.push(...(await outs.nth(i).evaluate(seen)));
  }
  await page.locator(".box-picture").first().focus();
  for (let i = 0; i < count; i += 1) {
    await page.keyboard.press("Tab");
    wrong.push(...(await outs.nth(i).evaluate(seen)));
    const isOn = await outs
      .nth(i)
      .evaluate((el) => el === globalThis.document.activeElement);
    if (!isOn) {
      wrong.push(`Tab doesn't reach the x of picture ${i + 1}`);
    }
    await page.keyboard.press("Tab");
  }
  const row = await page.locator(".box-pictures").evaluate((el) => ({
    isScrolled: el.scrollHeight > el.clientHeight,
    isWide: el.scrollWidth > el.clientWidth,
  }));
  if (row.isScrolled !== isLow || row.isWide) {
    wrong.push(`the row: ${JSON.stringify(row)}`);
  }
  wrong.push(
    ...(await page.evaluate(boxShows, {
      names: [".composer textarea", "Send", ".composer .model"],
      lines: ["A message takes at most 5 pictures. Take 12 pictures out."],
    })),
  );
  const send = page.getByRole("button", { name: "Send", exact: true });
  for (let i = count; i > 5; i -= 1) {
    if (await send.isEnabled()) {
      wrong.push(`Send is on with ${i}`);
    }
    await outs.last().click();
  }
  if (!(await send.isEnabled())) {
    wrong.push("Send is off with five");
  }
  return wrong;
};

// T-PC-44 (WI6): the same while a run goes, with Stop.
async function manyWithStop(page) {
  await runs(page);
  const wrong = await page.evaluate(boxShows, {
    names: [".composer textarea", "Stop", ".composer .model"],
    lines: [],
  });
  const { chat } = await page.evaluate(roomNow);
  if (chat < LEAST_CHAT) {
    wrong.push(`${chat} px left for the chat`);
  }
  return wrong;
}

// T-PC-40 (WI1): "Reading a picture." stands there once a second is over, and at once under reduced motion.
const readingShows = (isStill) => async (page) => {
  const line = page.locator(".picture-reading");
  const wrong = [];
  const text = (await line.textContent()).trim();
  if (text !== "Reading a picture.") {
    wrong.push(`the line is "${text}"`);
  }
  const seen = await line.evaluate((el) => {
    const [motion] = el.getAnimations();
    const now = () => globalThis.getComputedStyle(el).opacity;
    if (motion === undefined) {
      return ["no delay", now()];
    }
    motion.pause();
    return [0, 999, 1000].map((at) => {
      motion.currentTime = at;
      return now();
    });
  });
  const want = isStill ? "no delay,1" : "0,0,1";
  if (seen.join() !== want) {
    wrong.push(`seen: ${seen.join()}, not ${want}`);
  }
  return wrong.concat(
    await page.evaluate(boxShows, {
      names: [".composer textarea", "Send", ".composer .model"],
      lines: [text],
    }),
  );
};

const LOOKS = {
  light: { scheme: "light" },
  dark: { scheme: "dark" },
  contrast: { scheme: "dark", forcedColors: "active" },
};
const BLIND = "Gemini Helium can't read pictures.";
const NO_WORDS = "Add a few words about the picture.";

export const PICTURE_SHOTS = [
  { name: "b8-42-opens", s: "pictures", w: 1000, h: 700, steps: opensAsFast },
  { name: "b8-42-stays", s: "pictures", w: 1000, h: 700, steps: manyStaySmall },
  {
    name: "b8-43-none",
    s: "pictures",
    w: 1000,
    h: 700,
    steps: noneFromAddress,
  },
  { name: "b8-43-policy", s: "pictures", w: 1000, h: 700, steps: policyHolds },
  ...SIZES.flatMap((px) =>
    Object.entries({
      "b8-41-kinds": ["pictures", kindsFit],
      "b8-41-large": ["pictures", large],
      "b8-41-keys": ["pictures-kinds", byKeys],
    }).map(([name, [s, steps]]) => ({
      name: `${name}-${px}`,
      s,
      w: 720,
      h: 480,
      rootFont: `${px}px`,
      steps,
    })),
  ),
  ...SIZES.flatMap((px) =>
    Object.entries(LOOKS).flatMap(([look, how]) =>
      Object.entries({
        "pictures-worst": worstHolds,
        "pictures-many": manyReached(px === 28),
        pictures: sendHolds(px === 28),
        "pictures-blind": sendHolds(px === 28, BLIND),
        "pictures-words": sendHolds(px === 28, NO_WORDS),
      }).map(([s, steps]) => ({
        name: `b8-44-${s}-${px}-${look}`,
        s,
        w: 720,
        h: 480,
        rootFont: `${px}px`,
        ...how,
        steps,
      })),
    ),
  ),
  ...SIZES.flatMap((px) =>
    Object.entries({
      "b8-40-reading": ["pictures-reading", readingShows(false)],
      "b8-40-reading-still": ["pictures-reading", readingShows(true)],
      "b8-44-many-stop": ["pictures-many", manyWithStop],
    }).map(([name, [s, steps]]) => ({
      name: `${name}-${px}`,
      s,
      w: 720,
      h: 480,
      rootFont: `${px}px`,
      reducedMotion: name.endsWith("still") ? "reduce" : "no-preference",
      steps,
    })),
  ),
];
