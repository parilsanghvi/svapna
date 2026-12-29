// Two memories that don't agree, each with its whole text (V2.5 D10b NT2).
import { DREAM_COPY } from "../../model/dreamCopy";
import type { Copy, DreamVisit } from "../../model/dreams";
import type { AppStore } from "../../model/store";
import { CopyBlock } from "./Learning";
import { Failed } from "./parts";

export function Compare({
  store,
  visit,
  copies,
}: {
  store: AppStore;
  visit: DreamVisit;
  copies: readonly Copy[];
}) {
  return (
    <>
      <p>{DREAM_COPY["NT2.needs.conflict.do"]}</p>
      {visit.fault !== null && (
        <Failed
          store={store}
          onAgain={() => {
            store.dreaming.load();
          }}
        />
      )}
      {copies.map((copy) => (
        <CopyBlock
          key={copy.id}
          store={store}
          copy={copy}
          node={visit.nodes[copy.id]}
          canDelete={false}
        />
      ))}
    </>
  );
}
