// Read-only render of the presentation contract. Knows nothing about games:
// sections, labeled values, optional detail lines.
import { useState } from 'react';
import type { SheetAdjustment, SheetView } from './engine';

/** The engine's own section for DM abilities. Its text is what the player
 * needs at the table, so it starts unfolded. */
export const ABILITY_SECTION = 'DM abilities';
/** Where the engine places marks on the header's summary lines. */
const IDENTITY = 'Identity';

export function Sheet({
  sheet,
  compact,
  undecided,
}: {
  sheet: SheetView;
  compact?: boolean;
  /** Entry labels a card the player has not decided yet will set: those
   * values render as "?" with the pointer as their title, so no default
   * the player has not chosen is displayed anywhere on the screen. */
  undecided?: Record<string, string> | undefined;
}) {
  const adjustments = sheet.adjustments ?? [];
  return (
    <div className={`sheet ${compact === true ? 'sheet-compact' : ''}`} data-testid="sheet">
      <header className="sheet-header">
        <h2>{sheet.name !== '' ? sheet.name : 'Unnamed adventurer'}</h2>
        {sheet.summary.map((line, i) => (
          <p key={i} className="sheet-summary">
            {line}
          </p>
        ))}
        <Adjustments adjustments={adjustments.filter((a) => a.section === IDENTITY)} />
      </header>
      {sheet.sections.map((section) => (
        <section
          key={section.title}
          className={`sheet-section ${section.title === ABILITY_SECTION ? 'sheet-abilities' : ''}`}
        >
          <h3>{section.title}</h3>
          <dl>
            {section.entries.map((entry, i) => (
              <SheetEntryRow
                key={`${entry.label}-${i}`}
                label={entry.label}
                value={entry.value}
                detail={entry.detail ?? null}
                adjustments={adjustments.filter(
                  (a) => a.section === section.title && a.label === entry.label,
                )}
                startOpen={section.title === ABILITY_SECTION}
                compact={compact === true}
                pointer={undecided?.[entry.label] ?? null}
              />
            ))}
          </dl>
        </section>
      ))}
    </div>
  );
}

function SheetEntryRow({
  label,
  value,
  detail,
  adjustments,
  startOpen,
  compact,
  pointer,
}: {
  label: string;
  value: string;
  detail: string | null;
  adjustments: SheetAdjustment[];
  startOpen: boolean;
  compact: boolean;
  /** Set when a card the player has not decided yet will set this value. */
  pointer: string | null;
}) {
  const [open, setOpen] = useState(startOpen);
  const changed = adjustments.filter((a) => !a.situational);
  const hasBreakdown = detail !== null || changed.length > 0;
  return (
    <div className="sheet-entry">
      <dt>
        {label}
        {!compact && hasBreakdown && (
          <button
            type="button"
            className="sheet-detail-toggle"
            onClick={() => setOpen((o) => !o)}
            aria-label={`breakdown for ${label}`}
          >
            {open ? '−' : '+'}
          </button>
        )}
      </dt>
      <dd>
        {pointer === null ? (
          <span className="sheet-value">{value}</span>
        ) : (
          <span className="sheet-value sheet-undecided" title={pointer}>
            ?
          </span>
        )}
        {changed.length > 0 && (
          <span
            className="sheet-dm-mark"
            title={changed.map((a) => `${a.text} (${a.ability})`).join('\n')}
          >
            DM
          </span>
        )}
        {open && !compact && detail !== null && <span className="sheet-detail">{detail}</span>}
        {open && !compact && <Adjustments adjustments={changed} />}
        <Adjustments adjustments={adjustments.filter((a) => a.situational)} />
      </dd>
    </div>
  );
}

/** What DM abilities did to a value, or would do in a situation. */
function Adjustments({ adjustments }: { adjustments: SheetAdjustment[] }) {
  return (
    <>
      {adjustments.map((a, i) => (
        <span key={i} className={a.situational ? 'sheet-situation' : 'sheet-adjustment'}>
          {a.situational ? '' : 'DM: '}
          {a.text} ({a.ability})
        </span>
      ))}
    </>
  );
}
