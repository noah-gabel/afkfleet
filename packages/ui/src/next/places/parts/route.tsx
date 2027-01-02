// The page with every part, for whoever builds a screen or judges the look.
import { createRoute } from "@tanstack/react-router";

import { rootRoute } from "../../frame/rootRoute";
import { Parts } from "./Parts";

/** `/parts`. */
export const route = createRoute({
  getParentRoute: () => rootRoute,
  path: "/parts",
  component: Parts,
});
