// UI-3 step 4. SEEN: has a size, lies wholly in the window, and is what a click at its centre and near each corner meets.
function installSeen() {
  window.seen = (el, name) => {
    if (el === null || el === undefined) {
      return [`${name}: not on the page`];
    }
    const r = el.getBoundingClientRect();
    const inside =
      r.width > 0 &&
      r.height > 0 &&
      r.left >= -0.5 &&
      r.top >= -0.5 &&
      r.right <= window.innerWidth + 0.5 &&
      r.bottom <= window.innerHeight + 0.5;
    const spots = [
      [0.5, 0.5],
      [0.12, 0.2],
      [0.88, 0.2],
      [0.12, 0.8],
      [0.88, 0.8],
    ].map(([x, y]) =>
      document.elementFromPoint(r.left + r.width * x, r.top + r.height * y),
    );
    const top = spots.find((t) => t === null || !el.contains(t));
    if (inside && top === undefined) {
      return [];
    }
    const at = [r.left, r.top, r.right, r.bottom].map(Math.round).join(" ");
    return [
      `${name}: at ${at}${top === undefined ? "" : `, under ${top?.className || top?.tagName}`}`,
    ];
  };
  window.byName = (name, root = document) =>
    [...root.querySelectorAll("button")].find(
      (b) =>
        (b.getAttribute("aria-label") ?? b.textContent).trim() === name ||
        b.textContent.replace(/\s+/g, " ").trim() === name,
    );
  // FITS: nothing scrolls sideways, and no control passes the window's edge.
  window.fits = () => {
    const wrong = [];
    for (const el of [
      document.documentElement,
      document.body,
      document.querySelector(".main"),
    ]) {
      if (el.scrollWidth > el.clientWidth) {
        wrong.push(
          `${el.tagName} scrolls sideways: ${el.scrollWidth} in ${el.clientWidth}`,
        );
      }
    }
    for (const el of document.querySelectorAll("button, textarea, input")) {
      const r = el.getBoundingClientRect();
      if (r.width === 0 || el.closest("pre, table, .tool-detail") !== null) {
        continue;
      }
      if (r.left < -0.5 || r.right > window.innerWidth + 0.5) {
        wrong.push(
          `${el.getAttribute("aria-label") ?? el.textContent.slice(0, 30)} is ${r.left} to ${r.right}`,
        );
      }
    }
    return wrong;
  };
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
    page
      .locator(".main")
      .evaluate((el) => el.getBoundingClientRect().width);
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

// NL2, NL2a (U3-56, 60, 61, Q24): it lies over an unmoved page, and a press on the layer meets nothing below.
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
    () =>
      page.getByRole("button", { name: "Show sidebar (Ctrl+B)" }).click(),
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
          window
            .byName("Allow once Y")
            .scrollIntoView({ block: "center" });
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
      const spot =
        at[0] > 270
          ? at
          : null;
      const calls = method === null ? 0 : sent(method);
      await slideOver(page);
      if (spot === null) {
        await page.evaluate(() => {
          document.querySelector(".sidebar").style.width = "8px";
        });
      }
      await page.mouse.click(...at, twice ? { clickCount: 2 } : {});
      await page.waitForTimeout(250);
      const what = `${name}, ${twice ? "double" : "one"} click`;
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
      const stops = await page.locator(".sidebar button:enabled").count();
      if (at.size < Math.min(stops, s === "table" ? stops : 100)) {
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
    const tree = await page.locator("body").ariaSnapshot();
    if (/main|contentinfo|textbox/.test(tree)) {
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
    await (from === "row"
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
      push: () => {
        window.pushToApp("project.ask", {
          askId: "q1",
          folder: "D:\\work\\notes",
          candidates: [{ projectId: "p7", lastKnownPath: "D:\\work\\notes" }],
        });
      },
      start: (p) =>
        p
          .locator(".sidebar")
          .getByRole("button", { name: "New chat in notes" })
          .click(),
      state: "project-question",
    },
    "Delete": {
      start: async (p) => {
        await p
          .locator('[data-chat="c2"]')
          .getByRole("button", { name: /^More for/ })
          .click();
        await p.getByRole("menuitem", { name: "Delete chat" }).click();
      },
      state: "table",
    },
  };
  for (const [what, { state, start }] of Object.entries(cover)) {
    await goTo(page, state);
    if (state === "project-question") {
      await resize(page, 720, 480);
      await page.keyboard.press("Escape");
      await page.waitForTimeout(150);
    }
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
      .getByRole("button", { name: "Cancel" })
      .click();
    await page.waitForTimeout(200);
    wrong.push(...(await isSide(page, `after ${what}`, "over")));
    if (!(await focusIn(page, ".sidebar"))) {
      wrong.push(`after ${what}, focus isn't in the sidebar`);
    }
  }
  return wrong;
}

// NL3, N3 (U3-72): 40 crossings of the limit while an answer streams and things arrive lose and double nothing.
async function resizeWhileLive(page) {
  const wrong = [];
  for (const middle of [false, true]) {
    await goTo(page, "running");
    await page.locator(".composer textarea").fill("half a thought");
    await page.evaluate(() => {
      const el = document.querySelector(".composer textarea");
      el.focus();
      el.setSelectionRange(4, 4);
    });
    if (middle) {
      await page.evaluate(() => {
        const rows = document.querySelector(".rows");
        rows.scrollTop = rows.scrollHeight / 2;
      });
      await page.waitForTimeout(200);
    }
    const topRow = () =>
      page.evaluate(() => {
        const pane = document.querySelector(".rows").getBoundingClientRect();
        return [...document.querySelectorAll(".row-slot")]
          .map((el) => [el.dataset.index, el.getBoundingClientRect()])
          .sort((a, b) => a[1].top - b[1].top)
          .find(([, r]) => r.bottom > pane.top + 1)[0];
      });
    const first = await topRow();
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
          window.pushEvent({ type: "partEnd", messageId: "live", partIndex: 0 });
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
    const what = middle ? "in the middle" : "at the end";
    const now = await page.evaluate(() => {
      const rows = document.querySelector(".rows");
      const box = document.querySelector(".composer textarea");
      return {
        gap: rows.scrollHeight - rows.scrollTop - rows.clientHeight,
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
    if (middle ? (await topRow()) !== first : now.gap > 32) {
      wrong.push(`${what}: moved, ${now.gap} from the end`);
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
  if (/rgba\(.*, 0(\.\d+)?\)|transparent/.test(look.bg) || look.opacity !== "1") {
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
    "Cancel",
  ],
  ["stopped", showing(BOX, "Send")],
  ["read-only", showing(BOX, "Send")],
  ["installing", showing(BOX)],
  ["installed", showing(BOX, "Send")],
  ["onboarding", showing("Stop")],
  ["draft", []],
  ["deleted", []],
  ["empty", showing("New chat")],
  [
    "settings",
    showing("Save"),
    (p) => p.getByLabel("Completion criteria").fill("changed"),
  ],
  ["settings-held-2", showing("Save"), undefined, "Acknowledge"],
  ["settings-unreadable", []],
  ["form", showing("Accept")],
  ["form-again", showing("Accept")],
];

const passMark = (states) => async (page) => {
  const { width, height } = page.viewportSize();
  const px = await page.evaluate(() =>
    parseFloat(getComputedStyle(document.documentElement).fontSize),
  );
  const wrong = [];
  for (const [state, wanted, act, atTop] of states) {
    await goTo(page, state, px);
    await act?.(page);
    await page.waitForTimeout(200);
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
                el,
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
            window.seen(document.activeElement, "the focused row"),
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
      const s = document.querySelector(".new-chat-text, .new-chat-title");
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
        found: s !== null && line !== null,
        S: gone(text) || cut(text),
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
      await goTo(page, "setup", px);
      await page.locator(BOX).fill(lines(10));
      const down = {};
      const heights = Array.from({ length: 53 }, (_, i) => 1000 - i * 10);
      for (const h of heights) {
        await page.setViewportSize({ width: w, height: h });
        await page.waitForTimeout(50);
        const got = await now();
        down[h] = JSON.stringify(got);
        if (!got.found) {
          wrong.push(`${w} at ${px}: nothing to look at`);
          break;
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
          return (
            /auto|scroll/.test(overflowY) &&
            el.scrollHeight > el.clientHeight + 1
          );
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
          p === null ? [] : [p, ...p.querySelectorAll("*")].filter(scrolls),
        );
        const stop = window.byName("Stop", document.querySelector(".main"));
        return [
          ...parts.flatMap((p, i) => (p === null ? [`part ${i} is missing`] : [])),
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
  const remove = page.locator(".queued").getByRole("button", { name: "Remove" });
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
      ...(document.querySelector(".queued + * .waiting-line, .before-composer .waiting-line") === null
        ? []
        : ["PL1's line is inside the area"]),
    ])),
  );
  return wrong;
}

// NL5, look rule 12 (U3-80): in a low window the links scroll away, the save bar stays, and 180 px are left between the fixed parts.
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
              }, name),
            ),
          );
        }
        await page.evaluate(() => {
          for (const s of [".settings-body", ".settings-scroll"]) {
            document.querySelector(s).scrollTop = 1e7;
          }
        });
        await page.waitForTimeout(150);
        const linkSeen = await page.evaluate(
          () =>
            window.seen(
              document.querySelector(".section-links [role=link]"),
              "a link",
            ).length === 0,
        );
        if (linkSeen === low) {
          wrong.push(`${at}: the links are ${linkSeen ? "still" : "not"} there`);
        }
      }
      await page.evaluate(() => {
        for (const s of [".settings-body", ".settings-scroll"]) {
          document.querySelector(s).scrollTop = 1e7;
        }
      });
      await page.waitForTimeout(100);
      const gap = await page.evaluate(() => {
        const bar = document
          .querySelector(".save-bar")
          .getBoundingClientRect();
        const scroller =
          [".settings-scroll", ".settings-body"]
            .map((s) => document.querySelector(s))
            .find((el) => /auto|scroll/.test(getComputedStyle(el).overflowY)) ??
          document.body;
        return {
          room: bar.top - scroller.getBoundingClientRect().top,
          bar: window.seen(
            window.byName("Save") ?? window.byName("Accept"),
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
    for (const [state, act] of [
      ["delete"],
      ["key", (p) => p.locator("dialog button").last().click()],
      ["died"],
      ["connect-error"],
      ["project-question-20"],
      ["auto-notice"],
    ]) {
      await goTo(page, state, px);
      if (state === "key") {
        await page.locator("dialog input").fill("x");
      }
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
          await buttons.last().evaluate((el) => window.seen(el, "the last button")),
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
      ["setup", ".setup-card", ".chat", true],
      ["settings-held-60", ".held-config", ".settings-inner", true],
      ["gate-card-judge", "[data-card]", ".rows", false],
      ["review-full", ".review-card", ".rows", false],
      ["review-tall", ".review-card", ".rows", false],
      [
        "table",
        '.main [role="alertdialog"]',
        ".chat",
        false,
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
              const room = document
                .querySelector(".main")
                .getBoundingClientRect();
              return [
                ...window.fits(),
                ...(r.left < space.left - 0.5 || r.right > space.right + 0.5
                  ? [
                      `the card is ${r.left} to ${r.right}, its column ${space.left} to ${space.right}`,
                    ]
                  : []),
                ...(w && r.height > room.height
                  ? [`the card is ${r.height} tall in ${room.height}`]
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
      ruleScrolls:
        rule !== null && rule.scrollHeight > rule.clientHeight + 1,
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
  const was = (await page.evaluate(
    () => document.querySelector(".rows").scrollTop,
  ));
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
      await page.waitForTimeout(200);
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
              el.closest("pre, .table-scroll, .md-table, .diff, table, .tool-detail, .review-diff, textarea") === null &&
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
  return seen.length > 0 && !later ? [...wrong, "the answer isn't drawn"] : wrong;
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
  await live("idle", 900);
  await page.waitForTimeout(150);
  const plain = await rowHeight();
  await live("running", 901);
  await live("idle", 902);
  await page.waitForTimeout(150);
  const wrong = [];
  if ((await sideNow(page)) === "hidden") {
    await slideOver(page);
  }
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

