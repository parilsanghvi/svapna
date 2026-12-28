// The browser part of T-D10b-32 for ui-shots.mjs: Accept turns on only after every part was on screen, at 720x480 with 200% text.
const READ = "Accept";
const REASON =
  /Scroll through all of it\. (\d+) parts? (?:weren't|wasn't) on screen yet\./;

// Runs in the page: Accept's state, its reason, and how far the page is scrolled.
function lookAt(name) {
  const { document, getComputedStyle } = globalThis;
  const all = [...document.querySelectorAll("button")].filter(
    (b) => b.textContent.trim() === name,
  );
  const [b] = all;
  if (b === undefined) {
    return { found: 0 };
  }
  let box = document.querySelector("h1");
  while (
    box !== null &&
    !(
      box.scrollHeight > box.clientHeight + 1 &&
      /auto|scroll/.test(getComputedStyle(box).overflowY)
    )
  ) {
    box = box.parentElement;
  }
  box ??= document.scrollingElement;
  const reason = (b.getAttribute("aria-describedby") ?? "")
    .split(/\s+/)
    .map((id) => document.getElementById(id)?.textContent ?? "")
    .join(" ");
  return {
    found: all.length,
    off: b.disabled || b.getAttribute("aria-disabled") === "true",
    reason,
    at: box.scrollTop,
    window: box.clientHeight,
    end: box.scrollHeight - box.clientHeight,
  };
}

// Runs in the page: scrolls the page's own box, and waits until it is drawn there.
function scrollBox(to) {
  const { document, getComputedStyle, requestAnimationFrame } = globalThis;
  let box = document.querySelector("h1");
  while (
    box !== null &&
    !(
      box.scrollHeight > box.clientHeight + 1 &&
      /auto|scroll/.test(getComputedStyle(box).overflowY)
    )
  ) {
    box = box.parentElement;
  }
  (box ?? document.scrollingElement).scrollTop = to;
  // A busy machine can draw late, and only what was drawn was on screen.
  return new Promise((done) => {
    requestAnimationFrame(() => requestAnimationFrame(done));
  });
}

const left = (now) => Number(REASON.exec(now.reason)?.[1] ?? 0);

async function inSteps(page) {
  const wrong = [];
  let now = await page.evaluate(lookAt, READ);
  if (now.found !== 1) {
    return [`${now.found} buttons named ${READ}`];
  }
  if (now.end < now.window * 3) {
    wrong.push(`the page is too short to test: ${now.end} of ${now.window}`);
  }
  if (!now.off || left(now) === 0) {
    wrong.push(`at the top: off ${now.off}, "${now.reason}"`);
  }
  let parts = left(now);
  let to = 0;
  while (to < now.end) {
    if (!now.off) {
      wrong.push(`on at ${now.at} of ${now.end}`);
      break;
    }
    to = Math.min(now.end, to + Math.floor(now.window * 0.8));
    await page.evaluate(scrollBox, to);
    await page.waitForTimeout(120);
    now = await page.evaluate(lookAt, READ);
    if (left(now) > parts) {
      wrong.push(`the number went up at ${now.at}: ${parts} to ${left(now)}`);
    }
    parts = left(now);
  }
  if (now.off) {
    wrong.push(`still off at the end: "${now.reason}"`);
  }
  return wrong;
}

async function jumped(page) {
  const wrong = [];
  await page.focus("h1");
  await page.keyboard.press("End");
  await page.waitForTimeout(600);
  const now = await page.evaluate(lookAt, READ);
  if (now.at < now.end - 2) {
    wrong.push(`End stopped at ${now.at} of ${now.end}`);
  }
  if (!now.off) {
    wrong.push("on after a jump to the end");
  }
  if (left(now) === 0) {
    wrong.push(`no number of parts: "${now.reason}"`);
  }
  return wrong;
}

// `dreams-long`: the page of a memory that waits for the user, with 20 sources of 300 characters and a text of 4,000.
export const DREAM_SHOTS = [
  {
    name: "dreams-accept-in-steps",
    s: "dreams-long",
    w: 720,
    h: 480,
    rootFont: "200%",
    steps: inSteps,
  },
  {
    name: "dreams-accept-after-a-jump",
    s: "dreams-long",
    w: 720,
    h: 480,
    rootFont: "200%",
    steps: jumped,
  },
];
