// What the daemon says of prices (Claude C8 P5).
import type { DreamPrice } from "../generated/DreamPrice";

export const PRICES: DreamPrice[] = [
  {
    model: "gemini-helium",
    usualLow: 22,
    usualHigh: 45,
    output: 750,
    asOf: "27 Dec 2026",
  },
  {
    model: "claude-sonnet-5-6",
    usualLow: 80,
    usualHigh: 80,
    output: 1000,
    asOf: "31 Dec 2026",
  },
  {
    model: "claude-opus-5-6",
    usualLow: 160,
    usualHigh: 160,
    output: 2000,
    asOf: "31 Dec 2026",
  },
];
