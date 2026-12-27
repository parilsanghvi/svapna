// "Is it helping?": tasks before a dream beside those after it, in numbers only (V2.5 D10b DP6).
import type { DreamCompared } from "../../generated/DreamCompared";
import type { DreamReportResult } from "../../generated/DreamReportResult";
import type { DreamShare } from "../../generated/DreamShare";
import {
  DREAM_COPY,
  type DreamKey,
  counted,
  tell,
} from "../../model/dreamCopy";
import { nightCopy } from "../../model/dreamNote";
import { wordsText } from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { DreamFiles } from "./Now";
import { Failed, FoldHead, Loading, Scope } from "./parts";

const HEADS: readonly DreamKey[] = [
  "DP6.night",
  "DP6.project",
  "DP6.passed",
  "DP6.notCorrected",
];

const share = ({ n, of, percent }: DreamShare): string =>
  `${String(percent)}% (${String(n)} of ${String(of)})`;

const compared = (rate: DreamCompared): string =>
  "none" in rate
    ? DREAM_COPY[rate.none === "noTests" ? "DP6.noTests" : "DP6.tooFew"]
    : `${share(rate.before)}, then ${share(rate.after)}`;

function Table({
  store,
  windows,
}: {
  store: AppStore;
  windows: DreamReportResult["windows"];
}) {
  return (
    <div className="md">
      <div className="md-table">
        <table>
          <thead>
            <tr>
              {HEADS.map((key) => (
                <th key={key} scope="col">
                  {DREAM_COPY[key]}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {windows.map(
              ({ run, at, projectId, passedFirst, notCorrected }) => (
                <tr key={`${run}:${projectId}`}>
                  <th scope="row" data-h={DREAM_COPY["DP6.night"]}>
                    {nightCopy(at)}
                  </th>
                  <th scope="row" data-h={DREAM_COPY["DP6.project"]}>
                    <Scope store={store} scope={projectId} />
                  </th>
                  <td data-h={DREAM_COPY["DP6.passed"]}>
                    {compared(passedFirst)}
                  </td>
                  <td data-h={DREAM_COPY["DP6.notCorrected"]}>
                    {compared(notCorrected)}
                  </td>
                </tr>
              ),
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function Report({
  store,
  report,
}: {
  store: AppStore;
  report: DreamReportResult;
}) {
  const { windows, cut, filling, drops } = report;
  const isNone = windows.length === 0;
  const below = [
    ...(cut > 0 ? [wordsText(counted("DP6.cut", cut))] : []),
    ...(filling > 0 ? [wordsText(counted("DP6.filling", filling))] : []),
  ];
  return (
    <>
      <p>
        {isNone
          ? DREAM_COPY["DP6.none"]
          : wordsText(counted("DP6.sentence", report.compared))}
      </p>
      {!isNone && (
        <>
          <p className="memory-note dream-caption">
            {DREAM_COPY["DP6.beforeAfter"]}
          </p>
          <Table store={store} windows={windows} />
        </>
      )}
      {below.length > 0 && <p className="memory-note">{below.join(" ")}</p>}
      {(!isNone || below.length > 0 || drops !== null) && (
        <p className="memory-note">
          {drops === null
            ? DREAM_COPY["DP6.tooFew"]
            : tell(
                "DP6.drops",
                drops.afterDream.n,
                drops.afterDream.of,
                drops.quietDays.n,
                drops.quietDays.of,
              )}
        </p>
      )}
    </>
  );
}

export function Helping({
  store,
  isOpen,
}: {
  store: AppStore;
  isOpen: boolean;
}) {
  const report = useAppState(store, (s) => s.dreams.report);
  const fault = useAppState(store, (s) => s.dreams.reportFault);
  return (
    <section>
      <h2 className="dream-head">
        <FoldHead
          isOpen={isOpen}
          onToggle={() => {
            store.dreaming.toggleHelps();
          }}
        >
          {DREAM_COPY["DP6.title"]}
        </FoldHead>
      </h2>
      {isOpen &&
        (fault?.kind === "state" ? (
          <DreamFiles store={store} fault={fault} />
        ) : (
          <>
            {fault !== null ? (
              <Failed
                store={store}
                onAgain={() => {
                  store.dreaming.readReport();
                }}
              />
            ) : (
              report === null && <Loading />
            )}
            {report !== null && <Report store={store} report={report} />}
          </>
        ))}
    </section>
  );
}
