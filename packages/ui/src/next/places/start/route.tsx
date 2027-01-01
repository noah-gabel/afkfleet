// Where the new interface starts.
import { createRoute } from "@tanstack/react-router";

import { rootRoute } from "../../frame/rootRoute";
import { Start } from "./Start";

/** `/`, the start. */
export const route = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  component: Start,
});
