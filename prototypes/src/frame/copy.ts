// Puts a text on the clipboard, also from a page opened from the disk. Nothing leaves the PC.

/** Copies `text`; the answer says whether it worked. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // Not allowed here: the old way, through a field nobody sees.
    const field = document.createElement("textarea");
    field.value = text;
    field.style.position = "fixed";
    field.style.opacity = "0";
    const back = document.activeElement;
    document.body.append(field);
    field.select();
    const copied = document.execCommand("copy");
    field.remove();
    if (back instanceof HTMLElement) {
      back.focus({ preventScroll: true });
    }
    return copied;
  }
}
