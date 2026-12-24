// One choice slot: options, tentative selection, confirm, and the
// change-with-dependent-clearing flow. Pure presentation — counts, legality,
// and effects all come from the engine.
import { useEffect, useRef, useState } from 'react';
import type {
  ClearPreview,
  Decision,
  MeterView,
  OptionView,
  RolledSet,
  Selection,
  SlotView,
} from './engine';

/**
 * Option lists longer than this get a text filter (spec req 8: full breadth
 * must be scannable at the table). Filtering is in-memory over the
 * render-ready option array — no server calls, no game logic.
 */
export const FILTER_THRESHOLD = 15;

function matchesFilter(option: OptionView, needle: string): boolean {
  return (
    option.label.toLowerCase().includes(needle) ||
    option.summary.toLowerCase().includes(needle)
  );
}

/**
 * The shared filter state for one option list. Lives in the slot editor,
 * which remounts per slot (keyed by slot id), so the query is ephemeral UI
 * state that clears on slot change. Greyed options stay in the results —
 * the filter narrows by text, never by availability.
 */
function useOptionFilter(options: OptionView[]): {
  filterBox: React.ReactNode;
  visible: OptionView[];
} {
  const [query, setQuery] = useState('');
  if (options.length <= FILTER_THRESHOLD) {
    return { filterBox: null, visible: options };
  }
  const needle = query.trim().toLowerCase();
  const visible = needle === '' ? options : options.filter((o) => matchesFilter(o, needle));
  const filterBox = (
    <div className="option-filter">
      <input
        type="search"
        data-testid="option-filter"
        aria-label="Filter options"
        placeholder={`Filter ${options.length} options…`}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
      />
      {needle !== '' && (
        <span className="option-filter-count" role="status">
          {visible.length === 0
            ? 'No options match'
            : `${visible.length} of ${options.length} shown`}
        </span>
      )}
    </div>
  );
  return { filterBox, visible };
}

export type TentativeSelection = Selection | null;

/** Bag picks grouped for the tray: one row per distinct item ("×N"),
 * removing one instance at a time. */
export function groupPicks(
  picked: string[],
): { id: string; count: number; firstIndex: number }[] {
  const groups: { id: string; count: number; firstIndex: number }[] = [];
  picked.forEach((id, index) => {
    const existing = groups.find((g) => g.id === id);
    if (existing) {
      existing.count += 1;
    } else {
      groups.push({ id, count: 1, firstIndex: index });
    }
  });
  return groups;
}

export function SlotCard({
  slot,
  live,
  tentative,
  onTentative,
  onConfirm,
  onRoll,
  rollCooling = false,
  onRequestChange,
  busy,
  ack = null,
  error = null,
}: {
  slot: SlotView;
  /** The previewed twin of this slot (meters/status track tentative picks). */
  live?: SlotView | undefined;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  /** Ask the server to roll this slot's dice (roll slots only). */
  onRoll?: () => void;
  /** The Roll button rests for a moment after a roll answers. */
  rollCooling?: boolean;
  onRequestChange: () => void;
  busy: boolean;
  /** Transient save acknowledgment ("Saved — 1 skill choice left"). */
  ack?: string | null;
  /** A refusal or failure for THIS slot, shown at the card (every confirm
   * outcome is visible where the player is looking, never only in a
   * notice scrolled out of view). */
  error?: string | null;
}) {
  const gauges = (live ?? slot).meters;
  if (slot.status === 'locked') {
    return (
      <section className="slot locked status-locked" data-slot={slot.id}>
        <header>
          <h3>{slot.label}</h3>
        </header>
        <p className="slot-locked-reason">🔒 {slot.locked_reason}</p>
      </section>
    );
  }
  const confirmed = slot.decision ?? null;
  // Partial AND illegal slots stay editable: the editor opens preloaded
  // with the confirmed picks so the fix happens in place, and Confirm
  // amends.
  // A roll slot is always open: its history is the decision, and rolling
  // again or entering more dice appends to it — there is nothing to
  // "change", only more to record.
  const editing =
    slot.kind.kind === 'roll' ||
    confirmed === null ||
    slot.status === 'partial' ||
    slot.status === 'illegal';
  const effectiveTentative =
    tentative ??
    (slot.status === 'partial' || slot.status === 'illegal'
      ? (confirmed?.selection ?? null)
      : null);
  // Status STYLING tracks the live preview, like the meters and the error
  // register do: the red frame lifts the moment the tentative picks are
  // legal again, not only after Confirm. Behavior (which editor opens,
  // what counts as confirmed) stays on the server-confirmed slot.
  const liveStatus = (live ?? slot).status;
  return (
    <section
      className={`slot status-${liveStatus} ${confirmed !== null && !editing ? 'confirmed' : ''}`}
      data-slot={slot.id}
    >
      <header>
        <h3>
          {slot.label}
          {!slot.required && <span className="slot-optional"> (optional)</span>}
          {confirmed?.source === 'suggested' && (
            // Provenance drives the badge: a planner-filled decision says
            // so until the player edits it (re-confirming records the
            // player as the source and the badge flips off).
            <span className="badge-suggested" title="Filled by dm.ai's suggested build — edit to make it yours">
              suggested
            </span>
          )}
          {confirmed?.source === 'random' && (
            <span className="badge-suggested" title="Rolled by the random mint — edit to make it yours">
              random
            </span>
          )}
          {confirmed?.source === 'clone' && (
            <span className="badge-suggested" title="Set when this character was cloned">
              clone
            </span>
          )}
        </h3>
        {confirmed !== null && !editing && (
          <button
            type="button"
            className="slot-change"
            onClick={onRequestChange}
            disabled={busy}
          >
            Change…
          </button>
        )}
        {confirmed !== null && editing && slot.status === 'illegal' && slot.kind.kind !== 'roll' && (
          // A saved choice that no longer fits may have nothing left to
          // pick instead, so it can always simply be taken off.
          <button
            type="button"
            className="slot-change"
            onClick={onRequestChange}
            disabled={busy}
          >
            Remove…
          </button>
        )}
      </header>
      <MetersRow meters={gauges} />
      {ack !== null && (
        <p className="slot-ack" role="status">
          ✓ {ack}
        </p>
      )}
      {error !== null && (
        <p className="slot-error" role="alert">
          ✗ {error}
        </p>
      )}
      {editing ? (
        <SlotEditor
          // Remounting per slot keeps editor-local UI state (the text
          // filter, expanded details) from leaking across slots.
          key={slot.id}
          slot={slot}
          tentative={effectiveTentative}
          onTentative={onTentative}
          onConfirm={onConfirm}
          onRoll={onRoll}
          rollCooling={rollCooling}
          busy={busy}
        />
      ) : (
        <ConfirmedSummary slot={slot} decision={confirmed} />
      )}
    </section>
  );
}

function MetersRow({ meters }: { meters: MeterView[] }) {
  if (meters.length === 0) {
    return null;
  }
  return (
    <p className="meters">
      {meters.map((meter, i) => (
        <span key={i} className={`meter meter-${meter.state}`} data-testid={`meter-${meter.label}`}>
          {meter.label} {meter.current}
          {meter.limit != null ? ` of ${meter.limit}` : ''}
          {meter.state === 'exceeded' ? ' — over the limit' : ''}
          {meter.state === 'short' ? ' — keep picking' : ''}
        </span>
      ))}
    </p>
  );
}

function ConfirmedSummary({ slot, decision }: { slot: SlotView; decision: Decision }) {
  const [expanded, setExpanded] = useState(false);
  const label = (id: string) => slot.options.find((o) => o.id === id)?.label ?? id;
  let text: string;
  let chosenIds: string[] = [];
  switch (decision.selection.kind) {
    case 'option':
      text = label(decision.selection.value);
      chosenIds = [decision.selection.value];
      break;
    case 'options':
      text = decision.selection.value.map(label).join(', ');
      chosenIds = decision.selection.value;
      break;
    case 'text':
      text = decision.selection.value;
      break;
    case 'rolled': {
      // The live set is the one available history entry.
      const live = slot.options.find((o) => o.available);
      text = live?.label ?? `${decision.selection.value.length} set(s) recorded`;
      chosenIds = live !== undefined ? [live.id] : [];
      break;
    }
  }
  // A confirmed choice keeps its details readable — committing to an
  // option must never mean losing the ability to re-read what it does.
  const chosen = chosenIds
    .map((id) => slot.options.find((o) => o.id === id))
    .filter((o): o is OptionView => o !== undefined)
    .filter((o) => o.summary !== '' || o.details.length > 0);
  return (
    <div className="slot-confirmed-body">
      <p className="slot-confirmed-value">{text}</p>
      {chosen.length > 0 && (
        <button
          type="button"
          className="confirmed-details-toggle"
          aria-expanded={expanded}
          onClick={() => setExpanded((e) => !e)}
        >
          {expanded ? 'Hide details ▲' : 'Details ▼'}
        </button>
      )}
      {expanded && (
        <ul className="confirmed-details">
          {chosen.map((option) => (
            <li key={option.id}>
              <span className="confirmed-detail-name">
                {option.label}
                {option.badge != null && (
                  <span className="option-badge">{option.badge}</span>
                )}
              </span>
              {option.summary !== '' && (
                <span className="option-summary">{option.summary}</span>
              )}
              {option.details.map((d, i) => (
                <span key={i} className="option-detail">
                  {d}
                </span>
              ))}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function SlotEditor({
  slot,
  tentative,
  onTentative,
  onConfirm,
  onRoll,
  rollCooling,
  busy,
}: {
  slot: SlotView;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  onRoll?: (() => void) | undefined;
  rollCooling: boolean;
  busy: boolean;
}) {
  switch (slot.kind.kind) {
    case 'single':
      return slot.presentation_hint === 'attribute-boosts' ? (
        <SingleBoostEditor
          slot={slot}
          tentative={tentative}
          onTentative={onTentative}
          onConfirm={onConfirm}
          busy={busy}
        />
      ) : (
        <SingleEditor
          slot={slot}
          tentative={tentative}
          onTentative={onTentative}
          onConfirm={onConfirm}
          busy={busy}
        />
      );
    case 'multi':
      // Attribute boosts render as one picker per boost so a player can
      // (wrongly) put two boosts on the same attribute and watch the
      // checklist flag it — the engine judges, the UI never blocks.
      if (slot.presentation_hint === 'attribute-boosts') {
        return (
          <BoostsEditor
            slot={slot}
            count={slot.kind.count}
            tentative={tentative}
            onTentative={onTentative}
            onConfirm={onConfirm}
            busy={busy}
          />
        );
      }
      // One pick per group, placed by tap from a tray of values (a fixed
      // pool) or stepped through a cost table (a budget); the group string
      // is the row label, one option id per group either way.
      if (slot.presentation_hint === 'assign-pool') {
        return (
          <PoolEditor
            slot={slot}
            tentative={tentative}
            onTentative={onTentative}
            onConfirm={onConfirm}
            busy={busy}
          />
        );
      }
      if (slot.presentation_hint === 'assign-budget') {
        return (
          <BudgetEditor
            slot={slot}
            tentative={tentative}
            onTentative={onTentative}
            onConfirm={onConfirm}
            busy={busy}
          />
        );
      }
      return (
        <MultiEditor
          slot={slot}
          count={slot.kind.count}
          tentative={tentative}
          onTentative={onTentative}
          onConfirm={onConfirm}
          busy={busy}
        />
      );
    case 'list':
      return (
        <ListEditor
          slot={slot}
          tentative={tentative}
          onTentative={onTentative}
          onConfirm={onConfirm}
          busy={busy}
        />
      );
    case 'text':
      return (
        <TextEditor
          slotId={slot.id}
          multiline={slot.kind.multiline}
          tentative={tentative}
          onTentative={onTentative}
          onConfirm={onConfirm}
          busy={busy}
        />
      );
    case 'roll':
      return (
        <RollEditor
          slot={slot}
          sides={slot.kind.sides}
          dice={slot.kind.dice}
          groups={slot.kind.groups}
          tentative={tentative}
          onTentative={onTentative}
          onConfirm={onConfirm}
          onRoll={onRoll}
          rollCooling={rollCooling}
          busy={busy}
        />
      );
  }
}

/** The one confirm footer: when the button is disabled for a reason the
 * player controls, that reason renders right next to it — a disabled
 * control with no visible explanation is a banned state (layout sweep). */
function ConfirmButton({
  slotId,
  label,
  disabledReason,
  busy,
  onClick,
}: {
  slotId: string;
  label: string;
  disabledReason: string | null;
  busy: boolean;
  onClick: () => void;
}) {
  const hintId = `confirm-hint-${slotId}`;
  return (
    <footer className="slot-actions">
      {disabledReason !== null && (
        <p className="confirm-hint" id={hintId}>
          {disabledReason}
        </p>
      )}
      <button
        type="button"
        className="confirm"
        disabled={disabledReason !== null || busy}
        data-busy={busy || undefined}
        aria-describedby={disabledReason !== null ? hintId : undefined}
        onClick={onClick}
      >
        Confirm {label}
      </button>
    </footer>
  );
}

/** Interleave group headings into a visible option list. Headings render
 * only when the full catalog spans more than one labeled group, and they
 * ride with the rows, so a filtered list stays labeled. */
export function groupedRows(
  all: OptionView[],
  visible: OptionView[],
): (OptionView | string)[] {
  const distinct = new Set(
    all.map((o) => o.group).filter((g): g is string => g != null),
  );
  if (distinct.size < 2) {
    return visible;
  }
  const rows: (OptionView | string)[] = [];
  let current: string | null = null;
  for (const option of visible) {
    if (option.group != null && option.group !== current) {
      rows.push(option.group);
    }
    current = option.group ?? current;
    rows.push(option);
  }
  return rows;
}

function OptionRows({
  slot,
  visible,
  control,
  selected,
}: {
  slot: SlotView;
  visible: OptionView[];
  control: (option: OptionView) => React.ReactNode;
  selected: (option: OptionView) => boolean;
}) {
  return (
    <>
      {groupedRows(slot.options, visible).map((row) =>
        typeof row === 'string' ? (
          <li key={`heading-${row}`} className="option-group-heading">
            {row}
          </li>
        ) : (
          <OptionRow
            key={row.id}
            option={row}
            selected={selected(row)}
            control={control(row)}
          />
        ),
      )}
    </>
  );
}

function OptionRow({
  option,
  selected,
  control,
}: {
  option: OptionView;
  selected: boolean;
  control: React.ReactNode;
}) {
  const [expanded, setExpanded] = useState(false);
  return (
    <li className={`option ${selected ? 'selected' : ''} ${option.available ? '' : 'unavailable'}`}>
      <label>
        {control}
        <span className="option-body">
          <span className="option-label">
            {option.label}
            {option.badge != null && (
              <span className="option-badge">{option.badge}</span>
            )}
          </span>
          {option.summary !== '' && <span className="option-summary">{option.summary}</span>}
          {!option.available && option.unavailable_reason != null && (
            <span className="option-unavailable">{option.unavailable_reason}</span>
          )}
          {expanded &&
            option.details.map((d, i) => (
              <span key={i} className="option-detail">
                {d}
              </span>
            ))}
        </span>
      </label>
      {option.details.length > 0 && (
        <button
          type="button"
          className="option-toggle"
          onClick={() => setExpanded((e) => !e)}
          aria-label={expanded ? 'hide details' : 'show details'}
        >
          {expanded ? '▲' : '▼'}
        </button>
      )}
    </li>
  );
}

function SingleEditor({
  slot,
  tentative,
  onTentative,
  onConfirm,
  busy,
}: {
  slot: SlotView;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  busy: boolean;
}) {
  const picked = tentative?.kind === 'option' ? tentative.value : null;
  const { filterBox, visible } = useOptionFilter(slot.options);
  return (
    <div>
      {filterBox}
      <ul className="option-list">
        <OptionRows
          slot={slot}
          visible={visible}
          selected={(option) => picked === option.id}
          control={(option) => (
            <input
              type="radio"
              name={slot.id}
              checked={picked === option.id}
              disabled={!option.available || busy}
              onChange={() => onTentative({ kind: 'option', value: option.id })}
            />
          )}
        />
      </ul>
      <ConfirmButton
        slotId={slot.id}
        label={slot.label.toLowerCase()}
        disabledReason={picked === null ? 'Pick one to continue.' : null}
        busy={busy}
        onClick={() => picked !== null && onConfirm({ kind: 'option', value: picked })}
      />
    </div>
  );
}

function MultiEditor({
  slot,
  count,
  tentative,
  onTentative,
  onConfirm,
  busy,
}: {
  slot: SlotView;
  count: number;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  busy: boolean;
}) {
  const picked = tentative?.kind === 'options' ? tentative.value : [];
  const remaining = count - picked.length;
  const toggle = (id: string) => {
    const next = picked.includes(id) ? picked.filter((p) => p !== id) : [...picked, id];
    onTentative({ kind: 'options', value: next });
  };
  const { filterBox, visible } = useOptionFilter(slot.options);
  return (
    <div>
      <p className="multi-counter" id={`counter-${slot.id}`} data-testid={`counter-${slot.id}`}>
        {remaining > 0
          ? `${remaining} of ${count} choice${count === 1 ? '' : 's'} left`
          : remaining === 0
            ? 'All choices made'
            : `${-remaining} too many selected`}
      </p>
      {filterBox}
      <ul className="option-list">
        <OptionRows
          slot={slot}
          visible={visible}
          selected={(option) => picked.includes(option.id)}
          control={(option) => (
            <input
              type="checkbox"
              checked={picked.includes(option.id)}
              disabled={(!option.available && !picked.includes(option.id)) || busy}
              onChange={() => toggle(option.id)}
            />
          )}
        />
      </ul>
      <ConfirmButton
        slotId={slot.id}
        label={slot.label.toLowerCase()}
        disabledReason={picked.length === 0 ? 'Pick at least one to save.' : null}
        busy={busy}
        onClick={() => onConfirm({ kind: 'options', value: picked })}
      />
    </div>
  );
}



function SingleBoostEditor({
  slot,
  tentative,
  onTentative,
  onConfirm,
  busy,
}: {
  slot: SlotView;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  busy: boolean;
}) {
  const picked = tentative?.kind === 'option' ? tentative.value : '';
  return (
    <div>
      <div className="select-rows">
        <label className="select-row">
          <span>Pick</span>
          <select
            value={picked}
            disabled={busy}
            onChange={(e) =>
              onTentative(
                e.target.value === '' ? null : { kind: 'option', value: e.target.value },
              )
            }
          >
            <option value="">— choose —</option>
            <SelectOptions options={slot.options} />
          </select>
        </label>
      </div>
      <ConfirmButton
        slotId={slot.id}
        label={slot.label.toLowerCase()}
        disabledReason={picked === '' ? 'Pick one to continue.' : null}
        busy={busy}
        onClick={() => picked !== '' && onConfirm({ kind: 'option', value: picked })}
      />
    </div>
  );
}

function BoostsEditor({
  slot,
  count,
  tentative,
  onTentative,
  onConfirm,
  busy,
}: {
  slot: SlotView;
  count: number;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  busy: boolean;
}) {
  const picked = tentative?.kind === 'options' ? tentative.value : [];
  const rows = Array.from({ length: count }, (_, i) => picked[i] ?? '');
  const setRow = (index: number, value: string) => {
    const next = [...rows];
    next[index] = value;
    onTentative({ kind: 'options', value: next.filter((v) => v !== '') });
  };
  const remaining = count - picked.length;
  return (
    <div>
      <p className="multi-counter" id={`counter-${slot.id}`} data-testid={`counter-${slot.id}`}>
        {remaining > 0 ? `${remaining} of ${count} left` : 'All choices made'}
      </p>
      <div className="select-rows">
        {rows.map((value, index) => (
          <label key={index} className="select-row">
            <span>Pick {count > 1 ? index + 1 : ''}</span>
            <select
              value={value}
              disabled={busy}
              onChange={(e) => setRow(index, e.target.value)}
            >
              <option value="">— choose —</option>
              <SelectOptions options={slot.options} />
            </select>
          </label>
        ))}
      </div>
      <ConfirmButton
        slotId={slot.id}
        label={slot.label.toLowerCase()}
        disabledReason={picked.length === 0 ? 'Pick at least one to save.' : null}
        busy={busy}
        onClick={() => onConfirm({ kind: 'options', value: picked })}
      />
    </div>
  );
}

/** The option rows of a select: an unavailable option stays visible but
 * disabled, and says why (in its text and its tooltip) — a greyed control
 * with no reason is a banned state. */
function SelectOptions({ options }: { options: OptionView[] }) {
  return (
    <>
      {options.map((option) => (
        <option
          key={option.id}
          value={option.id}
          disabled={!option.available}
          title={option.available ? undefined : (option.unavailable_reason ?? 'unavailable')}
        >
          {option.label}
          {option.available ? '' : ` (${option.unavailable_reason ?? 'unavailable'})`}
        </option>
      ))}
    </>
  );
}

/** The distinct groups of a catalog in first-appearance order, each with
 * its options. Grouping is the render-ready `group` string and nothing
 * else — never an id prefix. Options with no group share one unlabeled
 * remainder. */
export function optionGroups(
  options: OptionView[],
): { group: string; options: OptionView[] }[] {
  const groups: { group: string; options: OptionView[] }[] = [];
  for (const option of options) {
    const key = option.group ?? '';
    const existing = groups.find((g) => g.group === key);
    if (existing) {
      existing.options.push(option);
    } else {
      groups.push({ group: key, options: [option] });
    }
  }
  return groups;
}

/**
 * Tap-to-place assignment (hint `assign-pool`): the values to place are
 * the first group's options, one chip per offered listing (a value rolled
 * twice is two chips); every group is a row. Tap a chip, then a row, to
 * place it; tap a placed value to return it to the tray; tap a row while
 * holding a chip to swap. Chips and rows match by position — the k-th
 * option of every group is the same value — so the editor reads no id and
 * adds nothing up. Legality (each value once, budgets) stays the engine's
 * verdict through the meters and the checklist.
 */
function PoolEditor({
  slot,
  tentative,
  onTentative,
  onConfirm,
  busy,
}: {
  slot: SlotView;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  busy: boolean;
}) {
  const [held, setHeld] = useState<number | null>(null);
  const picked = tentative?.kind === 'options' ? tentative.value : [];
  const groups = optionGroups(slot.options);
  const chips = groups[0]?.options ?? [];
  const placements = groups.map((g) => g.options.findIndex((o) => picked.includes(o.id)));
  const used = new Set(placements.filter((i) => i >= 0));
  const emit = (next: number[]) => {
    const ids = groups.flatMap((g, gi) => {
      const index = next[gi] ?? -1;
      const option = index >= 0 ? g.options[index] : undefined;
      return option === undefined ? [] : [option.id];
    });
    onTentative(ids.length === 0 ? null : { kind: 'options', value: ids });
  };
  const tapRow = (gi: number) => {
    const next = [...placements];
    if (held !== null) {
      next[gi] = held;
      setHeld(null);
      emit(next);
    } else if ((next[gi] ?? -1) >= 0) {
      next[gi] = -1;
      emit(next);
    }
  };
  const remaining = placements.filter((i) => i < 0).length;
  return (
    <div className="pool-editor">
      <p className="multi-counter" id={`counter-${slot.id}`} data-testid={`counter-${slot.id}`}>
        {remaining > 0 ? `${remaining} of ${groups.length} left` : 'All choices made'}
      </p>
      <div className="pool-tray" role="group" aria-label="values to place">
        {chips.length === 0 ? (
          <span className="pool-empty">Nothing to place yet.</span>
        ) : (
          chips.map((chip, k) => (
            <button
              type="button"
              key={chip.id}
              className={`pool-chip ${used.has(k) ? 'pool-used' : ''} ${held === k ? 'pool-held' : ''}`}
              disabled={busy || used.has(k)}
              aria-pressed={held === k}
              title={used.has(k) ? 'placed — tap its row to take it back' : 'tap, then tap a row'}
              onClick={() => setHeld(held === k ? null : k)}
            >
              {chip.label}
              {chip.badge != null && <span className="option-badge">{chip.badge}</span>}
            </button>
          ))
        )}
      </div>
      <p className="pool-hint">
        {held !== null
          ? 'Now tap a row to place it.'
          : remaining > 0
            ? 'Tap a value, then the row it goes to. Tap a placed value to take it back.'
            : 'Every row is filled. Tap a placed value to take it back.'}
      </p>
      <div className="pool-rows">
        {groups.map((g, gi) => {
          const index = placements[gi] ?? -1;
          const placed = index >= 0 ? g.options[index] : undefined;
          return (
            <button
              type="button"
              key={g.group}
              className={`pool-row ${placed !== undefined ? 'pool-filled' : ''} ${held !== null ? 'pool-target' : ''}`}
              data-testid={`pool-row-${g.group}`}
              disabled={busy}
              onClick={() => tapRow(gi)}
              aria-label={`${g.group === '' ? 'Other' : g.group}: ${placed?.label ?? 'empty'}`}
            >
              <span className="pool-row-label">{g.group === '' ? 'Other' : g.group}</span>
              <span className="pool-row-value">
                {placed?.label ?? (held !== null ? 'place here' : '—')}
              </span>
            </button>
          );
        })}
      </div>
      <ConfirmButton
        slotId={slot.id}
        label={slot.label.toLowerCase()}
        disabledReason={remaining > 0 ? `Place a value on every row (${remaining} left).` : null}
        busy={busy}
        onClick={() => onConfirm({ kind: 'options', value: picked })}
      />
    </div>
  );
}

/**
 * Budget assignment (hint `assign-budget`): every group is a row with a
 * stepper over that group's options in the order the engine lists them,
 * showing the current option's render-ready cost beside it; the always-on
 * budget meter above the card shows what is left. The editor never adds
 * costs up — a spend over the budget is the engine's verdict.
 */
function BudgetEditor({
  slot,
  tentative,
  onTentative,
  onConfirm,
  busy,
}: {
  slot: SlotView;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  busy: boolean;
}) {
  const picked = tentative?.kind === 'options' ? tentative.value : [];
  const groups = optionGroups(slot.options);
  const placements = groups.map((g) => g.options.findIndex((o) => picked.includes(o.id)));
  const emit = (next: number[]) => {
    const ids = groups.flatMap((g, gi) => {
      const index = next[gi] ?? -1;
      const option = index >= 0 ? g.options[index] : undefined;
      return option === undefined ? [] : [option.id];
    });
    onTentative(ids.length === 0 ? null : { kind: 'options', value: ids });
  };
  const step = (gi: number, delta: number) => {
    const group = groups[gi];
    if (group === undefined) {
      return;
    }
    const current = placements[gi] ?? -1;
    const last = group.options.length - 1;
    const next = [...placements];
    if (current < 0) {
      next[gi] = delta > 0 ? 0 : -1;
    } else {
      next[gi] = Math.min(last, Math.max(0, current + delta));
    }
    emit(next);
  };
  const remaining = placements.filter((i) => i < 0).length;
  return (
    <div className="budget-editor">
      <p className="multi-counter" id={`counter-${slot.id}`} data-testid={`counter-${slot.id}`}>
        {remaining > 0 ? `${remaining} of ${groups.length} left` : 'All choices made'}
      </p>
      <div className="budget-rows">
        {groups.map((g, gi) => {
          const index = placements[gi] ?? -1;
          const current = index >= 0 ? g.options[index] : undefined;
          const label = g.group === '' ? 'Other' : g.group;
          return (
            <div className="budget-row" key={g.group} data-testid={`budget-row-${g.group}`}>
              <span className="budget-row-label">{label}</span>
              <button
                type="button"
                className="budget-step"
                aria-label={`${label} lower`}
                disabled={busy || index <= 0}
                onClick={() => step(gi, -1)}
              >
                −
              </button>
              <span className="budget-row-value" data-testid={`budget-value-${g.group}`}>
                {current?.label ?? '—'}
              </span>
              <button
                type="button"
                className="budget-step"
                aria-label={`${label} higher`}
                disabled={busy || index >= g.options.length - 1}
                onClick={() => step(gi, 1)}
              >
                +
              </button>
              <span className="budget-row-cost">
                {current?.summary ?? (index < 0 ? 'tap + to start' : '')}
              </span>
            </div>
          );
        })}
      </div>
      <ConfirmButton
        slotId={slot.id}
        label={slot.label.toLowerCase()}
        disabledReason={remaining > 0 ? `Set every row to save (${remaining} left).` : null}
        busy={busy}
        onClick={() => onConfirm({ kind: 'options', value: picked })}
      />
    </div>
  );
}

/**
 * Category headers for the shopping list. The data arrives categorized —
 * every equipment option ID is namespaced by its category — so grouping is
 * pure presentation over the render-ready array.
 */
const SHOP_GROUPS: readonly { prefix: string; label: string }[] = [
  { prefix: 'weapon.', label: 'Weapons' },
  { prefix: 'armor.', label: 'Armor' },
  { prefix: 'shield.', label: 'Shields' },
  { prefix: 'gear.', label: 'Adventuring gear' },
];

function groupShopOptions(
  options: OptionView[],
): { label: string; options: OptionView[] }[] {
  const groups = SHOP_GROUPS.map((g) => ({ label: g.label, options: [] as OptionView[] }));
  const other: OptionView[] = [];
  for (const option of options) {
    const index = SHOP_GROUPS.findIndex((g) => option.id.startsWith(g.prefix));
    if (index >= 0) {
      groups[index]?.options.push(option);
    } else {
      other.push(option);
    }
  }
  if (other.length > 0) {
    groups.push({ label: 'Other items', options: other });
  }
  return groups.filter((g) => g.options.length > 0);
}

function ListEditor({
  slot,
  tentative,
  onTentative,
  onConfirm,
  busy,
}: {
  slot: SlotView;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  busy: boolean;
}) {
  const picked = tentative?.kind === 'options' ? tentative.value : [];
  const add = (id: string) => onTentative({ kind: 'options', value: [...picked, id] });
  const removeAt = (index: number) =>
    onTentative({ kind: 'options', value: picked.filter((_, i) => i !== index) });
  // The filter spans every category group; empty groups drop their headers.
  const { filterBox, visible } = useOptionFilter(slot.options);
  const grouped =
    slot.presentation_hint === 'shopping-list'
      ? groupShopOptions(visible)
      : [{ label: '', options: visible }];
  const addRow = (option: OptionView) => (
    <OptionRow
      key={option.id}
      option={option}
      selected={false}
      control={
        <button
          type="button"
          className="option-add"
          onClick={() => add(option.id)}
          disabled={busy}
        >
          Add
        </button>
      }
    />
  );
  return (
    <div>
      {picked.length > 0 && (
        <ul className="shopping-list">
          {groupPicks(picked).map(({ id, count, firstIndex }) => {
            const option = slot.options.find((o) => o.id === id);
            return (
              <li key={id}>
                <span className="shopping-item-body">
                  <span className="shopping-item-label">
                    {option?.label ?? id}
                    {count > 1 && <span className="shopping-item-count"> ×{count}</span>}
                  </span>
                  {option && option.summary !== '' && (
                    // Per-item cost (price · Bulk) so an over-budget basket
                    // can be trimmed by removing the right items.
                    <span className="shopping-item-cost" data-testid="item-cost">
                      {option.summary}
                    </span>
                  )}
                </span>
                <button
                  type="button"
                  className="shopping-item-remove"
                  onClick={() => removeAt(firstIndex)}
                  disabled={busy}
                >
                  remove
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {filterBox}
      {grouped.map((group) => (
        <div key={group.label} className="option-group">
          {group.label !== '' && (
            <h4 className="option-group-heading">{group.label}</h4>
          )}
          <ul className="option-list">{group.options.map(addRow)}</ul>
        </div>
      ))}
      <footer className="slot-actions">
        <button
          type="button"
          className="confirm"
          disabled={busy}
          onClick={() => onConfirm({ kind: 'options', value: picked })}
        >
          Confirm {slot.label.toLowerCase()}
        </button>
      </footer>
    </div>
  );
}

function TextEditor({
  slotId,
  multiline,
  tentative,
  onTentative,
  onConfirm,
  busy,
}: {
  slotId: string;
  multiline: boolean;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  busy: boolean;
}) {
  const value = tentative?.kind === 'text' ? tentative.value : '';
  return (
    <div>
      {multiline ? (
        <textarea
          value={value}
          rows={4}
          onChange={(e) => onTentative({ kind: 'text', value: e.target.value })}
          disabled={busy}
        />
      ) : (
        <input
          type="text"
          value={value}
          onChange={(e) => onTentative({ kind: 'text', value: e.target.value })}
          disabled={busy}
        />
      )}
      <ConfirmButton
        slotId={slotId}
        label=""
        disabledReason={value.trim() === '' ? 'Type something to save.' : null}
        busy={busy}
        onClick={() => onConfirm({ kind: 'text', value })}
      />
    </div>
  );
}

/**
 * Recorded dice: the slot's history (one render-ready entry per set,
 * from the engine — totals, faces, tag, which is live), a button that asks
 * the server to roll, and a grid to enter physical dice by hand. The grid
 * is sized from the slot's kind; every number the card shows arrives as
 * text. The UI adds nothing up.
 */
function RollEditor({
  slot,
  sides,
  dice,
  groups,
  tentative,
  onTentative,
  onConfirm,
  onRoll,
  rollCooling,
  busy,
}: {
  slot: SlotView;
  sides: number;
  dice: number;
  groups: number;
  tentative: TentativeSelection;
  onTentative: (selection: TentativeSelection) => void;
  onConfirm: (selection: Selection) => void;
  onRoll?: (() => void) | undefined;
  rollCooling: boolean;
  busy: boolean;
}) {
  const [entering, setEntering] = useState(false);
  // Every set stays visible in a scrolling list; the live (last) set is
  // scrolled into view whenever the history grows.
  const liveRef = useRef<HTMLLIElement | null>(null);
  useEffect(() => {
    const live = liveRef.current;
    if (live !== null && typeof live.scrollIntoView === 'function') {
      live.scrollIntoView({ block: 'nearest' });
    }
  }, [slot.options.length]);
  const [faces, setFaces] = useState<string[][]>(() =>
    Array.from({ length: groups }, () => Array.from({ length: dice }, () => '')),
  );
  const history = slot.options;

  const parsed: number[][] = faces.map((g) =>
    g.map((f) => (f.trim() === '' ? Number.NaN : Number(f))),
  );
  const complete = parsed.every((g) => g.every((f) => Number.isInteger(f)));
  // A typed value that is a number but not a whole one (3.5) is neither
  // missing nor off the die: say what a face is.
  const fractional = parsed.some((g) => g.some((f) => Number.isFinite(f) && !Number.isInteger(f)));
  const onDie = parsed.every((g) => g.every((f) => !Number.isInteger(f) || (f >= 1 && f <= sides)));
  const entered: RolledSet | null =
    complete && onDie ? { groups: parsed, origin: 'entered' } : null;

  const setFace = (g: number, d: number, value: string) => {
    const next = faces.map((row) => [...row]);
    const row = next[g];
    if (row === undefined) {
      return;
    }
    row[d] = value;
    setFaces(next);
    const nextParsed = next.map((row) => row.map((f) => (f.trim() === '' ? Number.NaN : Number(f))));
    const ok =
      nextParsed.every((row) => row.every((f) => Number.isInteger(f) && f >= 1 && f <= sides));
    onTentative(ok ? { kind: 'rolled', value: [{ groups: nextParsed, origin: 'entered' }] } : null);
  };

  const disabledReason = fractional
    ? `Faces are whole numbers from 1 to ${sides}.`
    : !complete
    ? groups === 1 && dice === 1
      ? "Enter the die's face."
      : groups === 1
        ? `Enter all ${dice} dice.`
        : `Enter every die (${groups} sets of ${dice}).`
    : !onDie
      ? `Every face must be from 1 to ${sides}.`
      : null;

  return (
    <div className="roll-editor">
      {history.length === 0 ? (
        <p className="roll-empty">Nothing rolled yet.</p>
      ) : (
        <div className="roll-history" data-testid={`roll-history-${slot.id}`}>
          <p className="roll-count" data-testid={`roll-count-${slot.id}`}>
            {history.length === 1
              ? '1 set recorded.'
              : `${history.length} sets recorded — every one stays in your record; the last is live.`}
          </p>
          <ol className="roll-sets">
            {history.map((set) => (
              <li
                key={set.id}
                ref={set.available ? liveRef : null}
                className={`roll-set ${set.available ? 'roll-live' : 'roll-superseded'}`}
                data-testid="roll-set"
                data-live={set.available || undefined}
              >
                <span className="roll-totals">{set.label}</span>
                {set.badge != null && <span className="option-badge">{set.badge}</span>}
                <span className="roll-summary">{set.summary}</span>
                {set.details.length > 0 && (
                  <ul className="roll-faces">
                    {set.details.map((d, i) => (
                      <li key={i}>{d}</li>
                    ))}
                  </ul>
                )}
              </li>
            ))}
          </ol>
        </div>
      )}
      <div className="roll-actions">
        <button
          type="button"
          className="roll-button"
          disabled={busy || rollCooling || onRoll === undefined}
          data-busy={busy || undefined}
          onClick={onRoll}
          title={history.length === 0 ? 'The app rolls for you' : 'Roll again — every earlier set stays in your record'}
        >
          {history.length === 0 ? 'Roll' : 'Roll again'}
        </button>
        <button
          type="button"
          className="roll-enter-toggle"
          aria-expanded={entering}
          disabled={busy}
          onClick={() => setEntering((e) => !e)}
        >
          {entering ? 'Hide dice entry' : 'Enter dice'}
        </button>
      </div>
      {entering && (
        <div className="roll-grid" data-testid={`roll-grid-${slot.id}`}>
          <p className="roll-grid-intro">
            {groups === 1 && dice === 1
              ? `Type the face you rolled (1 to ${sides}).`
              : groups === 1
                ? `Type the faces you rolled: ${dice} dice, each face 1 to ${sides}.`
                : `Type the faces you rolled: ${groups} sets of ${dice} dice, each face 1 to ${sides}.`}
          </p>
          {faces.map((row, g) => (
            <div className="roll-grid-row" key={g}>
              {groups > 1 && <span className="roll-grid-label">Set {g + 1}</span>}
              {row.map((value, d) => (
                <input
                  key={d}
                  type="number"
                  inputMode="numeric"
                  min={1}
                  max={sides}
                  aria-label={`Set ${g + 1} die ${d + 1}`}
                  value={value}
                  disabled={busy}
                  onChange={(e) => setFace(g, d, e.target.value)}
                />
              ))}
            </div>
          ))}
          <ConfirmButton
            slotId={slot.id}
            label="entered dice"
            disabledReason={disabledReason}
            busy={busy}
            onClick={() => {
              if (entered !== null) {
                onConfirm({ kind: 'rolled', value: [entered] });
                setFaces(
                  Array.from({ length: groups }, () => Array.from({ length: dice }, () => '')),
                );
                onTentative(null);
              }
            }}
          />
        </div>
      )}
      {tentative?.kind === 'rolled' && !entering && (
        <p className="roll-pending">Dice entered but not yet confirmed.</p>
      )}
    </div>
  );
}

/// The change-confirmation dialog: lists exactly what will be cleared.
export function ClearConfirmDialog({
  preview,
  slotLabel,
  onConfirm,
  onCancel,
  title,
  intro,
  confirmLabel,
}: {
  preview: ClearPreview;
  slotLabel: string;
  onConfirm: () => void;
  onCancel: () => void;
  /** Copy overrides for a caller discarding a whole set of choices
   * (the level-up abandon) rather than changing one slot. */
  title?: string;
  intro?: string;
  confirmLabel?: string;
}) {
  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true">
      <div className="modal">
        <h3>{title ?? `Change ${slotLabel}?`}</h3>
        <p>{intro ?? 'This clears the following confirmed choices:'}</p>
        <ul className="clear-list">
          {preview.cleared.map((cleared, i) => (
            <li key={i}>
              <strong>{cleared.slot_label}</strong>: {cleared.selection_label}
            </li>
          ))}
        </ul>
        <footer className="modal-actions">
          <button type="button" onClick={onCancel}>
            Keep everything
          </button>
          <button type="button" className="danger" onClick={onConfirm}>
            {confirmLabel ?? 'Clear and change'}
          </button>
        </footer>
      </div>
    </div>
  );
}
