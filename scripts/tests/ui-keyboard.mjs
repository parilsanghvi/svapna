// UI-4 AC3 (#251): Tab from the top reaches each stop once and in order, in view and with a ring; an open dialog or sidebar keeps it, and Esc gives it back.
const SHOW_SIDEBAR = 'button[aria-label^="Show sidebar"]';
const MOST_STOPS = 600;

// Runs in the page: window.walk knows the stops, notes each one that Tab reaches and says what is wrong with it.
export function installWalk() {
  // A page with more stops than the first number is walked for the second, then for its last ones.
  const LONG = [150, 60, 15];
  const COMPOSITE = {
    tree: "treeitem",
    listbox: "option",
    radiogroup: "radio",
    tablist: "tab",
    grid: "row",
  };
  const CONTROLS =
    "button link checkbox switch radio slider spinbutton textbox combobox searchbox";
  const shown = (el) =>
    el.checkVisibility({ visibilityProperty: true }) &&
    el.closest("[inert]") === null;
  const naming = (el) => {
    if (el === null || el === document.body) {
      return "nothing";
    }
    const text =
      el.getAttribute("aria-label") ??
      el.labels?.[0]?.textContent ??
      el.textContent;
    const short = text.replace(/\s+/g, " ").trim().slice(0, 40);
    const kind = el.className || el.id;
    return `${el.tagName.toLowerCase()}${kind ? `.${String(kind).trim().split(/\s+/).join(".")}` : ""}${short ? ` "${short}"` : ""}`;
  };
  const scrolls = (el) => {
    const { overflowX, overflowY } = getComputedStyle(el);
    const on = /auto|scroll/;
    return (
      (on.test(overflowY) && el.scrollHeight > el.clientHeight + 1) ||
      (on.test(overflowX) && el.scrollWidth > el.clientWidth + 1)
    );
  };
  const plainStop = (el) => {
    if (el.tabIndex < 0 || el.matches(":disabled") || !shown(el)) {
      return false;
    }
    if (el.matches('input[type="radio"]') && el.name !== "") {
      const group = [
        ...(el.form ?? document).querySelectorAll('input[type="radio"]'),
      ].filter((r) => r.name === el.name && r.form === el.form && !r.disabled);
      return el === (group.find((r) => r.checked) ?? group[0]);
    }
    return true;
  };
  // Edge makes a scrolling box a stop when nothing in it can take the focus.
  const scrollsAlone = (el) =>
    el !== document.body &&
    el !== document.documentElement &&
    scrolls(el) &&
    shown(el) &&
    ![...el.querySelectorAll("*")].some(
      (e) => e.tabIndex >= 0 && !e.matches(":disabled") && shown(e),
    );
  const isStop = (el) =>
    plainStop(el) || (!el.hasAttribute("tabindex") && scrollsAlone(el));
  const root = () => {
    const modals = [...document.querySelectorAll("dialog:modal")];
    return (
      modals.at(-1) ??
      document.querySelector('[role="dialog"], .sidebar.over') ??
      document.body
    );
  };
  const after = (from, top) => {
    const all = document.createTreeWalker(top, NodeFilter.SHOW_ELEMENT);
    if (from !== null) {
      all.currentNode = from;
    }
    for (let el = all.nextNode(); el !== null; el = all.nextNode()) {
      if (isStop(el)) {
        return el;
      }
    }
    return null;
  };
  const rgb = (text) => {
    const [r, g, b, a = 1] = (text.match(/-?[\d.]+(e-\d+)?/g) ?? []).map(
      Number,
    );
    return text.startsWith("color(")
      ? [r * 255, g * 255, b * 255, a]
      : [r, g, b, a];
  };
  const light = (c) => {
    const [r, g, b] = c.map((v) =>
      v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4,
    );
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ratio = (a, b) => {
    const [low, high] = [light(a), light(b)].sort((p, q) => p - q);
    return (high + 0.05) / (low + 0.05);
  };
  const behind = (el) => {
    for (let at = el; at !== null; at = at.parentElement) {
      const c = rgb(getComputedStyle(at).backgroundColor);
      if (c[3] > 0.99) {
        return c;
      }
    }
    return [255, 255, 255, 1];
  };
  // Where a ring can be: on the control, on its inner part or on the box around it.
  const carriers = (el) => {
    const around = [];
    for (let at = el.parentElement; at !== null; at = at.parentElement) {
      if (at === document.body || around.length === 3) {
        break;
      }
      around.push(at);
    }
    return [
      el,
      ...el.querySelectorAll(":scope > *, :scope > * > *"),
      ...around,
    ];
  };
  const outlined = (s) =>
    s.outlineStyle !== "none" &&
    parseFloat(s.outlineWidth) >= 1 &&
    rgb(s.outlineColor)[3] > 0;
  // What can be seen of the lines round a box: clear ones count as none.
  const edges = (el) => {
    const s = getComputedStyle(el);
    const border =
      parseFloat(s.borderTopWidth) > 0 && rgb(s.borderTopColor)[3] > 0;
    const shadow = (s.boxShadow.match(/[a-z]+\([^)]*\)/g) ?? []).some(
      (c) => rgb(c)[3] > 0,
    );
    return [
      border ? `${s.borderTopColor} ${s.borderTopWidth}` : "",
      shadow ? s.boxShadow : "",
      outlined(s) ? `${s.outlineColor} ${s.outlineWidth}` : "",
    ].join("|");
  };
  // Every box that cuts off what is drawn outside it, as far as the window.
  const pad = (px) => parseFloat(px) || 0;
  // What can cut a control off: left, top, right, bottom, name and the height that scrolling keeps free.
  const clips = (el) => {
    const list = [
      [0, 0, window.innerWidth, window.innerHeight, "the window", 0],
    ];
    let fixed = getComputedStyle(el).position === "fixed";
    for (
      let at = el.parentElement;
      at !== null && at !== document.body && !fixed;
      at = at.parentElement
    ) {
      const s = getComputedStyle(at);
      if (s.overflowX !== "visible" || /paint|strict|content/.test(s.contain)) {
        const r = at.getBoundingClientRect();
        const left = r.left + at.clientLeft;
        const top = r.top + at.clientTop;
        list.push([
          left,
          top,
          left + at.clientWidth,
          top + at.clientHeight,
          naming(at),
          pad(s.scrollPaddingTop) + pad(s.scrollPaddingBottom),
        ]);
      }
      fixed = s.position === "fixed" || at.matches("dialog:modal");
    }
    return list;
  };
  const cutOff = (el, out) => {
    const r = el.getBoundingClientRect();
    // Only a control that is itself too big for the box is let off.
    return clips(el).find(([left, top, right, bottom, , free]) => {
      const wide = r.width > right - left + 0.5;
      const high = r.height > bottom - top - free + 0.5;
      return (
        (!wide && (r.left - out < left - 0.5 || r.right + out > right + 0.5)) ||
        (!high && (r.top - out < top - 0.5 || r.bottom + out > bottom + 0.5))
      );
    });
  };
  // The first outline that wasn't there before the focus came: the box that has it, and what is wrong with it.
  const ringOf = (el) => {
    for (const at of carriers(el)) {
      const s = getComputedStyle(at);
      if (!outlined(s) || now.was?.get(at) === edges(at)) {
        continue;
      }
      const width = parseFloat(s.outlineWidth);
      const colour = rgb(s.outlineColor);
      const out = parseFloat(s.outlineOffset) + width;
      const ground = behind(out > 0 ? (at.parentElement ?? at) : at);
      const seen = ratio(colour, ground);
      if (seen < 3) {
        return { at, fault: `a ring of ${seen.toFixed(1)}:1` };
      }
      const by = cutOff(at, Math.max(out, 0));
      return {
        at,
        fault: by === undefined ? "" : `its ring is cut off by ${by[4]}`,
      };
    }
    return null;
  };
  const viewFault = (el) => {
    if (
      !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })
    ) {
      return "can't be seen";
    }
    // A tree's row holds the rows under it, so only its own line counts.
    const own = el.matches('[role="treeitem"]') ? el.firstElementChild : null;
    const r = (own ?? el).getBoundingClientRect();
    let [left, top, right, bottom] = [r.left, r.top, r.right, r.bottom];
    let whole = true;
    for (const [l, t, rr, b, , free] of clips(el)) {
      const wide = r.width > rr - l + 1;
      const high = r.height > b - t - free + 1;
      whole &&=
        (wide || (r.left >= l - 1 && r.right <= rr + 1)) &&
        (high || (r.top >= t - 1 && r.bottom <= b + 1));
      left = Math.max(left, l);
      top = Math.max(top, t);
      right = Math.min(right, rr);
      bottom = Math.min(bottom, b);
    }
    if (right - left < 1 || bottom - top < 1) {
      return "is out of view";
    }
    if (!whole) {
      return "is only partly in view";
    }
    // Its middle and the middle of each side, so that nothing covers half of it.
    const [x, y] = [(left + right) / 2, (top + bottom) / 2];
    const over = [
      [x, y],
      [left + 2, y],
      [right - 2, y],
      [x, top + 2],
      [x, bottom - 2],
    ]
      .map(([px, py]) => document.elementFromPoint(px, py))
      .find((met) => met === null || !(el.contains(met) || met.contains(el)));
    return over === undefined ? "" : `is under ${naming(over)}`;
  };
  const places = (el) => {
    const list = [];
    for (let at = el.parentElement; at !== null; at = at.parentElement) {
      list.push(at.scrollTop, at.scrollLeft);
    }
    return list.join();
  };
  let now;
  const note = (rule, what) => {
    now.faults.push({ rule, what });
  };
  // A control without a ring of its own passes if something around it looked different while it had the focus.
  const settle = () => {
    if (now.owed === null) {
      return;
    }
    const { el, before } = now.owed;
    now.owed = null;
    if (el.isConnected && before.every(([at, was]) => edges(at) === was)) {
      note("tab-ring", `${naming(el)} has no ring`);
    }
  };
  // A list worked from the text field that names it: the focus stays in the field (ARIA APG, combobox).
  const workedFromField = (list, top) =>
    list.id !== "" &&
    [
      ...top.querySelectorAll(
        ':is(input, textarea, [contenteditable]):is([aria-autocomplete="list"], [aria-autocomplete="both"])',
      ),
    ].some(
      (f) =>
        plainStop(f) &&
        (f.getAttribute("aria-controls") ?? "").split(/\s+/).includes(list.id),
    );
  // What no press of Tab can tell: a control that takes no focus, a list that is no one stop, an order set by number.
  const groups = (top) => {
    for (const el of top.querySelectorAll("[role]")) {
      const role = el.getAttribute("role");
      const item = COMPOSITE[role];
      if (item !== undefined && shown(el)) {
        const items = [...el.querySelectorAll(`[role="${item}"]`)];
        const stops = items.filter((i) => i.tabIndex >= 0 && shown(i));
        const fits =
          stops.length === 1 ||
          (stops.length === 0 && workedFromField(el, top));
        if (items.length > 0 && el.tabIndex < 0 && !fits) {
          note("tab-order", `${naming(el)} has ${stops.length} stops, not one`);
        }
      }
      const inGroup = el.closest('[role="radiogroup"]') !== null;
      if (
        CONTROLS.split(" ").includes(role) &&
        !(role === "radio" && inGroup) &&
        el.tabIndex < 0 &&
        !el.hasAttribute("aria-disabled") &&
        shown(el)
      ) {
        note("tab-order", `${naming(el)} can't be reached`);
      }
    }
    for (const el of top.querySelectorAll("[tabindex]")) {
      if (el.tabIndex < 0 && scrollsAlone(el)) {
        note("tab-order", `${naming(el)} scrolls and can't be reached`);
      }
      if (el.tabIndex > 0) {
        note("tab-index", `${naming(el)} has a tabindex of ${el.tabIndex}`);
      }
    }
  };
  window.walk = {
    // Puts the focus where a walk starts: before the page's first stop, or where the open dialog has it.
    start() {
      const top = root();
      now = {
        top,
        page: top === document.body,
        first: null,
        last: null,
        reached: new Set(),
        again: 0,
        steps: 0,
        owed: null,
        faults: [],
      };
      groups(top);
      if (now.page) {
        const mark = document.createElement("i");
        mark.tabIndex = -1;
        document.body.prepend(mark);
        mark.focus({ preventScroll: true });
        mark.remove();
      } else if (top.contains(document.activeElement)) {
        now.last = document.activeElement;
      } else {
        note("tab-dialog", `the focus is on ${naming(document.activeElement)}`);
      }
      now.due = after(now.last, top);
      let count = 0;
      for (let el = after(null, top); el && count <= LONG[0]; count += 1) {
        el = after(el, top);
      }
      now.long = count > LONG[0];
    },
    // Called after each press: "end" ends the walk, "doubt" asks for a second look once the page has drawn, "jump" for the skip after it.
    step(most) {
      settle();
      const el = document.activeElement;
      const { due, last, top } = now;
      let doubt = false;
      const start = after(null, top);
      now.steps += 1;
      if (el === null || el === document.body) {
        // The browser's own frame has a turn between the last stop and the first.
        if (due !== null) {
          note(
            "tab-order",
            `the focus went to nothing, ${naming(due)} was due`,
          );
        } else if (now.away || start === null) {
          return "end";
        }
        now.away = true;
        now.due = due === null ? start : after(due, top);
        return now.steps > most ? "end" : "on";
      }
      // Edge gives a dialog that scrolls a turn of its own, so that the arrow keys can scroll it.
      if (el === top && scrolls(el)) {
        now.away = true;
        return now.steps > most ? "end" : "on";
      }
      now.away = false;
      if (el === last) {
        const only = (due === null || due === el) && start === el;
        if (!only) {
          note("tab-trap", `the focus stays on ${naming(el)}`);
        }
        return "end";
      }
      if (!top.contains(el)) {
        note("tab-dialog", `Tab leaves it for ${naming(el)}`);
        return "end";
      }
      const wanted = due ?? start;
      if (now.reached.has(el)) {
        if (el === now.first && (due === null || el === due)) {
          return "end";
        }
        now.again += 1;
        if (now.again === 1) {
          now.back = `${naming(el)} came again, ${naming(wanted)} was due`;
          now.lost = due === null;
        }
        if (now.lost || now.again > 3) {
          const trap = !now.lost;
          note(
            trap ? "tab-trap" : "tab-order",
            trap ? `the focus goes round at ${naming(el)}` : now.back,
          );
          return "end";
        }
      } else {
        if (now.again > 0) {
          note("tab-order", now.back);
          now.again = 0;
        } else if (el !== wanted) {
          note("tab-order", `${naming(el)} came, ${naming(wanted)} was due`);
        }
        now.reached.add(el);
        now.first ??= el;
        now.was = el === due && now.plain ? new Map(now.plain) : null;
        now.changed =
          now.was !== null &&
          [...now.was].some(([at, w]) => at.isConnected && edges(at) !== w);
        // A page can answer a scroll a frame later, so a stop that scrolled is judged once that is drawn.
        doubt =
          !window.walk.judge(false) || el !== due || places(el) !== now.at;
      }
      now.last = el;
      now.due = after(el, top);
      if (now.steps > most) {
        note("tab-trap", `no end after ${most} stops`);
        return "end";
      }
      const jump = now.long && now.steps === LONG[1];
      return `${doubt ? "doubt" : "on"}${jump ? " jump" : ""}`;
    },
    // Whether the control that has the focus is in view with a whole ring; `sure` notes what is wrong.
    judge(sure) {
      const el = document.activeElement;
      const unseen = viewFault(el);
      const ring = unseen === "" ? ringOf(el) : { fault: "" };
      if (sure && unseen !== "") {
        note("tab-view", `${naming(el)} ${unseen}`);
      } else if (sure && ring?.fault) {
        note("tab-ring", `${naming(el)}: ${ring.fault}`);
      }
      if (ring === null ? !now.changed : now.was === null && ring.at) {
        const boxes = ring === null ? carriers(el) : [ring.at];
        now.owed = { el, before: boxes.map((at) => [at, edges(at)]) };
      }
      return unseen === "" && !ring?.fault;
    },
    // The next stop just before a press, since a list may have drawn more rows since the last.
    aim() {
      if (now.last?.isConnected && !now.away) {
        now.due = after(now.last, now.top);
      }
      now.plain = now.due && carriers(now.due).map((at) => [at, edges(at)]);
      now.at = now.due && places(now.due);
    },
    // Skips to just before the last stops of a long page, once its first ones are walked.
    jump() {
      const stops = [];
      for (let el = now.last; el !== null; el = after(el, now.top)) {
        stops.push(el);
      }
      if (stops.length > LONG[2] + 1) {
        now.cut = [
          now.reached.size + LONG[2],
          now.reached.size + stops.length - 1,
        ];
        now.last = stops.at(-LONG[2] - 1);
        now.last.focus();
        settle();
        now.due = after(now.last, now.top);
      }
    },
    end() {
      settle();
      return {
        faults: now.faults,
        stops: now.reached.size,
        page: now.page,
        cut: now.cut ?? null,
      };
    },
    leave() {
      now.under = [...document.querySelectorAll("dialog:modal")].at(-2) ?? null;
      now.stays = now.top.getAttribute("closedby") === "none";
    },
    // After Esc: what is wrong, or null when all is well.
    left(opener) {
      const el = document.activeElement;
      const open = now.top.isConnected && root() === now.top;
      if (now.stays) {
        return open && now.top.contains(el)
          ? null
          : "Esc closes it or takes its focus away";
      }
      if (open) {
        return "Esc doesn't close it";
      }
      if (now.under !== null && root() !== now.under) {
        return "Esc closes the one under it too";
      }
      if (el === null || el === document.body || viewFault(el) !== "") {
        return `after Esc the focus is on ${naming(el)}`;
      }
      if (opener !== undefined && !el.matches(opener)) {
        return `after Esc the focus is on ${naming(el)}, not on its button`;
      }
      return now.under === null || now.under.contains(el)
        ? null
        : "after Esc the focus isn't in the one under it";
    },
  };
  document.addEventListener(
    "keydown",
    (e) => {
      if (e.key === "Tab" && now !== undefined) {
        window.walk.aim();
      }
    },
    true,
  );
}

const drawn = (page) =>
  page.evaluate(
    () =>
      new Promise((done) => {
        requestAnimationFrame(() => requestAnimationFrame(done));
      }),
  );

// One walk through what is open now: every fault, each { rule, what }.
export async function tabWalk(page) {
  await page.evaluate(() => window.walk.start());
  for (let now = "on"; now !== "end";) {
    await page.keyboard.press("Tab");
    now = await page.evaluate((most) => window.walk.step(most), MOST_STOPS);
    if (now.startsWith("doubt")) {
      await drawn(page);
      await page.evaluate(() => window.walk.judge(true));
    }
    if (now.endsWith("jump")) {
      await page.evaluate(() => window.walk.jump());
    }
  }
  return page.evaluate(() => window.walk.end());
}

async function leave(page, opener) {
  await page.evaluate(() => window.walk.leave());
  await page.keyboard.press("Escape");
  let wrong = null;
  for (let tries = 0; tries < 10; tries += 1) {
    await drawn(page);
    wrong = await page.evaluate((o) => window.walk.left(o), opener);
    if (wrong === null) {
      return [];
    }
  }
  return [{ rule: "tab-dialog", what: wrong }];
}

// AC3 for one look; `last` says that nothing more is looked at on this page, so Esc may close what is open.
// `cut` is [walked, all] where a list was too long to walk whole, else null.
export async function keyboardFaults(page, { narrow, last }) {
  const { faults, page: whole, cut } = await tabWalk(page);
  const more = whole
    ? narrow
      ? await sidebarFaults(page)
      : []
    : last
      ? await leave(page)
      : [];
  return { faults: [...faults, ...more], cut };
}

async function sidebarFaults(page) {
  const button = page.locator(SHOW_SIDEBAR);
  if ((await button.count()) === 0) {
    return [{ rule: "tab-dialog", what: "no button shows the sidebar" }];
  }
  await button.focus();
  await page.keyboard.press("Enter");
  await drawn(page);
  const side = await tabWalk(page);
  return side.page
    ? [{ rule: "tab-dialog", what: "the sidebar doesn't open" }]
    : [...side.faults, ...(await leave(page, SHOW_SIDEBAR))];
}
