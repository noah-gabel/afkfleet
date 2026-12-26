// Where the door has the motion of option E and of the new first screens (D6). The other options, with the
// first screens as they were, keep theirs.
import { usePc } from "../frame/pc";

export function useLively(): boolean {
  const { option, first } = usePc();
  return option === "e" || first === "new";
}
