// Whether this PC can draw the bot's eyes at all. It's asked before three.js is loaded, which then
// draws with the same context.

export interface Graphics {
  readonly canvas: HTMLCanvasElement;
  readonly context: WebGL2RenderingContext;
  /** How many pictures one array of textures takes. */
  readonly pictures: number;
}

/** A canvas in `place` that the graphics card draws on, or nothing where there's none. */
export function openGraphics(place: HTMLElement): Graphics | undefined {
  const canvas = document.createElement("canvas");
  const context = canvas.getContext("webgl2", {
    alpha: false,
    antialias: true,
    powerPreference: "low-power",
    stencil: false,
  });
  if (context === null) {
    return undefined;
  }
  canvas.className = "block size-full";
  canvas.setAttribute("aria-hidden", "true");
  place.append(canvas);
  const pictures: unknown = context.getParameter(context.MAX_ARRAY_TEXTURE_LAYERS);
  return { canvas, context, pictures: typeof pictures === "number" ? pictures : 256 };
}

/**
 * Gives it back where the eyes never took it. The browser would keep the context until its canvas
 * is collected, and it has room for only a few.
 */
export function closeGraphics({ canvas, context }: Graphics): void {
  context.getExtension("WEBGL_lose_context")?.loseContext();
  canvas.remove();
}
