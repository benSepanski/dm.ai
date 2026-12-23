import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  AbilityTarget,
  AbilityView,
  ChoiceChange,
  EditAction,
  EditOutcome,
  EditRequest,
  EditView,
  HistoryDetail,
  HistoryPage,
  HistorySummary,
  SavedRollPage,
} from "./engine";
import {
  ApiFailure,
  fetchEdits,
  mutateEdit,
  fetchHistory,
  fetchHistoryDetail,
  fetchSavedRolls,
  fetchVersionHistory,
} from "./api";
import { newDecisionId, signed } from "./log";
import { Sheet } from "./Sheet";
import { SheetDiffTable, withoutWhy } from "./VersionFlag";
import { Wizard } from "./Wizard";

function message(e: unknown): string {
  return String(e instanceof Error ? e.message : e);
}
export function ChoiceChanges({ changes }: { changes: ChoiceChange[] }) {
  return (
    <ul className="revision-choices">
      {changes.map((c, i) => (
        <li key={i}>
          <strong>{c.after?.slot_label ?? c.before?.slot_label}</strong>
          <div>
            {c.before?.selection_label ?? "Not selected"} →{" "}
            {c.after?.selection_label ?? "Removed"}
          </div>
        </li>
      ))}
    </ul>
  );
}

export function Revision({
  id,
  onExit,
  onApplied,
}: {
  id: string;
  onExit: () => void;
  onApplied: () => void;
}) {
  const [view, setView] = useState<EditView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [reopen, setReopen] = useState<number | null>(null);
  const [review, setReview] = useState<"apply" | "cancel" | null>(null);
  const [reason, setReason] = useState("");
  const [details, setDetails] = useState<Record<string, string> | null>(null);
  const [rolls, setRolls] = useState<SavedRollPage | null>(null);
  const panel = useRef<HTMLDivElement | null>(null);
  const detailsOpen = details !== null;
  useEffect(() => {
    const target = panel.current?.querySelector<HTMLElement>(
      '[role="dialog"], .revision-review input, .revision-review textarea',
    );
    target?.focus();
  }, [reopen, review, detailsOpen]);
  const pending = useRef<EditRequest | null>(null);
  const [retryAvailable, setRetryAvailable] = useState(false);
  useEffect(() => {
    void fetchEdits(id)
      .then(setView)
      .catch((e) => setError(message(e)));
  }, [id]);
  const dispatch = useCallback(
    async (request: EditRequest): Promise<EditOutcome> => {
      setBusy(true);
      setError(null);
      try {
        const result = await mutateEdit(id, request);
        pending.current = null;
        setRetryAvailable(false);
        setView(result.view);
        if (result.outcome === "conflict")
          setError(
            result.message ??
              "This character changed. Review the current state.",
          );
        return result;
      } catch (e) {
        setError(message(e));
        const uncertain = !(e instanceof ApiFailure) || e.status >= 500;
        if (!uncertain) pending.current = null;
        setRetryAvailable(uncertain);
        throw e;
      } finally {
        setBusy(false);
      }
    },
    [id],
  );
  const send = useCallback(
    async (action: EditAction, version?: number): Promise<EditOutcome> => {
      if (!view) throw new Error("Character is loading");
      if (pending.current)
        throw new Error(
          "Resolve the previous save with Retry save before making another change.",
        );
      const request: EditRequest = {
        operation_id: newDecisionId(),
        version: version ?? view.version,
        session: view.session,
        action,
      };
      pending.current = request;
      return dispatch(request);
    },
    [dispatch, view],
  );
  const act = async (action: EditAction) => {
    try {
      const result = await send(action);
      if (result.outcome !== "conflict") {
        setReopen(null);
        setReview(null);
        setDetails(null);
        setRolls(null);
        if (
          action.kind === "apply" ||
          action.kind === "cancel" ||
          action.kind === "details"
        )
          onApplied();
      }
    } catch {
      /* Error is visible beside the controls. */
    }
  };
  const editor = useMemo(
    () => ({
      send,
      onReview: () => setReview("apply"),
      atTarget: view?.current_level === view?.target_level,
    }),
    [send, view?.current_level, view?.target_level],
  );
  if (!view)
    return (
      <p role={error ? "alert" : "status"}>{error ?? "Loading revision…"}</p>
    );
  const later = view.levels.filter((l) => reopen !== null && l.level > reopen);
  return (
    <div ref={panel} className="revision-page">
      <header className="revision-header">
        <button onClick={onExit}>← Playable sheet</button>
        <h1>{view.session ? "Revision in progress" : "Edit character"}</h1>
        <p>
          {view.session
            ? `Unapplied working build · level ${view.current_level} of ${view.target_level}. Your playable character stays unchanged until Apply.`
            : "Correct your build or narrative details. This does not record DM approval or enforce retraining costs."}
        </p>
        {error && <p role="alert">{error}</p>}
        {retryAvailable && (
          <div>
            <p>The last save needs reconciliation before another change.</p>
            <button
              disabled={busy}
              onClick={() => {
                if (pending.current)
                  void dispatch(pending.current).catch(() => undefined);
              }}
            >
              Retry save
            </button>
            <button
              disabled={busy}
              onClick={() =>
                void fetchEdits(id)
                  .then((v) => {
                    setView(v);
                    pending.current = null;
                    setRetryAvailable(false);
                    setError(
                      "Current saved state loaded. Review it before making another change.",
                    );
                  })
                  .catch((e) => setError(message(e)))
              }
            >
              Reload saved state
            </button>
          </div>
        )}
        {view.blocked && <p role="alert">{view.blocked}</p>}
        {!view.blocked && (
          <div className="revision-actions">
            {view.levels.map((level) => (
              <button
                disabled={busy || retryAvailable}
                key={level.level}
                onClick={() => setReopen(level.level)}
              >
                {view.session ? "Reopen" : "Edit"}{" "}
                {level.level === 1 ? "creation" : `level ${level.level}`}
              </button>
            ))}
            {!view.session && (
              <button
                disabled={busy}
                onClick={() =>
                  setDetails(
                    Object.fromEntries(
                      view.narrative.map((s) => [
                        s.id,
                        s.decision?.selection.kind === "text"
                          ? s.decision.selection.value
                          : "",
                      ]),
                    ),
                  )
                }
              >
                Edit details
              </button>
            )}
          </div>
        )}
        {view.session && (
          <button
            disabled={busy || retryAvailable}
            onClick={() => setReview("cancel")}
          >
            Cancel revision
          </button>
        )}
        <details>
          <summary>Playable baseline</summary>
          <Sheet sheet={view.baseline} />
        </details>
      </header>
      {reopen !== null && (
        <section
          className="revision-review"
          role="dialog"
          tabIndex={-1}
          aria-label="Reopen level preview"
        >
          <h2>Reopen {reopen === 1 ? "creation" : `level ${reopen}`}</h2>
          <p>
            Choices at this level stay selected. Changing one will preview its
            dependent choices. All choices at later levels listed below leave
            the working build and need reconfirming. Their records stay in
            history.
          </p>
          {later.length === 0 ? (
            <p>No later-level choices will be removed.</p>
          ) : (
            later.map((l) => (
              <section key={l.level}>
                <h3>Level {l.level}</h3>
                <ul>
                  {l.choices.map((c, i) => (
                    <li key={i}>
                      {c.slot_label}: {c.selection_label}
                    </li>
                  ))}
                </ul>
              </section>
            ))
          )}
          <button
            disabled={busy}
            onClick={() =>
              void act({
                kind: view.session ? "reopen" : "start",
                level: reopen,
              })
            }
          >
            Reopen and continue
          </button>
          <button disabled={busy} onClick={() => setReopen(null)}>
            Keep current build
          </button>
        </section>
      )}
      {details !== null && (
        <form
          className="revision-review"
          onSubmit={(e) => {
            e.preventDefault();
            void act({
              kind: "details",
              changes: view.narrative.map((s) => ({
                id: newDecisionId(),
                slot: s.id,
                source: "player",
                selection: { kind: "text", value: details[s.id] ?? "" },
              })),
            });
          }}
        >
          <h2>Edit details</h2>
          {view.narrative.map((s) => (
            <label key={s.id}>
              {s.label}
              {s.kind.kind === "text" && s.kind.multiline ? (
                <textarea
                  value={details[s.id] ?? ""}
                  onChange={(e) =>
                    setDetails({ ...details, [s.id]: e.target.value })
                  }
                />
              ) : (
                <input
                  value={details[s.id] ?? ""}
                  required={s.required}
                  onChange={(e) =>
                    setDetails({ ...details, [s.id]: e.target.value })
                  }
                />
              )}
            </label>
          ))}
          <button disabled={busy || retryAvailable} type="submit">
            Save details
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => setDetails(null)}
          >
            Cancel
          </button>
        </form>
      )}
      {view.session && (
        <details className="revision-reference">
          <summary>Previous choices and recorded dice</summary>
          {view.reference.map((l) => (
            <section key={l.level}>
              <h3>Original level {l.level}</h3>
              <ul>
                {l.choices.map((c, i) => (
                  <li key={i}>
                    {c.slot_label}: {c.selection_label}
                  </li>
                ))}
              </ul>
            </section>
          ))}
          <button
            disabled={busy}
            onClick={() =>
              void fetchSavedRolls(id)
                .then(setRolls)
                .catch((e) => setError(message(e)))
            }
          >
            Show recorded dice
          </button>
          {rolls && (
            <p>
              To reuse a record, reopen its level and clear the existing choice
              first.
            </p>
          )}
          {rolls?.rolls.map((r) => (
            <div className="saved-roll" key={r.record}>
              <p>
                {r.choice.slot_label}: {r.choice.selection_label}
              </p>
              <details>
                <summary>Recorded faces and origin</summary>
                <pre>{JSON.stringify(r.choice.selection, null, 2)}</pre>
              </details>
              <button
                disabled={
                  busy ||
                  !!view.blocked ||
                  !view.draft?.projection.steps.some((s) =>
                    s.slots.some((c) => c.id === r.choice.slot && !c.decision),
                  )
                }
                onClick={() =>
                  void act({
                    kind: "reuse",
                    slot: r.choice.slot,
                    record: r.record,
                  })
                }
              >
                Reuse these recorded dice
              </button>
            </div>
          ))}
          {rolls?.next != null && (
            <button
              onClick={() =>
                void fetchSavedRolls(id, rolls.next ?? 0)
                  .then(setRolls)
                  .catch((e) => setError(message(e)))
              }
            >
              More recorded dice
            </button>
          )}
        </details>
      )}
      {review && (
        <section
          role="dialog"
          tabIndex={-1}
          aria-label={
            review === "apply" ? "Review revision" : "Cancel revision preview"
          }
          className="revision-review"
        >
          <h2>
            {review === "apply" ? "Review changes" : "Cancel this revision?"}
          </h2>
          <p>
            {review === "apply"
              ? "Apply replaces your playable build at the same level."
              : "Your playable build stays unchanged. All confirmed work below remains in history as canceled."}
          </p>
          <ChoiceChanges changes={view.changed_choices} />
          <SheetDiffTable
            differences={view.deltas}
            oldHeading="Playable baseline"
            newHeading="Working revision"
          />
          {review === "apply" && (
            <label>
              Reason for this correction
              <textarea
                value={reason}
                onChange={(e) => setReason(e.target.value)}
              />
            </label>
          )}
          <button
            disabled={
              busy || retryAvailable || (review === "apply" && !reason.trim())
            }
            onClick={() =>
              void act(
                review === "apply"
                  ? { kind: "apply", reason }
                  : { kind: "cancel" },
              )
            }
          >
            {review === "apply" ? "Apply changes" : "Cancel and keep history"}
          </button>
          <button disabled={busy} onClick={() => setReview(null)}>
            Keep editing
          </button>
        </section>
      )}
      {view.draft && !view.blocked && (
        <Wizard
          key={`${view.session}:${view.current_level}`}
          initial={view.draft}
          revision={editor}
          onFinalized={() => undefined}
          onExit={onExit}
        />
      )}
      {view.blocked && view.candidate && (
        <section>
          <h2>Last saved working preview</h2>
          <Sheet sheet={view.candidate} />
        </section>
      )}
      {!view.session && (
        <section>
          <h2>Recorded choices</h2>
          {view.levels.map((l) => (
            <details key={l.level}>
              <summary>Level {l.level}</summary>
              <ul>
                {l.choices.map((c, i) => (
                  <li key={i}>
                    {c.slot_label}: {c.selection_label}
                  </li>
                ))}
              </ul>
            </details>
          ))}
        </section>
      )}
    </div>
  );
}

const ABILITY_OUTCOMES: Record<string, string> = {
  ability_added: "DM ability added",
  ability_edited: "DM ability edited",
  ability_removed: "DM ability removed",
};
function titleOf(e: HistorySummary): string {
  const what = ABILITY_OUTCOMES[e.outcome] ?? e.outcome;
  return e.ability ? `${what}: ${e.ability}` : what;
}
function RecordedAbility({
  heading,
  view,
  targets,
}: {
  heading: string;
  view: AbilityView;
  targets: AbilityTarget[];
}) {
  const { ability, reason } = view;
  return (
    <section>
      <h4>
        {heading}: {ability.name}
      </h4>
      <p>Reason: {reason}</p>
      {ability.text !== "" && <p className="dm-text">{ability.text}</p>}
      <ul>
        {ability.modifiers.map((m, i) => (
          <li key={i}>
            {signed(m.amount)}{" "}
            {targets.find((t) => t.id === m.target)?.label ?? m.target}{" "}
            {m.situation}
          </li>
        ))}
        {ability.grants.map((g) => (
          <li key={g.content}>{g.name}</li>
        ))}
      </ul>
    </section>
  );
}

export function RevisionHistory({ id }: { id: string }) {
  const [open, setOpen] = useState(false);
  const [page, setPage] = useState<HistoryPage | null>(null);
  const [detail, setDetail] = useState<HistoryDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [versions, setVersions] = useState<Awaited<
    ReturnType<typeof fetchVersionHistory>
  > | null>(null);
  const run = (work: Promise<void>) => {
    void work.catch((e) => setError(message(e)));
  };
  return (
    <section className="revision-history">
      <button
        onClick={() => {
          setOpen(!open);
          if (!open) run(fetchHistory(id).then(setPage));
        }}
      >
        Change history
      </button>
      {open && (
        <>
          <p>
            Revision history starts with this feature. Earlier discarded choices
            cannot be reconstructed. Times are recorded by the server; reasons
            do not authenticate a DM.
          </p>
          {error && <p role="alert">{error}</p>}
          {page?.cloned_from && (
            <p>
              Cloned from {page.cloned_from}. This character has independent
              revision history.
            </p>
          )}
          {page?.entries.length === 0 && (
            <p>No changes recorded yet.</p>
          )}
          <ul>
            {page?.entries.map((e) => (
              <li key={e.sequence}>
                <button
                  onClick={() =>
                    run(fetchHistoryDetail(id, e.sequence).then(setDetail))
                  }
                >
                  {titleOf(e)} · {new Date(e.at_millis).toLocaleString()}
                  {e.reason ? ` · ${e.reason}` : ""}
                </button>
              </li>
            ))}
          </ul>
          {page?.next != null && (
            <button
              onClick={() =>
                run(fetchHistory(id, page.next ?? undefined).then(setPage))
              }
            >
              Older history
            </button>
          )}
          {detail && (
            <article>
              <h3>
                {titleOf(detail.summary)}
                {" · "}
                {detail.summary.reason || "Saved character changes"}
              </h3>
              <p>Rules version: {detail.summary.rules_version}</p>
              {detail.ability?.before && (
                <RecordedAbility heading="Before" view={detail.ability.before} targets={detail.ability.targets} />
              )}
              {detail.ability?.after && (
                <RecordedAbility heading="After" view={detail.ability.after} targets={detail.ability.targets} />
              )}
              <ChoiceChanges changes={detail.changes} />
              <SheetDiffTable
                differences={
                  detail.ability ? withoutWhy(detail.deltas) : detail.deltas
                }
                oldHeading="Before"
                newHeading={detail.ability ? "After" : "Candidate"}
              />
              {detail.ability && detail.ability.recalculated.length > 0 && (
                <>
                  <p>
                    Already out of date before this change, and recalculated
                    with it:
                  </p>
                  <SheetDiffTable
                    differences={withoutWhy(detail.ability.recalculated)}
                    oldHeading="Saved"
                    newHeading="Recalculated"
                  />
                </>
              )}
              {detail.baseline && detail.candidate && (
                <>
                  <details>
                    <summary>Saved sheets</summary>
                    <Sheet sheet={detail.baseline} />
                    <Sheet sheet={detail.candidate} />
                  </details>
                  <h4>Confirmed operations</h4>
                </>
              )}
              {detail.operations.map((o) => (
                <details key={o.id}>
                  <summary>
                    {o.action} · {new Date(o.at_millis).toLocaleString()}
                  </summary>
                  <ChoiceChanges changes={o.changes} />
                  <details>
                    <summary>Original decisions and recorded dice</summary>
                    <pre>
                      {JSON.stringify(
                        { removed: o.removed, added: o.added },
                        null,
                        2,
                      )}
                    </pre>
                  </details>
                </details>
              ))}
              {detail.next != null && (
                <button
                  onClick={() =>
                    run(
                      fetchHistoryDetail(
                        id,
                        detail.summary.sequence,
                        detail.next ?? 0,
                      ).then(setDetail),
                    )
                  }
                >
                  More operations
                </button>
              )}
            </article>
          )}
          <button
            onClick={() => run(fetchVersionHistory(id).then(setVersions))}
          >
            Version-resolution history
          </button>
          {versions?.map((e, i) => (
            <details key={i}>
              <summary>
                {e.action} · {new Date(e.at_millis).toLocaleString()}
              </summary>
              <p>
                {e.from} → {e.to}: {e.note}
              </p>
              <SheetDiffTable
                differences={e.superseded_values}
                oldHeading="Before"
                newHeading="After"
              />
              <pre>{JSON.stringify(e.cleared_decisions, null, 2)}</pre>
            </details>
          ))}
        </>
      )}
    </section>
  );
}
