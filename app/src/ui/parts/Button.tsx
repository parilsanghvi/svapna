// The one button (UI-3 SP1); `className` only places it.
import type { ComponentProps } from "react";

export type ButtonKind = "primary" | "secondary" | "ghost" | "danger" | "link";

export function Button({
  kind = "secondary",
  className,
  ...rest
}: Omit<ComponentProps<"button">, "type"> & { kind?: ButtonKind }) {
  const classes = [kind === "secondary" ? "" : kind, className ?? ""]
    .filter((c) => c !== "")
    .join(" ");
  return (
    <button
      type="button"
      className={classes === "" ? undefined : classes}
      {...rest}
    />
  );
}
