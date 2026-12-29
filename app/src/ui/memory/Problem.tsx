// A refused save, said at the field it is about or at the top of the form, each with its way out (M5 PB1, PB3).
import type { MemoryProblem } from "../../generated/MemoryProblem";
import { PROBLEM_CUT, formPage, sameScope } from "../../model/memory";
import {
  NODE_COPY,
  REFUSED_COPY,
  problemAbout,
  problemCopy,
} from "../../model/memoryCopy";
import { type Draft, ROOT, isOwn, problemsAt } from "../../model/memoryDrafts";
import { SAVE_REFUSED, WRITE_COPY } from "../../model/memoryFormCopy";
import type { AppStore } from "../../model/store";
import { Button } from "../parts/Button";
import { Panel } from "../parts/Panel";
import {
  CutList,
  type Go,
  MemoryLinkButton,
  Path,
  ScopeName,
  Sentence,
  StandIn,
  Title,
} from "./Bits";
import { useWriteOff } from "./Writes";

interface Other {
  id: string;
  title: string | null;
}

// PB3: for a repeated title, the memory that isn't this one.
function otherOf(d: Draft, p: MemoryProblem): Other | null {
  const { names } = d.fresh;
  if (p.code === "duplicateTitle") {
    const ids = [p.id ?? "", ...(p.ids ?? [])].filter(
      (x) => x !== "" && x !== d.page.id,
    );
    const id =
      d.page.form === "add" || d.page.form === "group"
        ? ids.find((x) => names.has(x))
        : ids[0];
    return id === undefined
      ? null
      : { id, title: names.get(id)?.title ?? p.title ?? null };
  }
  return isOwn(d, p) || p.id == null || p.id === ROOT
    ? null
    : { id: p.id, title: p.title ?? null };
}

// PB1: the words of one problem, with the other memory in them as a link.
export function ProblemWords({
  d,
  p,
  go,
}: {
  d: Draft;
  p: MemoryProblem;
  go: Go;
}) {
  const other = otherOf(d, p);
  const words = problemCopy(
    other?.title == null ? p : { ...p, title: other.title },
    false,
    isOwn(d, p),
  );
  if (other === null) {
    return <Sentence words={words} />;
  }
  return words.map((w, i) =>
    typeof w !== "string" && "title" in w ? (
      <span key={i} className="quoted">
        {'"'}
        <MemoryLinkButton
          from={`problem:${other.id}`}
          onClick={() => {
            go(
              p.scope ?? d.scope,
              { kind: "memory", id: other.id },
              `problem:${other.id}`,
              w.title,
            );
          }}
        >
          <Title text={w.title} />
        </MemoryLinkButton>
        {'"'}
      </span>
    ) : (
      <Sentence key={i} words={[w]} />
    ),
  );
}

export function placeError(d: Draft, place: string, go: Go): React.ReactNode {
  const problems = problemsAt(d, place);
  return problems.length === 0
    ? null
    : problems.map((p, i) => (
        <div key={i}>
          <ProblemWords d={d} p={p} go={go} />
        </div>
      ));
}

function About({
  store,
  d,
  p,
  go,
}: {
  store: AppStore;
  d: Draft;
  p: MemoryProblem;
  go: Go;
}) {
  const own = isOwn(d, p);
  const said = problemCopy(p, false, own).some(
    (w) =>
      typeof w !== "string" &&
      ("title" in w || ("value" in w && w.value === p.path)),
  );
  if (said || own) {
    return null;
  }
  const scope = p.scope ?? d.scope;
  if (p.id === ROOT) {
    return sameScope(scope, d.scope) ? null : (
      <div>
        <StandIn>{NODE_COPY.topLevel}</StandIn>{" "}
        <span className="memory-note">
          <ScopeName store={store} scope={scope} path={p.projectPath ?? null} />
        </span>
      </div>
    );
  }
  const about = problemAbout(p);
  const { id } = p;
  return (
    <div>
      {"title" in about && id != null ? (
        <MemoryLinkButton
          from={`problem:${id}`}
          onClick={() => {
            go(scope, { kind: "memory", id }, `problem:${id}`, about.title);
          }}
        >
          <Title text={about.title} />
        </MemoryLinkButton>
      ) : (
        "path" in about && <Path text={about.path} />
      )}
    </div>
  );
}

const FULL: readonly unknown[] = ["rootTooLarge", "openOutputTooLarge"];

// PB3: the full parent a problem names, when there is something in it to group.
function fullParent(d: Draft, p: MemoryProblem): string | null {
  if (!FULL.includes(p.code) || d.page.form === "group" || p.id == null) {
    return null;
  }
  return p.id === ROOT || p.id !== d.page.id ? p.id : null;
}

export function ProblemBox({
  store,
  d,
  go,
}: {
  store: AppStore;
  d: Draft;
  go: Go;
}) {
  const { off, about } = useWriteOff(store);
  const problems = problemsAt(d, "top");
  if (problems.length === 0 && d.more === 0) {
    return null;
  }
  return (
    <Panel
      kind="problem"
      className="memory-refused"
      tabIndex={-1}
      data-problem=""
    >
      <p>
        <strong>{SAVE_REFUSED.fixFirst}</strong>
      </p>
      <CutList
        items={problems}
        cut={PROBLEM_CUT}
        left={d.more}
        count={REFUSED_COPY.moreProblems}
        row={(p) => {
          const full = fullParent(d, p);
          return (
            <>
              <About store={store} d={d} p={p} go={go} />
              <div>
                <ProblemWords d={d} p={p} go={go} />
              </div>
              {full !== null && (
                <Button
                  className="memory-new-heading"
                  data-from={`group:${full}`}
                  disabled={off}
                  aria-describedby={about}
                  onClick={() => {
                    go(
                      p.scope ?? d.scope,
                      formPage("group", full),
                      `group:${full}`,
                      p.title ?? null,
                    );
                  }}
                >
                  {WRITE_COPY.group}
                </Button>
              )}
            </>
          );
        }}
      />
    </Panel>
  );
}
