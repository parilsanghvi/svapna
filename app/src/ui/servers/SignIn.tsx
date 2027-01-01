// The sign-in in the browser, on a server's row and in its details (V2.6 MCP6).
import {
  type FocusEvent,
  Fragment,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { ToolServerSignIn } from "../../generated/ToolServerSignIn";
import type { ToolServerView } from "../../generated/ToolServerView";
import { nameText } from "../../model/escape";
import { type SignStage, canOpen, hasSignIn } from "../../model/servers";
import {
  SERVER_COPY,
  type ServerKey,
  serverText,
} from "../../model/serverCopy";
import type { AppStore } from "../../model/store";
import { dateOf } from "../../model/times";
import { Named } from "../AskCard";
import { Confirm } from "../Confirm";
import { announce } from "../Live";
import { Button } from "../parts/Button";
import { CopyButton } from "../Workspace";
import { Say, Theirs } from "./Say";
import { Fact } from "./Setup";

const dayOf = (at: string | null | undefined): string =>
  dateOf(at)?.toLocaleDateString(undefined, { dateStyle: "medium" }) ?? "";

const SAID: Record<Exclude<SignStage, "failed">, ServerKey> = {
  needed: "sign.needed",
  finding: "sign.finding",
  waiting: "sign.waiting",
  finishing: "sign.finishing",
  again: "sign.again",
  more: "sign.more",
  unavailable: "sign.unavailable",
  done: "sign.done",
};

function saidOf({ name, signIn }: ToolServerView, stage: SignStage): string {
  return stage === "failed"
    ? nameText(signIn?.fault?.text ?? "")
    : serverText(SAID[stage], {
        server: nameText(name),
        host: nameText(signIn?.host ?? ""),
        date: dayOf(signIn?.signedInAt),
        rights: (signIn?.needsMore ?? [])
          .map((right) => nameText(right))
          .join(", "),
      });
}

// Each change is read out once; what the page opens with is not.
export function useSaidStage(
  server: ToolServerView,
  stage: SignStage | null,
): void {
  const text = stage === null ? null : saidOf(server, stage);
  const was = useRef({ stage, text });
  useEffect(() => {
    const isNew =
      was.current.stage !== stage ||
      (stage === "failed" && was.current.text !== text);
    was.current = { stage, text };
    if (isNew && text !== null) {
      announce(text);
    }
  }, [stage, text]);
}

// The focus follows the sign-in from button to button, unless the user has moved it elsewhere.
export function useStageFocus(
  row: RefObject<HTMLElement | null>,
  stage: SignStage | null,
) {
  const isHere = useRef(false);
  const was = useRef(stage);
  useLayoutEffect(() => {
    if (was.current === stage) {
      return;
    }
    was.current = stage;
    if (isHere.current) {
      isHere.current = false;
      const to =
        row.current?.querySelector<HTMLElement>("[data-sign]") ??
        row.current?.querySelector<HTMLElement>(".fold");
      to?.focus();
    }
  }, [row, stage]);
  return {
    onFocus: () => {
      isHere.current = true;
    },
    // When the whole window loses the focus, as to the browser, the button keeps it.
    onBlur: (e: FocusEvent) => {
      isHere.current =
        e.relatedTarget === null && document.activeElement === e.target;
    },
  };
}

// A button's words, and for a screen reader the server they are about.
function ForServer({ k, name }: { k: ServerKey; name: string }) {
  return (
    <>
      {SERVER_COPY[k]}
      <span className="sr-only">
        {" "}
        <Named text={name} />
      </span>
    </>
  );
}

function Rights({
  rights,
  between,
}: {
  rights: readonly string[];
  between: string;
}) {
  return rights.map((right, i) => (
    <Fragment key={i}>
      {i > 0 && between}
      <code>
        <Named text={right} />
      </code>
    </Fragment>
  ));
}

// Another press alone hardly helps then, and the sentence itself names the key.
const needsKeyInstead = ({ signIn }: ToolServerView): boolean =>
  signIn?.state === "needed" &&
  (signIn.fault?.kind === "noSignIn" ||
    signIn.fault?.kind === "noRegistration");

function Words({
  server,
  stage,
}: {
  server: ToolServerView;
  stage: Exclude<SignStage, "done">;
}) {
  const { signIn } = server;
  const rights = signIn?.needsMore ?? [];
  const isKept = signIn != null && signIn.state !== "needed";
  if (stage === "failed") {
    const theirs = signIn?.fault?.serverText;
    return (
      <>
        <span className="bad">
          <Named text={signIn?.fault?.text ?? ""} />
        </span>{" "}
        {isKept
          ? SERVER_COPY["sign.againAsks"]
          : !needsKeyInstead(server) && SERVER_COPY["sign.orKey"]}
        {theirs != null && theirs !== "" && (
          <Theirs server={signIn?.host ?? server.name}>
            <p className="mono">
              <Named text={theirs} lines />
            </p>
          </Theirs>
        )}
      </>
    );
  }
  if (stage === "unavailable") {
    return <span className="bad">{SERVER_COPY["sign.unavailable"]}</span>;
  }
  const more: ServerKey | null =
    stage === "needed"
      ? "sign.orKey"
      : stage === "again" || stage === "more"
        ? "sign.againAsks"
        : null;
  return (
    <>
      <span className="next">
        {stage === "more" && rights.length === 0 ? (
          <Named text={server.connection?.failure?.text ?? ""} />
        ) : (
          <Say
            k={SAID[stage]}
            fill={{
              server: <Named text={server.name} />,
              host: (
                <strong>
                  <Named text={signIn?.host ?? ""} />
                </strong>
              ),
              rights: <Rights rights={rights} between=", " />,
            }}
          />
        )}
      </span>{" "}
      {more !== null && SERVER_COPY[more]}
    </>
  );
}

export function SignState({
  store,
  projectId,
  server,
  stage,
  canPress,
  canCancel,
}: {
  store: AppStore;
  projectId: string;
  server: ToolServerView;
  stage: Exclude<SignStage, "done">;
  canPress: boolean;
  canCancel: boolean;
}) {
  const { serverId, signIn } = server;
  const link = stage === "waiting" ? signIn?.link : null;
  const label = (k: ServerKey) => <ForServer k={k} name={server.name} />;
  const press = (k: ServerKey, kind: "secondary" | "link" = "secondary") => (
    <Button
      kind={kind}
      data-sign=""
      disabled={!canPress}
      onClick={() => {
        void store.mcp.signIn(projectId, serverId);
      }}
    >
      {label(k)}
    </Button>
  );
  const buttons = () => {
    switch (stage) {
      case "needed":
        return press("sign.in");
      case "again":
      case "more":
        return press("sign.inAgain");
      case "failed":
        return needsKeyInstead(server)
          ? press("state.tryAgain", "link")
          : press(signIn?.state === "needed" ? "sign.in" : "sign.inAgain");
      case "unavailable":
        return null;
      default:
        return (
          <>
            {link != null && canOpen(link) && (
              <>
                <Button
                  data-sign=""
                  onClick={() => {
                    void store.mcp.openLink(serverId, link);
                  }}
                >
                  {label("sign.openAgain")}
                </Button>
                <CopyButton
                  text={link}
                  kind="secondary"
                  label={label("sign.copyLink")}
                />
              </>
            )}
            <Button
              kind="ghost"
              data-sign=""
              disabled={!canCancel}
              onClick={(e) => {
                // The second half of a double click on "Sign in" lands here.
                if (e.detail < 2) {
                  void store.mcp.cancelSignIn(projectId, serverId);
                }
              }}
            >
              {label("sign.cancel")}
            </Button>
          </>
        );
    }
  };
  return (
    <>
      <Words server={server} stage={stage} />
      <div className="ts-sign">{buttons()}</div>
    </>
  );
}

interface FactProps {
  store: AppStore;
  projectId: string;
  server: ToolServerView;
  isLocked: boolean;
  onSignedOut: () => void;
}

// Without a sign-in the question of "Sign out" goes too.
export function SignInFact(props: FactProps) {
  const { signIn } = props.server;
  return signIn != null && hasSignIn(props.server) ? (
    <Kept {...props} signIn={signIn} />
  ) : null;
}

function Kept({
  store,
  projectId,
  server,
  isLocked,
  onSignedOut,
  signIn,
}: FactProps & { signIn: ToolServerSignIn }) {
  const [isAsking, setIsAsking] = useState(false);
  const { state, host, signedInAt, renews } = signIn;
  const rights = signIn.rights ?? [];
  const name = <Named text={server.name} />;
  const isWhole = state !== "again" && state !== "unavailable";
  return (
    <Fact k="sign.title">
      <Say
        k={isWhole ? "sign.done" : SAID[state]}
        fill={{
          server: name,
          host: <Named text={host ?? ""} />,
          date: dayOf(signedInAt),
        }}
      />
      {isWhole && (
        <div className="ts-count">
          {SERVER_COPY["sign.kept"]}{" "}
          {SERVER_COPY[renews ? "sign.renews" : "sign.runsOut"]}
        </div>
      )}
      {isWhole && rights.length > 0 && (
        <div className="ts-count ts-rights">
          <Say k="sign.rights" fill={{ server: name }} />{" "}
          <Rights rights={rights} between=" " />
        </div>
      )}
      <div className="ts-sign">
        <Button
          disabled={isLocked || isAsking}
          onClick={() => {
            setIsAsking(true);
          }}
        >
          <ForServer k="sign.out" name={server.name} />
        </Button>
      </div>
      {isAsking && (
        <Confirm
          label={SERVER_COPY["sign.out"]}
          text={<Say k="sign.outAsk" fill={{ server: name }} />}
          confirm={SERVER_COPY["sign.out"]}
          cancel={SERVER_COPY["sign.cancel"]}
          disabled={isLocked}
          onConfirm={() => {
            void store.mcp.signOut(projectId, server.serverId).then((isOut) => {
              if (isOut) {
                setIsAsking(false);
                onSignedOut();
              }
            });
          }}
          onClose={() => {
            setIsAsking(false);
          }}
        />
      )}
    </Fact>
  );
}
