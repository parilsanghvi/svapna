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

const SHOTS = [
  { name: "01-chat-light", s: "chat", w: 1440, h: 900 },
  { name: "02-chat-dark", s: "chat", w: 1440, h: 900, scheme: "dark" },
  { name: "03-shell", s: "shell", w: 1440, h: 900 },
  { name: "04-running", s: "running", w: 1440, h: 900 },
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
  { name: "51-long-small", s: "long", w: 720, h: 480 },
  { name: "52-long-narrow", s: "long", w: 1000, h: 800 },
  { name: "53-long", s: "long", w: 1440, h: 900 },
];

const only = values.only.split(",").filter((x) => x !== "");
const { chromium } = await import(
  pathToFileURL(join(values.playwright, "index.mjs")).href
);
mkdirSync(values.out, { recursive: true });
const browser = await chromium.launch({ channel: "msedge" });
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
      deviceScaleFactor: 1,
      locale: "en-GB",
      timezoneId: "UTC",
    });
    const page = await context.newPage();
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
