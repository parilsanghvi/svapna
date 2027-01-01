// What ui-shots.mjs and ui-checks.mjs share: the layout rules, and the checks that nothing moves by chance.

// UI-1 LY2 (U1-03): each of `parts` shares the edges of the page's column, which is centred and no wider than the token.
export function oneColumn({ column, parts, bar }) {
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
  const rule = document.createElement("i");
  rule.style.cssText =
    "position:fixed;visibility:hidden;width:var(--content-width)";
  document.body.append(rule);
  const widest = rule.getBoundingClientRect().width;
  rule.remove();
  if (widest === 0) {
    wrong.push("--content-width has no width");
  } else if (col.width > widest) {
    wrong.push(`${column} is ${col.width} wide`);
  }
  const scroller = document.querySelector(bar);
  if (scroller === null) {
    wrong.push(`${bar} is not on the page`);
  } else if (scroller.offsetWidth === scroller.clientWidth) {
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

// The preview page says when a state is drawn.
const ready = (page) =>
  page.waitForSelector("html[data-ready]", {
    state: "attached",
    timeout: 15_000,
  });

// Opens each state in turn on one page, with the shot's own text size.
export async function eachState(page, states, look, rootFont) {
  const wrong = [];
  for (const s of states) {
    await page.goto(page.url().replace(/s=.*/, `s=${s}`));
    await ready(page);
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

// Counts what the page asked of the mock relay.
export function asks(page) {
  const list = [];
  page.on("console", (m) => {
    const [, method] = /^relay (\S+)/.exec(m.text()) ?? [];
    if (method !== undefined) {
      list.push(method);
    }
  });
  return (method) => list.filter((m) => m === method).length;
}

// MOVES: what animates between two looks, without the working dot and the waiting line's delay, which are older than UI-3.
export async function watchMoves(page) {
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
  await ready(page);
  await page.waitForTimeout(900);
}

// What moved during `run`; `want` is how many moves there should be, each of opacity or position over `ms`.
export async function movesOf(page, what, want, run, ms = 120) {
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

export const ASKED = {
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

export const pushed = (page, ...events) =>
  page.evaluate((list) => window.pushEvent(...list), events);

// UI-3 IC4, N3 (U3-46): in the first frame something is drawn, a press on it acts once, and it doesn't move afterwards.
export async function firstFrame(page) {
  await watchMoves(page);
  const sent = asks(page);
  const wrong = [];
  const PRESSES = [
    ["running", "[data-ask-live] button", "permission.answer", "push"],
    ["running", "[data-ask-live] button", "permission.answer", "y"],
    [
      "table",
      '[role="menu"] button',
      "chat.create",
      ".sidebar .row-more",
      "New chat in this folder",
    ],
    ["review", ".review-card ul .fold", "review.diff", ".review-card .fold"],
  ];
  for (const [state, what, method, how, name = ""] of PRESSES) {
    wrong.push(
      ...(await eachState(page, [state], async () => {
        await page.evaluate(() => document.activeElement?.blur());
        const before = sent(method);
        const [first, last, hit] = await page.evaluate(
          ([selector, by, event, text]) =>
            new Promise((done) => {
              const live = by === "push" || by === "y";
              const place = (el) => {
                const r = el.getBoundingClientRect();
                return [r.left, r.top, r.width, r.height];
              };
              let tries = 0;
              const frame = () => {
                const el = [...document.querySelectorAll(selector)].find((e) =>
                  e.textContent.startsWith(text),
                );
                if (el === undefined) {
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
          [what, how, ASKED, name],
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
export async function nothingMoves(page) {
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
      await ready(page);
      await page.waitForTimeout(1500);
    })),
    ...(await page.evaluate(() =>
      document.querySelector(".rows").scrollTop > 0
        ? []
        : ["the long chat opened at its top, so scrolling it proves nothing"],
    )),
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
      await ready(page);
      await page.waitForTimeout(1200);
    })),
  ];
}

// UI-3 IC4, N3 (U3-48): the line of a fold with 300 lines under it stays under the pointer in every frame while it opens.
export const foldStays = (where, by) => async (page) => {
  const live = where === "streaming";
  const away = where === "middle" || where === "top";
  await page.goto(
    page.url().replace(/s=.*/, `s=${live ? "long-chat-live" : "long-chat"}`),
  );
  await ready(page);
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
      ...(tops.length >= 5 ? [] : [`only ${tops.length} frames`]),
      ...(far <= 1 ? [] : [`the line moved by ${far}`]),
      ...(el.contains(document.elementFromPoint(x, y))
        ? []
        : ["the pointer is off the line"]),
      ...(tall > 200 ? [] : [`the content is ${tall} tall`]),
    ];
  }, spot);
};

// The tops of what `watched` names, in every frame while `act` runs, as how far each went.
async function farthest(page, watched, act) {
  await page.evaluate((all) => {
    window.watchedTops = [];
    const start = performance.now();
    const frame = () => {
      window.watchedTops.push(
        all.map(([selector, nth]) => {
          const el = [...document.querySelectorAll(selector)].at(nth);
          return el === undefined ? null : el.getBoundingClientRect().top;
        }),
      );
      if (performance.now() - start < 700) {
        requestAnimationFrame(frame);
      }
    };
    frame();
  }, watched);
  await act();
  await page.waitForTimeout(900);
  const tops = await page.evaluate(() => window.watchedTops);
  return watched.map(([name], i) => {
    const seen = tops.map((t) => t[i]);
    const far = seen.includes(null)
      ? Infinity
      : Math.max(...seen.map((t) => Math.abs(t - seen[0])));
    return { name, far };
  });
}

// T-CU-66: nothing jumps when the list of picked up files opens and shuts by keyboard, or when the line for looking goes.
export async function folderStays(page) {
  const wrong = [];
  const still = (what, moved) => {
    for (const { name, far } of moved) {
      if (far > 1) {
        wrong.push(`${what}: ${name} moved by ${far}`);
      }
    }
  };
  const open = async (state) => {
    await page.goto(page.url().replace(/s=.*/, `s=${state}`));
    await ready(page);
    await page.waitForTimeout(900);
  };
  await page.setViewportSize({ width: 1000, height: 700 });
  await open("folder-picked");
  const line = page.locator(".picked-up .fold").last();
  await line.evaluate((el) => {
    el.focus({ preventScroll: true });
  });
  for (const [key, is] of [
    ["Enter", "true"],
    ["Space", "false"],
  ]) {
    still(
      `the list by ${key}`,
      await farthest(page, [[".picked-up .fold", -1]], () =>
        page.keyboard.press(key),
      ),
    );
    if ((await line.getAttribute("aria-expanded")) !== is) {
      wrong.push(`${key} left the list ${is === "true" ? "shut" : "open"}`);
    }
  }
  await open("folder-checking");
  if ((await page.locator(".rows .working").count()) !== 1) {
    wrong.push("no line for looking");
  }
  still(
    "the line for looking goes",
    await farthest(
      page,
      [
        [".row-slot", -1],
        [".composer textarea", 0],
      ],
      () =>
        page.evaluate(() => {
          const main = { branch: "main", headCommit: "e0b0976c1f" };
          window.pushToApp("chat.workspace", {
            chatId: "c1",
            state: "ready",
            kind: "clone",
            chatBranch: main,
            folderBranch: main,
            catchingUp: false,
          });
        }),
    ),
  );
  if ((await page.locator(".rows .working").count()) !== 0) {
    wrong.push("the line for looking is still there");
  }
  return wrong;
}

// UI-3 step 4. SEEN: has a size, lies wholly in the window, and is what a click at its centre and near each corner meets.
export function installSeen() {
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
  // What scrolls on settings and the form: the body, or in a low window (NL5) the page around it.
  window.settingsView = () => {
    const all = document.querySelector(".settings-scroll");
    return all !== null && getComputedStyle(all).overflowY === "auto"
      ? all
      : document.querySelector(".settings-body");
  };
  // Every match of a selector, or of a button's name: a name that fits two can't tell which is meant.
  window.allNamed = (name, root = document) =>
    name.startsWith(".")
      ? [...document.querySelectorAll(name)]
      : [...root.querySelectorAll("button")].filter(
          (b) =>
            (b.getAttribute("aria-label") ?? b.textContent).trim() === name ||
            b.textContent.replace(/\s+/g, " ").trim() === name,
        );
  window.byName = (name, root = document) => {
    const all = window.allNamed(name, root);
    if (all.length > 1) {
      throw new Error(`${name}: ${all.length} controls have this name`);
    }
    return all[0];
  };
  // FITS: nothing scrolls sideways, and no control passes the window's edge.
  window.fits = () => {
    const wrong = [];
    for (const el of document.querySelectorAll(
      'html, body, .main, .rows, .settings-body, .settings-scroll, .sidebar, [role="dialog"]',
    )) {
      if (el.scrollWidth > el.clientWidth) {
        wrong.push(
          `${el.tagName} scrolls sideways: ${el.scrollWidth} in ${el.clientWidth} ${el.className}`,
        );
      }
    }
    for (const el of document.querySelectorAll(
      "button, textarea, input, select, a",
    )) {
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
