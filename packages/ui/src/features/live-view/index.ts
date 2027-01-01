// The live view's entrance. Nothing of it is loaded before one is opened: `LiveView` is a chunk of
// its own, three.js another, and the thread that builds the faces a third (ADR-0078). So whoever
// holds one puts it into a `Suspense`, and imports it from here alone.
import { lazy } from "react";

export const LiveView = lazy(() =>
  import("./LiveView").then((module) => ({ default: module.LiveView })),
);

export type { LiveViewProps } from "./LiveView";
export { type Big, type LiveViewState, needsPicture, type PictureState } from "./state";
