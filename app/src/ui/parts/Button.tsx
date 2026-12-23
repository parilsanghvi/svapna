// The one button (UI-3 SP1); `className` only places it.
import type { ComponentProps } from "react";

export type ButtonKind =
  "primary" | "secondary" | "ghost" | "danger" | "link" | "accent";

export function Button({
  kind = "secondary",
  submit = false,
  className = "",
  ...rest
}: Omit<ComponentProps<"button">, "type"> & {
  kind?: ButtonKind;
  submit?: boolean;
}) {
  const classes = `${kind === "secondary" ? "" : kind} ${className}`.trim();
  return (
    <button
      type={submit ? "submit" : "button"}
      className={classes === "" ? undefined : classes}
      {...rest}
    />
  );
}
