// Whether what the screens show has come from the fleet's server. In the prototype it always has, unless the bar
// says that it's still on its way, or doesn't come.
import { createContext, useContext } from "react";
import type { Loading } from "./choices";

export const DataContext = createContext<{
  is: Loading;
  /** "Try again": it's asked for once more, and comes this time. */
  again: () => void;
}>({ is: "here", again: () => {} });

export const useData = () => useContext(DataContext);
