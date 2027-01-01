// The live view's worker: a core with a thread of its own, so that no amount of blocks makes the
// page wait. It's a file of the app's own, which the release CSP lets run as it is (S3).
import type { FromCore, ToCore } from "./protocol";
import { inSlices } from "./slices";

/** As much of a worker's surroundings as is used here; the DOM's types have none. */
interface WorkerScope {
  onmessage: ((event: MessageEvent<ToCore>) => void) | null;
  postMessage(message: FromCore, transfer: Transferable[]): void;
}
const scope = globalThis as unknown as WorkerScope;

/** How long it works before it looks for messages, in ms. */
const SLICE = 25;

// A message to itself comes behind the ones that wait already, and without a timer's delay.
const { port1, port2 } = new MessageChannel();
const waiting: (() => void)[] = [];
port1.onmessage = () => waiting.shift()?.();

const take = inSlices(
  {
    now: () => performance.now(),
    send: (message, transfer) => scope.postMessage(message, transfer),
  },
  SLICE,
  (run) => {
    waiting.push(run);
    port2.postMessage(undefined);
  },
);
scope.onmessage = ({ data }) => take(data);
