// A line svapna shows until it no longer holds or is dismissed (UI-3 SP1); the window's two live regions speak, never the line (P2.6 U6).
import type { ReactNode } from "react";
import { Button } from "./Button";
import { Icon } from "./Icon";

export function Notice({
  kind = "quiet",
  stacked = false,
  className = "",
  textId,
  actions,
  onDismiss,
  children,
}: {
  kind?: "quiet" | "needs" | "problem";
  stacked?: boolean;
  className?: string;
  textId?: string;
  actions?: ReactNode;
  onDismiss?: () => void;
  children: ReactNode;
}) {
  return (
    <div
      className={`notice ${kind}${stacked ? " stacked" : ""} ${className}`.trim()}
    >
      <div id={textId} className="notice-text">
        {children}
      </div>
      {actions !== undefined && <> {actions}</>}
      {onDismiss !== undefined && (
        <Button
          kind="ghost"
          className="dismiss"
          aria-label="Dismiss"
          onClick={onDismiss}
        >
          <Icon name="x" />
        </Button>
      )}
    </div>
  );
}
