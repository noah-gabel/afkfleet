// A line of text in the game's own letters, for the user's own file: drawn from the sheet of letters that
// scripts/mojang.mjs read out of the jar, in the colour around it, each of its pixels a whole number of the
// screen's. Every other file has no such sheet and writes the line in the app's own type.
import textures from "virtual:textures";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import names from "./names.json";
import { useTextures } from "./Pixels";

/** The sheet's side, one letter's, and how many stand in a row. */
const SHEET = 128;
const LETTER = 8;
const IN_A_ROW = 16;
/** The game's space, and what's between two letters. */
const SPACE = 4;
const GAP = 1;
/** The letters the sheet has at their own number. */
const FIRST = 0x21;
const LAST = 0x7e;

interface Letters {
  picture: HTMLImageElement;
  /** How wide each is, by its number. */
  widths: readonly number[];
}

const HAS_SCREENS =
  textures?.[names.screens.font] !== undefined && textures[names.screens.chest] !== undefined;

/** Whether the game's letters and the screen of its chest are shown: this file has them, and they're wanted. */
export function useScreens(): boolean {
  return useTextures() && HAS_SCREENS;
}

/** The chest's screen as a picture's address. */
export const chestPicture = (): string =>
  `url(data:image/png;base64,${textures?.[names.screens.chest] ?? ""})`;

let letters: Promise<Letters> | null = null;

/** The sheet, read once: a letter is as wide as what's drawn of it. */
function readLetters(): Promise<Letters> {
  letters ??= (async () => {
    const picture = new Image();
    picture.src = `data:image/png;base64,${textures?.[names.screens.font] ?? ""}`;
    await picture.decode();
    const canvas = document.createElement("canvas");
    canvas.width = SHEET;
    canvas.height = SHEET;
    const pen = canvas.getContext("2d", { willReadFrequently: true });
    pen?.drawImage(picture, 0, 0);
    const pixels = pen?.getImageData(0, 0, SHEET, SHEET).data;
    const isDrawn = (x: number, y: number) => (pixels?.[(y * SHEET + x) * 4 + 3] ?? 0) > 0;
    const widths = Array.from({ length: LAST + 1 }, (_, code) => {
      const [left, top] = [(code % IN_A_ROW) * LETTER, Math.floor(code / IN_A_ROW) * LETTER];
      for (let x = LETTER - 1; x >= 0; x -= 1) {
        for (let y = 0; y < LETTER; y += 1) {
          if (isDrawn(left + x, top + y)) {
            return x + 1;
          }
        }
      }
      return 0;
    });
    return { picture, widths };
  })();
  return letters;
}

/** `text`, one letter after the other; what the sheet hasn't got is a question mark. */
function placed(text: string, { widths }: Letters) {
  let at = 0;
  const all = [...text].map((letter) => {
    const code = letter.codePointAt(0) ?? 0;
    const known = code >= FIRST && code <= LAST ? code : 0x3f;
    const one = { code: known, at, isSpace: letter === " " };
    at += one.isSpace ? SPACE : (widths[known] ?? 0) + GAP;
    return one;
  });
  return { all, width: Math.max(1, at - GAP) };
}

export function GameText({ text }: { text: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [sheet, setSheet] = useState<Letters | null>(null);
  useEffect(() => {
    let isHere = true;
    void readLetters().then((read) => {
      if (isHere) {
        setSheet(read);
      }
    });
    return () => {
      isHere = false;
    };
  }, []);
  useLayoutEffect(() => {
    const element = canvas.current;
    const pen = element?.getContext("2d");
    if (element == null || pen == null || sheet === null) {
      return;
    }
    const { all, width } = placed(text, sheet);
    element.width = width;
    element.height = LETTER;
    for (const { code, at, isSpace } of all) {
      if (!isSpace) {
        const [left, top] = [(code % IN_A_ROW) * LETTER, Math.floor(code / IN_A_ROW) * LETTER];
        pen.drawImage(sheet.picture, left, top, LETTER, LETTER, at, 0, LETTER, LETTER);
      }
    }
    pen.globalCompositeOperation = "source-in";
    pen.fillStyle = getComputedStyle(element).color;
    pen.fillRect(0, 0, width, LETTER);
    element.style.width = `calc(var(--pixel) * ${width})`;
    element.style.height = `calc(var(--pixel) * ${LETTER})`;
  }, [text, sheet]);
  return (
    <>
      <span className="sr-only">{text}</span>
      <span aria-hidden="true" className="block shrink-0">
        <canvas
          ref={canvas}
          data-game-text={text}
          className="block max-w-none [image-rendering:pixelated]"
        />
      </span>
    </>
  );
}
