// What "Chat rules" says of private messages on a server: they're marked where the game's own are used, and a
// plugin's only where somebody said what its form is.
import { classOf, type RuleSet } from "../shared/world/chatRules";

export const PrivateNote = ({ set }: { set: RuleSet }) =>
  set.rules.some((rule) => classOf(set, rule.gives)?.meaning === "private") ? null : (
    <p data-name="private-note" className="text-note text-muted-foreground">
      Private messages are marked where the server uses Minecraft's own. This server may have its
      own form.
    </p>
  );
