// The page with the windows, the menus and the motion, for whoever builds a screen or judges the look.
import { createRoute } from "@tanstack/react-router";

import { rootRoute } from "../../frame/rootRoute";
import { WindowsPage } from "./WindowsPage";

/** `/windows`. */
export const route = createRoute({
  getParentRoute: () => rootRoute,
  path: "/windows",
  component: WindowsPage,
});
