// What the editor says.
export const KEYBOARD_HINT =
  "Ctrl+Space suggests, Ctrl+F finds. Tab indents; press Esc and then Tab to leave the editor.";

export const unknownMember = (chain: string, name: string): string =>
  chain === "settings" ? `There's no setting called ${name}.` : `${chain} has no ${name}.`;
export const notCalled = (chain: string, signature: string): string =>
  `${chain} does something: write ${signature}.`;
export const notAMethod = (chain: string): string =>
  `${chain} is a value: leave out the parentheses.`;
export const undeclaredMessage = (key: string): string => `There's no message “${key}” yet.`;
export const undeclaredReply = (key: string): string => `There's no reply “${key}” yet.`;
export const undeclaredSign = (key: string): string => `There's no sign “${key}” yet.`;
export const undeclaredSentence = (key: string): string => `There's no sentence “${key}” yet.`;
export const undeclaredNumber = (key: string): string => `There's no number “${key}” yet.`;
