import { useContext } from "react";
import { type AppStore, useAppState } from "../model/store";
import { AllOpen } from "./parts/Fold";

// pol5 KY4: a call's details stay open for as long as the app runs, so Ctrl+O can close them all.
export function useToolLine(
  store: AppStore,
  chatId: string,
  rowId: string,
): [boolean, () => void] {
  const isAllOpen = useContext(AllOpen);
  const open = useAppState(store, (s) => s.toolLines[chatId]?.[rowId] === true);
  return [
    isAllOpen || open,
    () => {
      store.toggleToolLine(chatId, rowId);
    },
  ];
}
