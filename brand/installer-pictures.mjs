// Draws the installer's two pictures from the brand files; run `node brand/installer-pictures.mjs` after `pnpm --dir scripts install`.
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const here = (path) => fileURLToPath(new URL(path, import.meta.url));
const { chromium } = createRequire(here("../scripts/package.json"))(
  "playwright-core",
);

const NAVY = "#141B33";
const image = (file, width) =>
  `<img src="data:image/svg+xml;base64,${readFileSync(here(file)).toString("base64")}" width="${width}">`;

const PICTURES = [
  {
    file: "installer-header.bmp",
    width: 150,
    height: 57,
    ground: "#FFFFFF",
    body: image("svapna-wordmark-light.svg", 132),
  },
  {
    file: "installer-side.bmp",
    width: 164,
    height: 314,
    ground: NAVY,
    body: image("svapna-wordmark-dark.svg", 132),
  },
];

// A 24-bit BMP, bottom row first, each row filled up to four bytes.
function bmp(width, height, rgba) {
  const stride = (width * 3 + 3) & ~3;
  const out = Buffer.alloc(54 + stride * height);
  out.write("BM");
  out.writeUInt32LE(out.length, 2);
  out.writeUInt32LE(54, 10);
  out.writeUInt32LE(40, 14);
  out.writeInt32LE(width, 18);
  out.writeInt32LE(height, 22);
  out.writeUInt16LE(1, 26);
  out.writeUInt16LE(24, 28);
  out.writeUInt32LE(stride * height, 34);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const from = (y * width + x) * 4;
      const to = 54 + (height - 1 - y) * stride + x * 3;
      out[to] = rgba[from + 2];
      out[to + 1] = rgba[from + 1];
      out[to + 2] = rgba[from];
    }
  }
  return out;
}

const browser = await chromium.launch({ channel: "msedge" });
try {
  for (const { file, width, height, ground, body } of PICTURES) {
    const page = await browser.newPage({ viewport: { width, height } });
    await page.setContent(
      `<body style="margin:0;height:100vh;display:grid;place-items:center;background:${ground}">${body}</body>`,
    );
    const png = (await page.screenshot()).toString("base64");
    const pixels = await page.evaluate(
      async ([data, w, h]) => {
        const picture = new Image();
        picture.src = `data:image/png;base64,${data}`;
        await picture.decode();
        const context = new OffscreenCanvas(w, h).getContext("2d");
        context.drawImage(picture, 0, 0);
        return [...context.getImageData(0, 0, w, h).data];
      },
      [png, width, height],
    );
    writeFileSync(
      here(`../app/src-tauri/icons/${file}`),
      bmp(width, height, pixels),
    );
    await page.close();
  }
} finally {
  await browser.close();
}
