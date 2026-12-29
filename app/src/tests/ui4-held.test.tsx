// @vitest-environment jsdom
// UI-4 AC: a held change's diff draws only its own row again (ui4-limits-and-checks-tests.md U4-122).
import { type ComponentProps, type ReactElement, createElement } from "react";
import { expect, test, vi } from "vitest";
import type { MemoryOutsideEntry } from "../generated/MemoryOutsideEntry";
import type * as FoldFile from "../ui/parts/Fold";
import { c } from "./m5-copy";
import {
  HELD,
  OCH,
  OFILE,
  btn,
  drop,
  fileAt,
  files,
  foldOf,
  hides,
  hold,
  must,
  off,
  open5,
  openUser,
  reconnect,
  refuse,
  shows,
  tap,
  useM5Env,
} from "./m5-fixtures";

// Each row draws its fold each time it is drawn, and the fold's line knows the row's file.
const drawn = vi.hoisted(() => [] as string[]);
vi.mock("../ui/parts/Fold", async (load) => {
  const real = await load<typeof FoldFile>();
  return {
    ...real,
    Fold: (props: ComponentProps<typeof real.Fold>) => {
      const { file } = (
        props.line as ReactElement<{ file?: MemoryOutsideEntry }>
      ).props;
      if (file !== undefined) {
        drawn.push(file.path);
      }
      return createElement(real.Fold, props);
    },
  };
});

useM5Env();

const LIST = files(25);
const redrawn = (): number[] => {
  const all = LIST.map((_, i) => i).filter((i) =>
    drawn.includes(must(LIST[i]).path),
  );
  drawn.length = 0;
  return all;
};
const world = { change: OCH(LIST) };

test("U4-122 one that the user opens", async () => {
  const s = await open5({ status: HELD, world });
  await openUser();
  const h = hold(s, "memory.outsideFile");
  redrawn();
  await tap(foldOf(fileAt(22)));
  expect(redrawn()).toEqual([22]);
  hides(fileAt(22), "+ new line");
  await h.release();
  expect(redrawn()).toEqual([22]);
  shows(fileAt(22), "+ new line");
  await tap(foldOf(fileAt(3)));
  expect(redrawn()).toEqual([3]);
});

test("U4-122 the first ones, which are read in turn: each and the next", async () => {
  const s = await open5({ status: HELD, world });
  const first = hold(s, "memory.outsideFile");
  await openUser();
  const second = hold(s, "memory.outsideFile");
  redrawn();
  await first.release();
  expect(redrawn()).toEqual([0, 1]);
  shows(fileAt(0), "+ new line");
  hides(fileAt(1), "+ new line");
  const third = hold(s, "memory.outsideFile");
  await second.release();
  expect(redrawn()).toEqual([1, 2]);
  shows(fileAt(1), "+ new line");
  await third.release();
  shows(fileAt(19), "+ new line");
});

test("U4-122 the rows know when the connection goes and comes back", async () => {
  const bad = must(LIST[4]).path;
  const s = await open5({
    status: HELD,
    world: {
      ...world,
      diff: (path) => {
        if (path === bad) {
          throw refuse("busy");
        }
        return OFILE();
      },
    },
  });
  await openUser();
  const again = () => btn(c("LD-5"), fileAt(4));
  expect(off(again())).toBe(false);
  await drop(s);
  expect(off(again())).toBe(true);
  const why = must(again().getAttribute("aria-describedby"));
  expect(document.getElementById(why)?.textContent).not.toBe("");
  await reconnect(s);
  expect(off(again())).toBe(false);
  expect(again().getAttribute("aria-describedby")).toBeNull();
  s.w.diff = () => OFILE();
  await tap(again());
  shows(fileAt(4), "+ new line");
});
