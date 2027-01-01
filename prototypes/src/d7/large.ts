// Which of the room's two pictures is the large one (D7-1): the person's choice, kept for every bot. The app
// would keep it on the PC; here it lasts until "Start over".
import { createContext, useContext } from "react";

export type Large = "eyes" | "map";

export const LargeContext = createContext<{ large: Large; setLarge: (large: Large) => void }>({
  large: "eyes",
  setLarge: () => {},
});

export const useLarge = () => useContext(LargeContext);
