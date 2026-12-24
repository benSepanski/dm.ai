// The rules-data version flag: a roster badge per status, and the review
// panel showing old vs new values with the explicit resolution actions
// (re-pin / accept / keep-old / resolve-errors). Nothing here computes game
// values — every difference and label arrives from the server's flag.
import { useState, type ReactNode } from 'react';
import type { VersionAction } from './api';
import type { Notices, SheetDiff, VersionStatus } from './engine';

/** Before/after sheet values, rendered verbatim from the server's diff —
 * the one component for every "what changed" table (version review, the
 * level-up gains and deltas). */
export function SheetDiffTable({
  differences,
  oldHeading,
  newHeading,
  markers,
}: {
  differences: SheetDiff[];
  oldHeading: string;
  newHeading: string;
  /** Render-ready pointers keyed by row label: a value an undecided card
   * in this step will set. Such a row shows no new value — only the
   * pointer — and only the first line of its explanation (the rule), so
   * no default the player has not chosen is displayed. */
  markers?: Record<string, string> | undefined;
}) {
  // The explanation column appears whenever the server sent one: each
  // "why" is the sheet entry's own detail line, never computed here.
  const explained = differences.some((d) => d.why !== undefined && d.why !== null);
  return (
    <table className="version-diff">
      <thead>
        <tr>
          <th scope="col">Value</th>
          <th scope="col">{oldHeading}</th>
          <th scope="col">{newHeading}</th>
          {explained && <th scope="col">Why</th>}
        </tr>
      </thead>
      <tbody>
        {differences.map((d, i) => (
          <tr key={i}>
            <th scope="row">
              <span className="diff-section">{d.section}</span> {d.label}
            </th>
            <td className="version-old" data-heading={oldHeading}>{d.old}</td>
            <td className="version-new" data-heading={newHeading}>
              {markers?.[d.label] === undefined ? (
                d.new
              ) : (
                <>
                  <span className="diff-undecided" title="Not decided yet">
                    ?
                  </span>
                  <span className="diff-marker" data-testid={`diff-marker-${d.label}`}>
                    {markers[d.label]}
                  </span>
                </>
              )}
            </td>
            {explained && (
              <td className="diff-why" data-heading="Why">
                {markers?.[d.label] === undefined
                  ? (d.why ?? '')
                  : (d.why ?? '').split('\n')[0]}
              </td>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function NoticeList({ items, children }: { items: string[]; children: ReactNode }) {
  if (items.length === 0) {
    return null;
  }
  return (
    <>
      <ul>
        {items.map((n, i) => (
          <li key={i}>{n}</li>
        ))}
      </ul>
      <p>{children}</p>
    </>
  );
}

/** What a finished build still lacks and what it keeps from older rules,
 * in the server's words, with where to act on it. `leveling` is the
 * level-up itself, where the missed choices are being asked. */
export function KeptNotices({
  notices,
  leveling = false,
}: {
  notices: Notices | undefined;
  leveling?: boolean;
}) {
  const { asked_next = [], reopen = [], kept = [] } = notices ?? {};
  return (
    <>
      {asked_next.length + reopen.length > 0 && (
        <section className="kept-notices" aria-label="Still to choose">
          <h3>Still to choose</h3>
          <NoticeList items={asked_next}>
            {leveling ? (
              <>
                Choose in the <strong>Unfinished from earlier levels</strong> step. You need to
                answer to finish this level.
              </>
            ) : (
              <>
                You&apos;ll be asked at your next level-up, and you&apos;ll need to answer to
                finish that level.
              </>
            )}
          </NoticeList>
          <NoticeList items={reopen}>
            {leveling ? 'You can finish this level first. Then use ' : 'To choose, use '}
            <strong>Edit character</strong> on the sheet and reopen that level.
          </NoticeList>
        </section>
      )}
      {kept.length > 0 && (
        <section className="kept-notices" aria-label="Kept from older rules">
          <h3>Kept from older rules</h3>
          <NoticeList items={kept}>
            Today&apos;s rules wouldn&apos;t allow these picks, but your character keeps them. You
            don&apos;t need to do anything.
          </NoticeList>
        </section>
      )}
    </>
  );
}

/** Small roster badge; renders nothing when the pin is current. */
export function VersionBadge({ status }: { status: VersionStatus }) {
  if (status.status === 'current') {
    return null;
  }
  if (status.status === 'kept_old') {
    return <span className="version-badge version-kept">Old data (kept)</span>;
  }
  if (status.status === 'unknown') {
    return <span className="version-badge version-unknown">Unknown data version</span>;
  }
  const label =
    status.outcome.kind === 'identical'
      ? 'Data updated — re-pin available'
      : status.outcome.kind === 'divergent'
        ? status.outcome.differences.length > 0
          ? 'Review: values changed'
          : 'Review: choices to check'
        : 'Review: replay failed';
  return <span className="version-badge version-review">{label}</span>;
}

/**
 * The flag detail panel. `isDraft` switches the action set: drafts resolve
 * (re-pin or reopen), finalized characters may also keep the old
 * derivation. `onResolve` performs one explicit action; refusals and
 * results surface through the caller.
 */
export function VersionFlagPanel({
  status,
  isDraft,
  busy,
  error,
  onResolve,
}: {
  status: VersionStatus;
  isDraft: boolean;
  busy: boolean;
  error: string | null;
  onResolve: (action: VersionAction) => void;
}) {
  const [confirmingReopen, setConfirmingReopen] = useState(false);
  if (status.status === 'current') {
    return null;
  }

  if (status.status === 'kept_old') {
    return (
      <div className="version-panel" role="status">
        <h2>Old rules data, kept on purpose</h2>
        <p>
          This character stays on its stored sheet from rules data{' '}
          <strong>{status.pinned}</strong> (recorded against {status.evaluated_against}). It will
          be flagged again only when the shipped data changes.
        </p>
      </div>
    );
  }

  if (status.status === 'unknown') {
    return (
      <div className="version-panel version-panel-warn" role="alert">
        <h2>Unknown rules-data version</h2>
        <p>
          This file pins <strong>{status.pinned}</strong>, which this build does not know (it
          ships {status.current}). Replay is impossible; the stored sheet loads read-only.
        </p>
      </div>
    );
  }

  const { pinned, current, outcome } = status;
  return (
    <div className="version-panel version-panel-warn" role="alert">
      <h2>Rules data changed</h2>
      <p>
        Built against <strong>{pinned}</strong>; this app now ships <strong>{current}</strong>.
      </p>

      {outcome.kind === 'identical' && (
        <>
          <p>
            Replaying every decision against the current data produces an identical sheet.
            Re-pinning records that in the file; nothing else changes.
          </p>
          <div className="version-actions">
            <button type="button" className="confirm" disabled={busy} onClick={() => onResolve('repin')}>
              Re-pin to {current}
            </button>
          </div>
        </>
      )}

      {outcome.kind === 'divergent' && (
        <>
          {outcome.differences.length > 0 && (
            <>
              <p>
                Replaying against the current data changes the values below. The stored sheet is
                untouched until you accept; accepting records the old values in the file.
              </p>
              <SheetDiffTable
                differences={outcome.differences}
                oldHeading="Stored (old)"
                newHeading="Current data (new)"
              />
            </>
          )}
          <KeptNotices notices={outcome.notices} />
          <div className="version-actions">
            <button type="button" className="confirm" disabled={busy} onClick={() => onResolve('accept')}>
              {outcome.differences.length > 0 ? 'Accept new values' : 'Move to the current rules'}
            </button>
            {!isDraft && (
              <button type="button" disabled={busy} onClick={() => onResolve('keep-old')}>
                Keep old derivation
              </button>
            )}
          </div>
        </>
      )}

      {outcome.kind === 'replay_error' && (
        <>
          <p>
            The decision log no longer replays against current data — decision{' '}
            <strong>{outcome.failing_decision}</strong> on <strong>{outcome.slot}</strong> fails:{' '}
            {outcome.message}. Accepting is unavailable until this is resolved.
          </p>
          {isDraft ? (
            confirmingReopen ? (
              <>
                <p>Resolving reopens these choices (everything else is kept):</p>
                <ul className="version-reopen-list">
                  {(outcome.would_reopen ?? []).map((c, i) => (
                    <li key={i}>
                      <strong>{c.slot_label}</strong> — was {c.selection_label}
                    </li>
                  ))}
                </ul>
                <div className="version-actions">
                  <button
                    type="button"
                    className="danger"
                    disabled={busy}
                    onClick={() => onResolve('resolve-errors')}
                  >
                    Reopen these choices and re-pin
                  </button>
                  <button type="button" disabled={busy} onClick={() => setConfirmingReopen(false)}>
                    Not now
                  </button>
                </div>
              </>
            ) : (
              <div className="version-actions">
                <button type="button" className="confirm" disabled={busy} onClick={() => setConfirmingReopen(true)}>
                  Resolve…
                </button>
              </div>
            )
          ) : (
            <div className="version-actions">
              <button type="button" disabled={busy} onClick={() => onResolve('keep-old')}>
                Keep old derivation
              </button>
            </div>
          )}
        </>
      )}

      {error !== null && (
        <p className="version-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
