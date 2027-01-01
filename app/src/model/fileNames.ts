// File names in an answer that lead to the file's changes (b4 FN).
import type { TaskEndRow } from "./fold";

// Which shown answer has links, and to which files of which task.
export interface AnswerFiles {
  // The display row of the answer, and the chat row to come back to.
  key: string;
  row: string;
  taskId: string;
  paths: ReadonlySet<string>;
}

// FN1: a file in the top folder is named like its path, so it counts only while no other changed file has that name.
export function namedFiles({ files, filesMore }: TaskEndRow): Set<string> {
  const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);
  return new Set(
    files
      .map(({ path }) => path)
      .filter(
        (path) =>
          path.includes("/") ||
          (filesMore === 0 &&
            files.filter((file) => nameOf(file.path) === path).length === 1),
      ),
  );
}

interface Hast {
  type: string;
  tagName?: string;
  value?: string;
  properties?: Record<string, unknown>;
  children?: Hast[];
}

function mark(
  node: Hast,
  paths: ReadonlySet<string>,
  seen: Map<string, number>,
): void {
  if (node.tagName === "pre" || node.tagName === "a") {
    return;
  }
  const [only, ...rest] = node.children ?? [];
  if (node.tagName === "code") {
    if (
      rest.length === 0 &&
      only?.value !== undefined &&
      paths.has(only.value)
    ) {
      const nth = (seen.get(only.value) ?? 0) + 1;
      seen.set(only.value, nth);
      node.properties = {
        ...node.properties,
        dataFile: only.value,
        dataNth: nth,
      };
    }
    return;
  }
  for (const child of node.children ?? []) {
    mark(child, paths, seen);
  }
}

// FN1, FN3: marks the code text that is exactly the path of a changed file.
export function markFiles({ paths }: { paths: ReadonlySet<string> }) {
  return (tree: Hast): void => {
    mark(tree, paths, new Map());
  };
}
