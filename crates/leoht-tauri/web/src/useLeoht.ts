// Subscribes to the Rust side's messages, then says "ready" (so nothing is sent before anyone
// listens), and keeps the state in the reducer.

import { useEffect, useReducer, useState } from "react";
import { api, on } from "./api";
import { initialState, reduce } from "./store";
import type { StartInfo } from "./types";

export function useLeoht() {
  const [state, dispatch] = useReducer(reduce, initialState);
  const [start, setStart] = useState<StartInfo | null>(null);
  useEffect(() => {
    let live = true;
    const subscriptions = Promise.all([
      on("leoht:opened", (name) => dispatch({ type: "opened", name })),
      on("leoht:tree", (rows) => dispatch({ type: "tree", rows })),
      on("leoht:scan", (scan) => dispatch({ type: "scan", scan })),
      on("leoht:folder", (folder) => dispatch({ type: "folder", folder })),
      on("leoht:rows", (rows) => dispatch({ type: "rows", rows })),
      on("leoht:placeholder", (p) => dispatch({ type: "placeholder", path: p.path, text: p.text })),
      on("leoht:failure", (failure) => dispatch({ type: "failure", failure })),
    ]);
    void subscriptions.then(async () => {
      const info = await api.ready();
      if (live) setStart(info);
    });
    return () => {
      live = false;
      void subscriptions.then((offs) => offs.forEach((off) => off()));
    };
  }, []);
  return { state, dispatch, start };
}
