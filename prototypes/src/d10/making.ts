// Which of D10's two options "What friends see" is drawn in; the prototype's bar switches it.
import { createContext, useContext } from "react";

/** `list`: every part in a list, the preview beside. `page`: the page itself is pressed. */
export type Making = "list" | "page";
export const MakingContext = createContext<Making>("list");
export const useMaking = (): Making => useContext(MakingContext);
