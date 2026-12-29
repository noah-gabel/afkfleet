// What a person sets only for themself about the folds, apart from the rules, which are for the whole fleet.
import { Switch } from "../shared/ui";
import { useMine } from "./reads";
import { ONLY_FOR_YOU } from "./Would";

export function OwnSwitches({
  folds,
}: {
  /** The kinds of line that fold, and what each is called. */
  folds: readonly { id: string; them: string }[];
}) {
  const [mine, setMine] = useMine();
  return folds.length === 0 ? null : (
    <section data-name="only-for-you" className="flex flex-col gap-1.5 border-t pt-3">
      <h3 className="type-section">{ONLY_FOR_YOU}</h3>
      {folds.map(({ id, them }) => (
        <span key={id} className="flex items-center gap-2">
          <Switch
            data-name={`fold-for-me-${id}`}
            label={`Fold ${them}`}
            on={!mine.unfolded.includes(id)}
            onChange={(on) =>
              setMine({
                unfolded: on ? mine.unfolded.filter((one) => one !== id) : [...mine.unfolded, id],
              })
            }
          />
          Fold {them}
        </span>
      ))}
    </section>
  );
}
