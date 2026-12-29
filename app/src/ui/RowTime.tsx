// UI-2 TM2: a row's time, always shown or only on hover and focus, and the date above a day's first row.
import { dateOf, dayCopy, momentCopy, timeCopy } from "../model/times";

export function RowTime({
  at,
  onHover = false,
}: {
  at: string | undefined;
  onHover?: boolean;
}) {
  const date = dateOf(at);
  return date === null ? null : (
    <time
      className={onHover ? "row-time on-hover" : "row-time"}
      dateTime={date.toISOString()}
      title={momentCopy(date)}
    >
      {timeCopy(date)}
    </time>
  );
}

export function DateLine({ date }: { date: Date }) {
  return (
    <div className="date-line">
      <time dateTime={date.toISOString()} title={momentCopy(date)}>
        {dayCopy(date)}
      </time>
    </div>
  );
}
