// The tuning panel's "Problems and alternatives": what goes wrong with the user's own values, a button that
// leads to the screen it shows on, and one that switches between their version and another one (D2-6).
import { type AlternativeId, alternativesIn, inOrder, type Visit } from "./alternatives";
import { BarButton } from "./BarButton";

export function Problems({
  topic,
  on,
  onChange,
  onVisit,
}: {
  /** The one that's open: not every entry is about each. */
  topic: string;
  /** The alternatives that are on. */
  on: readonly AlternativeId[];
  onChange: (on: readonly AlternativeId[]) => void;
  onVisit: (to: Visit) => void;
}) {
  return (
    <ul className="flex flex-col gap-2">
      {alternativesIn(topic).map(({ id, title, problem, instead, visit }) => {
        const isOn = on.includes(id);
        return (
          <li
            key={id}
            data-alternative={id}
            className={`flex flex-col gap-1.5 rounded-md border p-2 ${isOn ? "border-frame-foreground" : "border-frame-accent"}`}
          >
            <span className="font-semibold">{title}</span>
            <p>{problem}</p>
            <p className="text-frame-muted">
              <span className="font-semibold">
                {isOn ? "You see the alternative" : "Alternative"}:
              </span>{" "}
              {instead}
            </p>
            <span className="flex flex-wrap gap-1.5">
              <BarButton title={`Opens where it shows: ${title}`} onClick={() => onVisit(visit)}>
                Go there
              </BarButton>
              <BarButton
                title={title}
                onClick={() =>
                  onChange(isOn ? on.filter((one) => one !== id) : inOrder([...on, id]))
                }
              >
                {isOn ? "Back to mine" : "Show the alternative"}
              </BarButton>
            </span>
          </li>
        );
      })}
    </ul>
  );
}
