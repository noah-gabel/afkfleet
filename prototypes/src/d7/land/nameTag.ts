// The name of somebody in the live view: one of the page's own parts over the picture, so it's sharp at any
// size and has a ground of its own over whatever is behind it.
export function nameTag(text: string): HTMLSpanElement {
  const name = document.createElement("span");
  name.dataset.name = "view-name";
  name.dataset.who = text;
  name.className =
    "pointer-events-none absolute top-0 left-0 rounded-sm bg-stage-panel px-1.5 font-mono text-xs leading-5 whitespace-nowrap text-game-fg";
  name.textContent = text;
  return name;
}
