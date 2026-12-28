import { access, slideOver } from "./access.js";

// UI-4 tests: GOOD keeps every rule, and `?s=` names the one change a planted page makes to it.
const query = new URLSearchParams(location.search);
const state = query.get("s");
// A name that ends in `-on-1000x700` has its fault at that size only.
const [, planted, want] = /^(.*?)(?:-on-(\d+x\d+))?$/.exec(state);
const elsewhere = `127.0.0.1:${query.get("port")}`;
const root = document.documentElement;
const $ = (selector) => document.querySelector(selector);
const later = (ms) => new Promise((done) => setTimeout(done, ms));
const dark = matchMedia("(prefers-color-scheme: dark)");
const add = (tag, props, to = $(".main")) =>
  to.appendChild(Object.assign(document.createElement(tag), props));

// LOAD is how often the test's browser had opened this state before, and TRY how many opens one try takes.
const again = window.LOAD >= window.TRY;
const firstTry = state.startsWith("mends") && !again;
const drop = () => $(".send").classList.add("off-below");

// Run once, before ready.
const START = {
  "log-early": () => console.error("planted early"),
  "log-warn": () => console.warn("only a warning"),
  "log-date": () => console.error(`date ${Date.now()}`),
  throws: () => {
    setTimeout(() => {
      throw new Error("planted throw");
    });
    return later(50);
  },
  "throws-now": () => {
    throw new Error("planted at once");
  },
  "throws-lines": () => {
    setTimeout(() => {
      throw new Error("first | line\n<b>second</b> line");
    });
    return later(50);
  },
  rejects: () => {
    void Promise.reject(new Error("planted rejection"));
    return later(50);
  },
  "go-fetch": () => fetch(`http://${elsewhere}/fetch`).catch(() => undefined),
  "go-ipc": () => fetch("http://ipc.localhost/ipc").catch(() => undefined),
  "go-image": () => {
    add("img", { src: `http://${elsewhere}/image` });
    return later(300);
  },
  "go-script": () => {
    add("script", { src: `http://${elsewhere}/script` });
    return later(300);
  },
  "go-frame": () => {
    add("iframe", { src: `http://${elsewhere}/frame`, width: 10, height: 10 });
    return later(300);
  },
  "go-window": () => {
    window.open(`http://${elsewhere}/window`);
    return later(500);
  },
  "own-image": async () => {
    const img = add("img", { src: "/preview/dot.svg", alt: "Dot", width: 4 });
    await img.decode();
  },
  "socket-elsewhere": () => {
    new WebSocket(`ws://${elsewhere}/socket`);
    return later(300);
  },
  "socket-public": () => {
    new WebSocket("wss://svapna.invalid/socket");
    return later(300);
  },
  "own-header": async () => {
    const res = await fetch("/preview/probe.txt");
    console.error(`policy [${res.headers.get("content-security-policy")}]`);
  },
  "send-absent": () => $(".send").remove(),
  "send-hidden": () => {
    $(".send").style.display = "none";
  },
  "send-no-size": () => {
    $(".send").style.cssText =
      "width:0;height:0;padding:0;border:0;min-width:0;align-self:start;overflow:hidden";
  },
  "send-covered": () => add("div", { className: "under" }),
  "send-below": drop,
  "send-half": () => $(".send").classList.add("half-right"),
  "other-half": () =>
    add("button", { className: "half-right", textContent: "Other" }),
  "wide-page": () => {
    add("div", {}, document.body).style.cssText =
      "position:absolute;top:0;height:1px;left:0;width:calc(100vw + 1px)";
  },
  "wide-body": () => {
    add("div", {}, document.body).style.cssText = "width:calc(100% + 1px)";
  },
  "wide-main": () => {
    add("div", {}).style.cssText =
      "flex:none;height:1px;width:calc(100% + 1px)";
  },
  "wide-rows": () => tooWide($(".rows")),
  "wide-settings": () => tooWide(settings()),
  "wide-dialog": () => {
    const dialog = add("div", { className: "dialog", role: "dialog" });
    add("button", { textContent: "OK" }, dialog);
    tooWide(dialog);
  },
  "no-width": () => root.style.setProperty("--content-width", "initial"),
  "line-short": () => {
    $(".rows-inner").className = "no-column";
    $(".statusbar").style.width = "calc(100% - 10px)";
  },
  "line-late": () => {
    $(".rows-inner").className = "no-column";
    $(".statusbar").style.marginLeft = "10px";
  },
  "no-column": () => {
    $(".rows-inner").className = "no-column";
  },
  never: () => new Promise(() => undefined),
  slow: () => later(3000),
  "late-control": async () => {
    const send = $(".send");
    send.remove();
    await later(2000);
    $(".composer-box").append(send);
  },
  spins: () => add("div", { className: "spins", textContent: "o" }),
  "spins-after": () => add("div", { className: "spins-after" }),
  "spins-politely": () => add("div", { className: "spins-politely" }),
  "spins-script": () => {
    add("div", { className: "scripted" }).animate({ opacity: [0, 1] }, 60_000);
  },
  "brief-style": () => {
    add("div", { className: "brief", textContent: "o" });
    return later(500);
  },
  "brief-script": () => {
    add("div", { className: "scripted" }).animate({ opacity: [0, 1] }, 120);
    return later(500);
  },
  "brief-gone": async () => {
    const el = add("div", { className: "brief" });
    await later(200);
    el.remove();
    await later(300);
  },
  slides: () => add("div", { className: "slides", textContent: "o" }),
  "date-still": async () => {
    const first = Date.now();
    await later(1100);
    if (Date.now() !== first) {
      throw new Error("the date moved");
    }
  },
  worker: async () => {
    const ready = navigator.serviceWorker
      .register("/preview/sw.js")
      .then(() => navigator.serviceWorker.ready)
      .then(() => later(300));
    await Promise.race([ready, later(1500)]);
    const text = await (await fetch("/preview/probe.txt")).text();
    console.error(`answered ${text.trim()}`);
  },
};

const tooWide = (box) => {
  add("div", {}, box).style.cssText = "height:1px;width:calc(100% + 1px)";
};
// A box 30% of the window high around 250 px: it scrolls at 700 px and less, and not at 900 and more.
const settings = () => {
  const box = add("div", { className: "settings-body" });
  const inner = add("div", { className: "settings-tall" }, box);
  add("button", { textContent: "Reset" }, inner);
  return box;
};

// FRAME is the browser's own requestAnimationFrame, kept by the test before the checker's clock replaces it.
if (state === "slow-frames") {
  const busy = () => {
    const end = performance.now() + 40;
    while (performance.now() < end);
    window.FRAME(busy);
  };
  window.FRAME(busy);
}

const more = access({ $, add, again, log: (text) => console.error(text) });

let settled = 0;
// Run after every layout, with the look's name as the checker writes it.
const LAID = {
  "log-resize": (look) => {
    if (look === "1440x900" && settled++ === 0) {
      console.error("planted on resize");
    }
  },
  "log-dark": () => dark.matches && console.error("planted in dark"),
  "dark-only": () => $(".send").classList.toggle("off-below", dark.matches),
  "head-3-at-1000": (look) => shift(look === "1000x700" ? 3 : 0),
  "head-3-at-1440": (look) => shift(look === "1440x900" ? 3 : 0),
  "head-3-at-720": (look) => shift(look === "720x480" ? 3 : 0),
  "head-1": () => shift(1),
  "slow-frames": () => $(".send").classList.toggle("off-below", !atTop()),
  "wide-sidebar": () => $(".sidebar") && tooWide($(".sidebar")),
  "reset-covered-at-end": () => {
    const reset =
      $(".settings-tall button") ?? settings().querySelector("button");
    cover(reset, !atTop());
  },
  slides: (look) => $(".slides")?.classList.toggle("gone", look === "1440x900"),
  "settles-late": () => {
    drop();
    requestAnimationFrame(() => $(".send").classList.remove("off-below"));
  },
  "was-wide": (_, narrow) => {
    settled ||= !narrow;
    $(".send").classList.toggle("off-below", narrow && settled);
  },
  "far-absent": () => far()?.remove(),
  "far-middle": () => {
    far().style.marginBottom = "3000px";
  },
  "far-cut": () => {
    far().style.height = "1500px";
  },
  "far-covered": () => cover(far(), true),
  "far-covered-in-dark": () => cover(far(), dark.matches),
  "far-covered-in-light": () => cover(far(), !dark.matches),
  "far-absent-in-dark": () => {
    far().textContent = dark.matches ? "Gone" : "Far down";
  },
  "far-drawn-late": () => {
    far().textContent = atTop() ? "Not yet" : "Far down";
  },
  "box-covered-at-top": () => cover($("textarea"), atTop()),
  "box-covered-at-end": () => cover($("textarea"), !atTop()),
  "send-absent-at-end": () => {
    $(".send").textContent = atTop() ? "Send" : "Gone";
  },
  "send-twice": () => {
    far().textContent = "Send";
  },
  "no-new-chat": () => $(".sidebar")?.replaceChildren(),
};
const far = () => $(".rows-inner > button");
const atTop = () => $(".rows").scrollTop === 0;
// Lays a sheet of its own size over an element, beside it, so that both scroll together.
const cover = (el, on) => {
  $(".sheet")?.remove();
  if (on) {
    const sheet = document.createElement("div");
    sheet.className = "sheet";
    el.parentElement.append(sheet);
    sheet.style.cssText = `position:absolute;z-index:2;left:${el.offsetLeft}px;top:${el.offsetTop}px;width:${el.offsetWidth}px;height:${el.offsetHeight}px`;
  }
};
const shift = (px) => {
  $(".chat-header-inner").style.left = `${px}px`;
};

const LAYOUT = {
  "stays-wide": (look, narrow) => narrow && look !== "720x480",
  "turns-narrow": (look, narrow) => narrow || look === "1000x700",
  "wide-doubled": (look, narrow) => narrow && look !== "1000x700-doubled",
};

function lay() {
  const font = parseFloat(getComputedStyle(root).fontSize);
  const look = `${innerWidth}x${innerHeight}${font > 20 ? "-doubled" : ""}`;
  const own = innerWidth - 18 * font < 40 * font;
  const narrow = LAYOUT[state]?.(look, own) ?? own;
  $(".show-side")?.toggleAttribute("hidden", !narrow);
  if (narrow) {
    $(".sidebar:not(.over)")?.remove();
  } else if ($(".sidebar") === null) {
    const side = document.createElement("div");
    side.className = "sidebar";
    add("button", { textContent: "New chat" }, side);
    $(".app").prepend(side);
  }
  LAID[state]?.(look, narrow);
  more.laid[planted]?.(look, want);
  if (state.startsWith("at-")) {
    const end = `${dark.matches ? "dark" : "light"}-${atTop() ? "top" : "end"}`;
    $(".send").classList.toggle("off-below", state === `at-${end}`);
  }
  if (state.startsWith("look-")) {
    $(".send").classList.toggle("off-below", state === `look-${look}`);
  }
}

if (state === "acts") {
  add("input", { ariaLabel: "Name" }, $(".composer-box")).addEventListener(
    "input",
    () => {
      requestAnimationFrame(() => {
        $(".send").textContent = "Save";
      });
    },
  );
}
slideOver({ $, add, fault: state });
lay();
addEventListener("resize", lay);
dark.addEventListener("change", lay);
$(".rows").addEventListener("scroll", lay);
new MutationObserver(lay).observe(root, { attributeFilter: ["style"] });
if (firstTry || state.startsWith("breaks")) {
  if (!state.includes("dark")) {
    drop();
  } else {
    LAID[state] = LAID["dark-only"];
  }
}
await (START[state] ?? more.start[planted])?.();
lay();
if (firstTry && state.includes("never")) {
  await START.never();
}
root.dataset.ready = "yes";
