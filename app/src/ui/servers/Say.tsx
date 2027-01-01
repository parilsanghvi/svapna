// A sentence of the MCP servers page whose gaps hold names or code (V2.6 MCP5).
import { Fragment, type ReactNode } from "react";
import { SERVER_COPY, type ServerKey } from "../../model/serverCopy";
import { Named } from "../AskCard";

export function Say({
  k,
  fill = {},
}: {
  k: ServerKey;
  fill?: Readonly<Record<string, ReactNode>>;
}) {
  return SERVER_COPY[k]
    .split(/\{(\w+)\}/g)
    .map((part, i) => (
      <Fragment key={i}>{i % 2 === 0 ? part : (fill[part] ?? "")}</Fragment>
    ));
}

// A server's own words, marked as such.
export function Theirs({
  server,
  k = "more.theirs",
  children,
}: {
  server: string;
  k?: ServerKey;
  children: ReactNode;
}) {
  return (
    <div className="theirs">
      <div className="who">
        <Say k={k} fill={{ server: <Named text={server} /> }} />
      </div>
      {children}
    </div>
  );
}
