// Linking a Microsoft account, or an account again (Plan.md P9.8, ADR-0018), on a route of
// its own (the user's U9 at group F's plan review), in two steps:
// 1. "Get a code": nothing starts before that click. Who may link a Bedrock account (`/me`,
//    ADR-0074) chooses the edition here, Java first; nobody else learns that there is such a thing;
// 2. the code with "Copy code", Microsoft's page, which opens by itself once (U10) and again
//    on "Open Microsoft's page", and the flow's live status (useLinkFlowStatus). A link that worked
//    says whose account is connected now, with its head and its edition.
//
// What Microsoft's page will call us, and the warning about codes, stand over every button that leads
// there: also over "Get a code", as the page opens by itself then.
//
// The start answers the user code, a secret, so it's a direct call, never a query or a
// mutation; the code lives only in this screen's state, and goes when the flow ends or the
// user leaves (CLAUDE.md). The page opens through the Rust side, which opens only the link it
// checked when the answer arrived; the webview never names a URL. A start's 429 and 503 each
// get one text naming every cause, with the server's wait counting down (S7).
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useId, useState } from "react";

import { toApiError } from "../../../api/ApiError";
import { useApiClient } from "../../../api/context";
import { describeError } from "../../../api/describeError";
import { accountQuery, meQuery, useMe } from "../../../api/queries";
import { DrawnHead } from "../../../components/DrawnHead";
import { RetryWaitMessage } from "../../../components/RetryWaitMessage";
import { Alert, AlertDescription } from "../../../components/ui/alert";
import { Button } from "../../../components/ui/button";
import type { AccountResponse } from "../../../generated/AccountResponse";
import type { CommandError } from "../../../generated/CommandError";
import type { Edition } from "../../../generated/Edition";
import { retryRequest, useRetryWait } from "../../../hooks/useRetryWait";
import { useAlive } from "../../../hooks/useStepGuard";
import { copyWithToast } from "../../../lib/clipboard";
import { BEDROCK_NOT_YET, BEDROCK_SERVERS, EDITION, editionLabel } from "../../../lib/edition";
import { formatClock } from "../../../lib/time";
import { AuthCard } from "../../auth/components/AuthCard";
import { useLinkFlowStatus } from "../hooks/useLinkFlowStatus";
import { bedrockOutOfReach } from "../permissions";
import {
  BEDROCK_ADMINS,
  BEDROCK_INTRO,
  BEDROCK_OFF,
  BEDROCK_SAME_PLAYER,
  bedrockRefused,
  beforeMicrosoft,
  CODE_COPIED,
  COPY_FAILED,
  couldntOpen,
  flowText,
  LINK_GONE,
  LINK_INTRO,
  LINK_NOT_MICROSOFTS,
  LINK_WARNING,
  linkAgainIntro,
  NOTHING_TO_OPEN,
  pendingNote,
  START_BUSY,
  START_LIMITED,
  START_OFFLINE,
  START_OVER_QUOTA,
  START_PENDING,
  startFailed,
} from "../texts";

/** What a refused start says, and the wait it asks for, if any. */
export interface StartRefusal {
  readonly message: string;
  readonly seconds?: number;
}

/**
 * A refused start's text (S7 in ADR-0018's group F): one per status, whatever its cause;
 * `again` is the account being linked again, which tells its 409 apart. A Bedrock link has refusals
 * of its own (ADR-0074): a 404 for a new one, and a 403 or a 409 for one again.
 */
export function startRefusal(
  error: CommandError,
  again: Pick<AccountResponse, "kind" | "status"> | undefined,
  edition: Edition,
): StartRefusal {
  const api = error.api;
  const seconds = api?.retry_after_secs;
  const wait = seconds !== undefined && seconds > 0 ? { seconds } : {};
  if (error.code === "invalid_verification_link") {
    return { message: LINK_NOT_MICROSOFTS };
  }
  if (edition === "bedrock") {
    if (again === undefined && api?.status === 404) {
      return { message: BEDROCK_OFF };
    }
    if (again !== undefined && api?.status === 403) {
      return { message: BEDROCK_ADMINS };
    }
    if (again !== undefined && api?.status === 409 && again.status !== "pending") {
      return { message: BEDROCK_OFF };
    }
  }
  switch (api?.status) {
    case 409:
      if (again === undefined) {
        return { message: START_OVER_QUOTA };
      }
      return { message: again.kind === "offline" ? START_OFFLINE : START_PENDING };
    case 429:
      return { message: START_LIMITED, ...wait };
    case 503:
      return { message: START_BUSY, ...wait };
    default: {
      const request = retryRequest(error);
      return request === undefined
        ? { message: startFailed(describeError(error)) }
        : { message: startFailed(request.message), seconds: request.seconds };
    }
  }
}

/** A running flow, as the screen holds it: the code only until the flow ends. */
interface Started {
  readonly flowId: string;
  readonly edition: Edition;
  readonly code: string | null;
  readonly link: string;
}

/** The states after which a new code may be asked for. */
const RETRYABLE: ReadonlySet<string> = new Set(["declined", "expired", "failed", "refused"]);

/** The link screen: a new link, or account `again` linked again. */
export function LinkScreen({ again }: { again?: string }) {
  const relinked = useAccountIfAgain(again);
  const { data: user } = useMe();
  const queryClient = useQueryClient();
  const api = useApiClient();
  const alive = useAlive();
  const wait = useRetryWait();
  const [chosen, setChosen] = useState<Edition>("java");
  const [started, setStarted] = useState<Started | null>(null);
  const [starting, setStarting] = useState(false);
  const [startError, setStartError] = useState<string>();
  const [openError, setOpenError] = useState<string>();
  const status = useLinkFlowStatus(started?.flowId ?? null);
  const name = relinked?.name;
  const choice = again === undefined && user?.may_link_bedrock === true;
  // What "Get a code" starts is what the screen shows: Java wherever there's no choice.
  const offered = again === undefined ? (choice ? chosen : "java") : (relinked?.edition ?? "java");
  const edition = started?.edition ?? offered;
  // Which of its names Microsoft's page will show: unknown until the account that's linked again is read.
  const shownAs = again === undefined ? edition : relinked?.edition;
  const refused =
    relinked !== undefined && user !== undefined && bedrockOutOfReach(relinked, user)
      ? bedrockRefused(user.role)
      : undefined;

  // The code is a secret: it goes as soon as the flow ends.
  useEffect(() => {
    if (status.ended) {
      setStarted((current) =>
        current === null || current.code === null ? current : { ...current, code: null },
      );
    }
  }, [status.ended]);

  async function open(link: string): Promise<void> {
    setOpenError(undefined);
    try {
      await api.openVerificationLink();
    } catch (rejection) {
      if (!alive.current) {
        return;
      }
      const error = toApiError(rejection).error;
      setOpenError(
        error.code === "verification_link_open"
          ? couldntOpen(link)
          : error.code === "no_verification_link"
            ? NOTHING_TO_OPEN
            : describeError(error),
      );
    }
  }

  /** Starts a flow for `of`; a new code for a flow that ended keeps that flow's edition. */
  async function getCode(of: Edition): Promise<void> {
    if (starting || wait.waiting !== null) {
      return;
    }
    setStartError(undefined);
    setOpenError(undefined);
    wait.reset();
    setStarting(true);
    try {
      const answer =
        again !== undefined
          ? await api.relinkAccount(again)
          : of === "bedrock"
            ? await api.startBedrockLink()
            : await api.startLink();
      if (!alive.current) {
        return;
      }
      setStarted({
        flowId: answer.flow_id,
        edition: of,
        code: answer.user_code,
        link: answer.verification_uri,
      });
      await open(answer.verification_uri);
    } catch (rejection) {
      if (!alive.current) {
        return;
      }
      const error = toApiError(rejection).error;
      const refusal = startRefusal(error, relinked, of);
      if (refusal.message === BEDROCK_OFF || refusal.message === BEDROCK_ADMINS) {
        // What `/me` said of it no longer holds: read again, the screen offers it no more.
        void queryClient.invalidateQueries({ queryKey: meQuery(api).queryKey });
      }
      if (refusal.seconds === undefined) {
        setStartError(refusal.message);
      } else {
        wait.startFor({ message: refusal.message, seconds: refusal.seconds });
      }
    } finally {
      if (alive.current) {
        setStarting(false);
      }
    }
  }

  const title =
    again === undefined ? "Link a Microsoft account" : `Link ${name ?? "the account"} again`;
  const intro =
    again !== undefined
      ? linkAgainIntro(name ?? "the account")
      : edition === "bedrock"
        ? BEDROCK_INTRO
        : LINK_INTRO;
  const data = status.data;
  const ended = status.ended;
  const canRetry = status.gone || (data !== undefined && ended && RETRYABLE.has(data.status));
  const linkedId = data?.status === "linked" ? (data.account_id ?? again) : undefined;

  return (
    <AuthCard title={title} intro={intro}>
      {started === null ? (
        <>
          {choice ? (
            <EditionChoice chosen={offered} disabled={starting} onChoose={setChosen} />
          ) : null}
          {startError === undefined || startError === refused ? null : (
            <p role="alert" className="text-sm text-destructive">
              {startError}
            </p>
          )}
          {refused === undefined ? null : <p className="text-sm">{refused}</p>}
          <RetryWaitMessage wait={wait} />
          {refused === undefined ? <BeforeMicrosoft edition={shownAs} /> : null}
          <div className="flex flex-wrap gap-2">
            {refused === undefined ? (
              <Button
                type="button"
                disabled={starting || wait.waiting !== null}
                onClick={() => void getCode(offered)}
              >
                Get a code
              </Button>
            ) : null}
            <Button asChild variant="outline">
              <Link to="/accounts" replace>
                Back to accounts
              </Link>
            </Button>
          </div>
        </>
      ) : (
        <>
          {started.code === null ? null : (
            <div className="flex flex-col gap-3">
              <p className="text-sm text-muted-foreground">Your code</p>
              <div className="flex flex-wrap items-center gap-3">
                <code className="rounded-md bg-muted px-3 py-2 font-mono text-2xl tracking-widest select-all">
                  {started.code}
                </code>
                <Button
                  type="button"
                  variant="outline"
                  onClick={() => {
                    if (started.code !== null) {
                      void copyWithToast(started.code, CODE_COPIED, COPY_FAILED);
                    }
                  }}
                >
                  Copy code
                </Button>
              </div>
              <BeforeMicrosoft edition={shownAs} />
              <Button type="button" className="self-start" onClick={() => void open(started.link)}>
                Open Microsoft's page
              </Button>
            </div>
          )}
          {openError === undefined || ended ? null : (
            <p role="alert" className="text-sm text-destructive select-text">
              {openError}
            </p>
          )}
          <FlowLine
            again={again !== undefined}
            edition={started.edition}
            name={name}
            status={status}
            onTryAgain={status.refetch}
          />
          {canRetry ? <BeforeMicrosoft edition={shownAs} /> : null}
          <div className="flex flex-wrap gap-2">
            {canRetry ? (
              <Button
                type="button"
                disabled={starting}
                onClick={() => {
                  setStarted(null);
                  void getCode(started.edition);
                }}
              >
                Get a new code
              </Button>
            ) : null}
            {linkedId === undefined ? null : (
              <Button asChild>
                <Link to="/accounts/$id" params={{ id: linkedId }} replace>
                  Open account
                </Link>
              </Button>
            )}
            <Button asChild variant="outline">
              <Link to="/accounts" replace>
                Back to accounts
              </Link>
            </Button>
          </div>
        </>
      )}
    </AuthCard>
  );
}

/** What Microsoft's page will call us, and the warning about codes: over what leads there. */
function BeforeMicrosoft({ edition }: { edition: Edition | undefined }) {
  return (
    <Alert>
      <AlertDescription className="text-foreground">
        <p>{beforeMicrosoft(edition)}</p>
        <p>{LINK_WARNING}</p>
      </AlertDescription>
    </Alert>
  );
}

/** Which edition a new link is for: Java first, and what a Bedrock account is under it. */
function EditionChoice({
  chosen,
  disabled,
  onChoose,
}: {
  chosen: Edition;
  disabled: boolean;
  onChoose: (edition: Edition) => void;
}) {
  const hintId = useId();
  return (
    <fieldset className="flex flex-col gap-2" disabled={disabled}>
      <legend className="text-sm font-semibold">{EDITION}</legend>
      {EDITIONS.map((edition) => (
        <label key={edition} className="flex items-start gap-2 text-sm">
          <input
            type="radio"
            name="edition"
            value={edition}
            checked={chosen === edition}
            aria-describedby={edition === "bedrock" ? hintId : undefined}
            onChange={() => onChoose(edition)}
            className="mt-1 accent-primary"
          />
          {editionLabel(edition)}
        </label>
      ))}
      <p id={hintId} className="ml-5 text-xs text-muted-foreground">
        {BEDROCK_NOT_YET} {BEDROCK_SERVERS} {BEDROCK_SAME_PLAYER}
      </p>
    </fieldset>
  );
}

/** The editions a new link may be for, the usual one first. */
const EDITIONS: readonly Edition[] = ["java", "bedrock"];

/** The account being linked again, once read; nothing, and no read, for a new link. */
function useAccountIfAgain(id: string | undefined): AccountResponse | undefined {
  const api = useApiClient();
  const account = useQuery({ ...accountQuery(api, id ?? ""), enabled: id !== undefined });
  return id === undefined ? undefined : account.data;
}

/** The flow's line: its state, the 404, or a failed read with "Try again". */
function FlowLine({
  again,
  edition,
  name,
  status,
  onTryAgain,
}: {
  again: boolean;
  edition: Edition;
  name: string | undefined;
  status: ReturnType<typeof useLinkFlowStatus>;
  onTryAgain: () => void;
}) {
  if (status.gone) {
    return <p role="status">{LINK_GONE}</p>;
  }
  const data = status.data;
  if (status.error !== null && !status.ended) {
    return (
      <div className="flex flex-col gap-2">
        <p role="alert" className="text-sm text-destructive">
          {describeError(toApiError(status.error).error)}
        </p>
        <Button type="button" variant="outline" className="self-start" onClick={onTryAgain}>
          Try again
        </Button>
      </div>
    );
  }
  if (data === undefined) {
    return null;
  }
  const shown = data.name ?? name;
  const text = flowText(data.status, {
    again,
    edition,
    name: shown,
    reason: data.reason,
    until: data.expires_at === undefined ? undefined : formatClock(data.expires_at),
  });
  // One element for every state, so that a screen reader reads each new one out.
  return (
    <div role="status">
      {data.status === "linked" ? (
        <div className="flex items-center gap-3">
          <DrawnHead name={shown ?? ""} className="size-12 rounded-md" />
          <div className="flex min-w-0 flex-col gap-0.5">
            <p className="text-base font-semibold break-words">{text}</p>
            <p className="text-sm text-muted-foreground">
              {EDITION}: {editionLabel(data.edition ?? edition)}
            </p>
            {data.account_status === "pending" ? (
              <p className="text-sm">{pendingNote(data.edition ?? edition)}</p>
            ) : null}
          </div>
        </div>
      ) : (
        <p>{text}</p>
      )}
    </div>
  );
}
