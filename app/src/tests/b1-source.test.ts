// @vitest-environment jsdom
// B1 from the files themselves: the colour tokens, who may colour, and the installer's pictures (b1-quick-wins-tests.md T-B1-08, T-B1-11, T-B1-12, T-B1-40).
import { describe, expect, test } from "vitest";
import { readRepo } from "./o9-fixtures";

const sources = import.meta.glob<string>(
  ["../**/*.{ts,tsx}", "!../tests/**", "!../generated/**"],
  { query: "?raw", import: "default", eager: true },
);

const importers = (name: string): string[] =>
  Object.entries(sources)
    .filter(([, code]) => new RegExp(`from "[^"]*/${name}"`).test(code))
    .map(([path]) => path.slice(3))
    .sort();

test("T-B1-11 only the rows' answers and a plan (b7 CD1) reach the colours (HL7)", () => {
  expect(importers("highlight")).toEqual(["ui/Markdown.tsx"]);
  expect(importers("Markdown")).toEqual(["ui/PlanCard.tsx", "ui/Rows.tsx"]);
});

test("T-B1-08 no HTML string (HL3)", () => {
  for (const path of ["../model/highlight.ts", "../ui/Markdown.tsx"]) {
    expect(sources[path], path).toBeTruthy();
    expect(sources[path], path).not.toMatch(
      /innerHTML|insertAdjacentHTML|hast-util-to-html|\.value\s*=/i,
    );
  }
});

describe("T-B1-12 the colour tokens (HL5)", () => {
  // Every colour the rules for code use, by the token's name.
  async function used(): Promise<string[]> {
    const css = await readRepo("app/src/styles.css");
    const rules = css.matchAll(/((?:\.md \.hljs-[\w-]+,?\s*)+)\{([^}]*)\}/g);
    return Array.from(rules, ([, , body = ""]) => {
      expect(body.trim()).toMatch(/^color: var\(--[\w-]+\);$/);
      return /--[\w-]+/.exec(body)?.[0] ?? "";
    });
  }

  function values(css: string, name: string): string[] {
    return Array.from(
      css.matchAll(new RegExp(`${name}: (#[0-9a-f]{6});`, "g")),
      (m) => m[1] ?? "",
    );
  }

  function light(hex: string): number {
    const [r = 0, g = 0, b = 0] = [1, 3, 5].map((at) => {
      const c = parseInt(hex.slice(at, at + 2), 16) / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  }

  function contrast(a: string, b: string): number {
    const [low = 0, high = 0] = [light(a), light(b)].sort((x, y) => x - y);
    return (high + 0.05) / (low + 0.05);
  }

  test("at most six new ones, each used", async () => {
    const css = await readRepo("app/src/tokens.css");
    const made = new Set(css.match(/--code-[\w-]+(?=:)/g));
    expect(made.size).toBeGreaterThan(0);
    expect(made.size).toBeLessThanOrEqual(6);
    expect(await used()).toEqual(expect.arrayContaining([...made]));
  });

  test("each is readable on the panel, in light and dark, and listed", async () => {
    const css = await readRepo("app/src/tokens.css");
    const list = JSON.parse(
      await readRepo("scripts/tests/ui-colours.json"),
    ) as { pairs: { ink: string; on: string[]; least: number }[] };
    const panels = values(css, "--panel");
    expect(panels).toHaveLength(2);
    for (const token of await used()) {
      const inks = values(css, token);
      expect(inks, token).toHaveLength(2);
      inks.forEach((ink, i) => {
        expect(contrast(ink, panels[i] ?? ""), token).toBeGreaterThanOrEqual(
          4.5,
        );
      });
      expect(
        list.pairs.some(
          (p) => p.ink === token && p.on.includes("--panel") && p.least === 4.5,
        ),
        token,
      ).toBe(true);
    }
  });

  test("a keyword, a string, a number, a comment and a name each have their own", async () => {
    const css = await readRepo("app/src/styles.css");
    const colourOf = (kind: string): string | undefined =>
      new RegExp(
        `\\.md \\.hljs-${kind}[,\\s][^{]*\\{\\s*color: var\\((--[\\w-]+)`,
      ).exec(css)?.[1];
    const all = ["keyword", "string", "number", "comment", "title"].map(
      colourOf,
    );
    expect(all).not.toContain(undefined);
    expect(new Set(all).size).toBe(5);
  });
});

describe("T-B1-40 the installer's pictures (IN1 to IN3)", () => {
  async function bytes(rel: string): Promise<DataView> {
    const fs = (await import(/* @vite-ignore */ "node:" + "fs")) as {
      readFileSync: (path: URL) => Uint8Array;
    };
    const path = "../../../" + rel;
    const file = fs.readFileSync(new URL(path, import.meta.url));
    return new DataView(file.buffer, file.byteOffset, file.byteLength);
  }

  // The share of the picture's pixels that are exactly `hex`.
  function share(bmp: DataView, hex: string): number {
    const [width, height] = [bmp.getInt32(18, true), bmp.getInt32(22, true)];
    const stride = Math.ceil((width * 3) / 4) * 4;
    let same = 0;
    for (let y = 0; y < height; y += 1) {
      for (let x = 0; x < width; x += 1) {
        const at = 54 + y * stride + x * 3;
        const colour = [2, 1, 0]
          .map((i) =>
            bmp
              .getUint8(at + i)
              .toString(16)
              .padStart(2, "0"),
          )
          .join("");
        same += colour === hex ? 1 : 0;
      }
    }
    return same / (width * height);
  }

  test.each([
    ["installer-side.bmp", 164, 314, "141b33", "f5efe4"],
    ["installer-header.bmp", 150, 57, "ffffff", "141b33"],
  ])("%s", async (name, width, height, ground, ink) => {
    const bmp = await bytes(`app/src-tauri/icons/${name}`);
    expect([bmp.getUint8(0), bmp.getUint8(1)]).toEqual([0x42, 0x4d]);
    expect(bmp.getUint32(2, true)).toBe(bmp.byteLength);
    expect([bmp.getInt32(18, true), bmp.getInt32(22, true)]).toEqual([
      width,
      height,
    ]);
    expect(bmp.getUint16(28, true)).toBe(24);
    expect(bmp.getUint32(30, true)).toBe(0);
    expect(share(bmp, ground)).toBeGreaterThan(0.6);
    expect(share(bmp, "d39a4a")).toBeGreaterThan(0.001);
    expect(share(bmp, ink)).toBeGreaterThan(0.001);
  });

  test("the bundle's settings", async () => {
    const conf = JSON.parse(
      await readRepo("app/src-tauri/tauri.release.conf.json"),
    ) as { bundle: { windows: { nsis: unknown } } };
    expect(conf.bundle.windows.nsis).toEqual({
      installMode: "currentUser",
      compression: "zlib",
      installerHooks: "installer-hooks.nsh",
      installerIcon: "icons/icon.ico",
      uninstallerIcon: "icons/icon.ico",
      headerImage: "icons/installer-header.bmp",
      sidebarImage: "icons/installer-side.bmp",
      customLanguageFiles: { English: "installer-english.nsh" },
    });
    const icon = await bytes("app/src-tauri/icons/icon.ico");
    expect(icon.getUint32(0, true)).toBe(0x00010000);
  });

  test("the script that makes them is named and there", async () => {
    expect(await readRepo("brand/BRAND.md")).toContain(
      "brand/installer-pictures.mjs",
    );
    expect(await readRepo("brand/installer-pictures.mjs")).toContain(
      "installer-side.bmp",
    );
  });
});
