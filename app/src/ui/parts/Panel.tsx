// A card in the page (UI-3 SP1, SP2); the live permission card and the dialogs keep their own look.
import type { ComponentProps } from "react";

export function Panel({
  kind,
  className = "",
  ...rest
}: ComponentProps<"div"> & { kind: "quiet" | "needs" | "problem" }) {
  return <div className={`panel ${kind} ${className}`.trim()} {...rest} />;
}
