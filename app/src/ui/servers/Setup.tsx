// What a server is, as its details and a held change show it (V2.6 MCP5); a saved value is only ever "[hidden]".
import type { ReactNode } from "react";
import type { ToolServerArg } from "../../generated/ToolServerArg";
import type { ToolServerEnv } from "../../generated/ToolServerEnv";
import type { ToolServerSetup } from "../../generated/ToolServerSetup";
import { SERVER_COPY, type ServerKey } from "../../model/serverCopy";
import { Escaped, Named } from "../AskCard";
import { Say } from "./Say";

export function Fact({ k, children }: { k: ServerKey; children: ReactNode }) {
  return (
    <div>
      <dt>{SERVER_COPY[k]}</dt>
      <dd>{children}</dd>
    </div>
  );
}

export const shownValue = (value: ToolServerArg): string =>
  "text" in value ? value.text : SERVER_COPY["more.hidden"];

function Value({ value }: { value: ToolServerArg }) {
  return (
    <code>
      <Escaped text={shownValue(value)} oneLine />
    </code>
  );
}

function NamedValues({ values }: { values: readonly ToolServerEnv[] }) {
  return (
    <ul className="ts-args">
      {values.map(({ name, value }) => (
        <li key={name}>
          <code>
            <Named text={name} />
          </code>{" "}
          = <Value value={value} />
        </li>
      ))}
    </ul>
  );
}

function KeyFact({
  setup,
}: {
  setup: Extract<ToolServerSetup, { kind: "service" }>;
}) {
  if (!setup.key) {
    return SERVER_COPY["more.noKey"];
  }
  return setup.key.state === "enterAgain" ? (
    SERVER_COPY["more.keyAgain"]
  ) : (
    <Say
      k="more.keySaved"
      fill={{
        header: (
          <code>
            <Escaped text={setup.header} oneLine />
          </code>
        ),
      }}
    />
  );
}

export function SetupFacts({
  setup,
  hasKeyFact = true,
}: {
  setup: ToolServerSetup;
  hasKeyFact?: boolean;
}) {
  if (setup.kind === "program") {
    return (
      <>
        <Fact k="more.command">
          <code>
            <Escaped text={setup.command} oneLine />
          </code>
        </Fact>
        {setup.args.length > 0 && (
          <Fact k="more.args">
            <ol className="ts-args">
              {setup.args.map((arg, i) => (
                <li key={i}>
                  <Value value={arg} />
                </li>
              ))}
            </ol>
          </Fact>
        )}
        {setup.env.length > 0 && (
          <Fact k="more.env">
            <NamedValues values={setup.env} />
          </Fact>
        )}
      </>
    );
  }
  return (
    <>
      <Fact k="more.address">
        <code>
          <Escaped text={setup.address} oneLine />
          {setup.addressRest &&
            `${setup.addressSecret ? "" : "?"}${SERVER_COPY["more.hidden"]}`}
        </code>
        {setup.addressSecret && (
          <div className="ts-count">{SERVER_COPY["more.pathHidden"]}</div>
        )}
      </Fact>
      {hasKeyFact && (
        <Fact k="more.key">
          <KeyFact setup={setup} />
        </Fact>
      )}
      {setup.headers.length > 0 && (
        <Fact k="more.headers">
          <NamedValues values={setup.headers} />
        </Fact>
      )}
    </>
  );
}
