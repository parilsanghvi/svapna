// A provider's jobs as a table, and the form it takes where the table doesn't fit (b6 G4, G15).
import { type JobRow } from "../../model/usage";
import { USAGE_PAGE, whole } from "../../model/usageCopy";
import { Fold } from "../parts/Fold";

type Column = keyof typeof USAGE_PAGE.columns;

const COLUMNS = Object.entries(USAGE_PAGE.columns) as [Column, string][];

// From here on a number needs the wider column.
const LONG = 100_000_000;

interface Jobs {
  name: string;
  rows: readonly JobRow[];
  total: JobRow;
}

const columnsOf = ({ cacheWriteTokens }: JobRow) =>
  COLUMNS.filter(
    ([column]) => column !== "cacheWriteTokens" || cacheWriteTokens !== null,
  );

const numberOf = (row: JobRow, column: Column) => whole(row[column] ?? 0);

export function Table({ name, rows, total }: Jobs) {
  const columns = columnsOf(total);
  const isLong = columns.some(([column]) => (total[column] ?? 0) >= LONG);
  const cells = (row: JobRow) =>
    columns.map(([column]) => <td key={column}>{numberOf(row, column)}</td>);
  return (
    <table
      className={isLong ? "usage-table is-long" : "usage-table"}
      aria-label={name}
    >
      <thead>
        <tr>
          <th scope="col">{USAGE_PAGE.job}</th>
          {columns.map(([column, label]) => (
            <th key={column} scope="col">
              {label}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.job}>
            <th scope="row">{row.job}</th>
            {cells(row)}
          </tr>
        ))}
      </tbody>
      <tfoot>
        <tr>
          <th scope="row">{total.job}</th>
          {cells(total)}
        </tr>
      </tfoot>
    </table>
  );
}

function Pairs({
  row,
  total,
  name,
}: {
  row: JobRow;
  total: JobRow;
  name: string;
}) {
  return (
    <dl className="usage-pairs" aria-label={name}>
      {columnsOf(total).map(([column, label]) => (
        <div key={column}>
          <dt>{label}</dt>
          <dd>{numberOf(row, column)}</dd>
        </div>
      ))}
    </dl>
  );
}

export function ByJob({
  name,
  rows,
  total,
  isOpen,
  onToggle,
}: Jobs & { isOpen: boolean; onToggle: () => void }) {
  return (
    <div className="usage-stack">
      <Pairs row={total} total={total} name={name} />
      <Fold line={USAGE_PAGE.byJob} open={isOpen} onToggle={onToggle}>
        {rows.map((row) => (
          <div key={row.job} className="usage-job">
            <h4>{row.job}</h4>
            <Pairs row={row} total={total} name={`${name}, ${row.job}`} />
          </div>
        ))}
      </Fold>
    </div>
  );
}
