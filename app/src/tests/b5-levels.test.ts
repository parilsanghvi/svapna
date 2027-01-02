// T-B5-01: the window's rule for the level in use, on the table that the daemon's test reads too (B5 TL1).
import { expect, test } from "vitest";
import { levelInUse, thinkingOf } from "../model/thinking";
import DATA from "./fixtures/thinking-levels.json";

const ALL = [...DATA.real, ...DATA.made];

test.each(DATA.rows)("$model with $pick: $level", ({ model, pick, level }) => {
  const of = thinkingOf(ALL, model);
  expect(of === null ? null : levelInUse(of, pick)).toBe(level);
});
