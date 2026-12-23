// The two rows of a bot's health and hunger, before and after a hit.
import { VitalRow } from "../shared/bot/Vitals";
import type { StageProps } from "./stage";

export function HeartsStage({ there }: StageProps) {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-3 p-4">
      <div className="flex flex-col gap-3">
        <VitalRow kind="health" value={there ? 13 : 20} />
        <VitalRow kind="hunger" value={there ? 9 : 14} />
      </div>
    </div>
  );
}
