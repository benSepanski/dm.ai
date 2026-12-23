// The DM menu: the one place to give a finished character something beyond
// the rules, change it, or take it back. The DM and the player agree at the
// table; this page only records the result. Every number shown here comes
// from the engine or the server.
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ApiFailure, fetchAbilities, mutateAbility } from './api';
import type {
  AbilityAction,
  AbilityGrant,
  AbilityInput,
  AbilityMenuView,
  AbilityModifier,
  AbilityRequest,
  AbilityTarget,
  DmAbility,
  GrantOption,
  SheetDiff,
} from './engine';
import { abilityPreview, initEngine } from './engine';
import { newDecisionId, signed } from './log';
import { ABILITY_SECTION } from './Sheet';
import { SheetDiffTable } from './VersionFlag';

// The server enforces these; the form only explains them early.
const NAME_MAX = 120;
const REASON_MAX = 1_000;
const TEXT_MAX = 10_000;
const AMOUNT_MAX = 999;
/** How many grant matches to list before asking for a narrower search. */
const MATCHES_SHOWN = 25;

type ModifierRow = {
  key: string;
  target: string;
  amount: string;
  situational: boolean;
  situation: string;
};
type Form = {
  /** Set when editing or removing. */
  id: string | null;
  removing: boolean;
  name: string;
  reason: string;
  text: string;
  modifiers: ModifierRow[];
  grants: string[];
  changeReason: string;
};
const EMPTY: Form = {
  id: null,
  removing: false,
  name: '',
  reason: '',
  text: '',
  modifiers: [],
  grants: [],
  changeReason: '',
};

function message(e: unknown): string {
  return String(e instanceof Error ? e.message : e);
}

function required(label: string, value: string, max: number): string | null {
  return value.trim() === '' ? `${label} is required` : limited(label, value, max);
}
function limited(label: string, value: string, max: number): string | null {
  const over = [...value.trim()].length - max;
  return over > 0 ? `${label} is ${over} characters too long` : null;
}
function amountOf(typed: string): number | null {
  const plain = typed.trim().replace('−', '-');
  if (!/^[+-]?\d{1,3}$/.test(plain)) {
    return null;
  }
  const amount = Number(plain);
  return amount === 0 ? null : amount;
}

/** Every reason the form cannot be saved yet, by field. */
export function problemsOf(form: Form): Record<string, string> {
  const out: Record<string, string> = {};
  const add = (field: string, problem: string | null) => {
    if (problem !== null) {
      out[field] = problem;
    }
  };
  if (!form.removing) {
    add('name', required('Name', form.name, NAME_MAX));
    add('reason', required('Reason', form.reason, REASON_MAX));
    add('text', limited('Rules text', form.text, TEXT_MAX));
    form.modifiers.forEach((m, i) => {
      const which = `Modifier ${i + 1}`;
      if (m.target === '') {
        out[`target-${m.key}`] = `${which} needs a value to change`;
      }
      if (amountOf(m.amount) === null) {
        out[`amount-${m.key}`] =
          `${which} needs a whole number from −${AMOUNT_MAX} to +${AMOUNT_MAX}, not 0`;
      }
      if (m.situational) {
        add(`situation-${m.key}`, required(`${which}: the situation`, m.situation, NAME_MAX));
      }
    });
  }
  if (form.id !== null) {
    add('change', required('Reason for the change', form.changeReason, REASON_MAX));
  }
  return out;
}

/** What saving this form would send, spelled the way the server stores it. */
function inputOf(form: Form): AbilityInput {
  const modifiers: AbilityModifier[] = form.modifiers.flatMap((m) => {
    const amount = amountOf(m.amount);
    if (m.target === '' || amount === null) {
      return [];
    }
    return [
      {
        target: m.target,
        amount,
        situation: m.situational ? m.situation.trim() : undefined,
      },
    ];
  });
  return {
    name: form.name.trim(),
    reason: form.reason.trim(),
    text: form.text.trim(),
    modifiers,
    grants: form.grants,
  };
}

function actionOf(form: Form): AbilityAction {
  const change_reason = form.changeReason.trim();
  if (form.id === null) {
    return { kind: 'add', ability: inputOf(form) };
  }
  return form.removing
    ? { kind: 'remove', id: form.id, change_reason }
    : { kind: 'edit', id: form.id, ability: inputOf(form), change_reason };
}

/** The ability list as it would stand after this action. */
function listAfter(view: AbilityMenuView, action: AbilityAction): DmAbility[] {
  const now = view.abilities.map((a) => a.ability);
  if (action.kind === 'remove') {
    return now.filter((a) => a.id !== action.id);
  }
  const before = action.kind === 'edit' ? now.find((a) => a.id === action.id) : undefined;
  if (action.kind === 'edit' && before === undefined) {
    return now; // Another tab removed it; an edit never brings it back.
  }
  const grants: AbilityGrant[] = action.ability.grants.map((content) => {
    const shipped = view.grants.find((o) => o.content === content);
    const kept = before?.grants.find((g) => g.content === content);
    return {
      content,
      name: shipped?.name ?? kept?.name ?? content,
      text: shipped?.text ?? kept?.text ?? '',
    };
  });
  const next: DmAbility = {
    id: before?.id ?? 'new-ability',
    name: action.ability.name,
    text: action.ability.text,
    modifiers: action.ability.modifiers,
    grants,
  };
  return before === undefined ? [...now, next] : now.map((a) => (a.id === next.id ? next : a));
}

function formFor(view: AbilityMenuView, id: string, removing: boolean): Form | null {
  const found = view.abilities.find((a) => a.ability.id === id);
  if (found === undefined) {
    return null;
  }
  const { ability, reason } = found;
  return {
    id,
    removing,
    name: ability.name,
    reason,
    text: ability.text,
    modifiers: ability.modifiers.map((m) => ({
      key: newDecisionId(),
      target: m.target,
      amount: signed(m.amount),
      situational: m.situation != null,
      situation: m.situation ?? '',
    })),
    grants: ability.grants.map((g) => g.content),
    changeReason: '',
  };
}

export function DmMenu({ id, onExit }: { id: string; onExit: () => void }) {
  const [view, setView] = useState<AbilityMenuView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [form, setForm] = useState<Form | null>(null);
  const [busy, setBusy] = useState(false);
  const [engine, setEngine] = useState<'loading' | 'ready' | 'failed'>('loading');
  // A save whose outcome is unknown. Only the same request may settle it.
  const uncertain = useRef<AbilityRequest | null>(null);
  const [unsettled, setUnsettled] = useState(false);
  // What the server calculated when it refused this page's preview; it
  // stands in for the preview for as long as the same thing is being saved.
  const [corrected, setCorrected] = useState<{ of: string; differences: SheetDiff[] } | null>(null);
  const addButton = useRef<HTMLButtonElement | null>(null);
  // The form replaces the buttons that opened it, so keyboard focus has to
  // be handed back once they return.
  const wasOpen = useRef(false);
  useEffect(() => {
    if (form === null && wasOpen.current) addButton.current?.focus();
    wasOpen.current = form !== null;
  }, [form]);

  useEffect(() => {
    let left = false;
    fetchAbilities(id)
      .then((v) => {
        if (!left) setView(v);
      })
      .catch((e: unknown) => {
        if (!left) setError(message(e));
      });
    initEngine()
      .then(() => {
        if (!left) setEngine('ready');
      })
      .catch(() => {
        if (!left) setEngine('failed');
      });
    return () => {
      left = true;
    };
  }, [id]);

  const action = useMemo(() => (form === null ? null : actionOf(form)), [form]);
  const saving = view === null || action === null ? null : JSON.stringify([view.version, action]);
  // Calculated in step with the form, so what is on screen always belongs
  // to what is typed: there is no late preview to discard.
  const preview = useMemo((): { differences: SheetDiff[] } | { failure: string } | null => {
    if (view === null || action === null || view.blocked != null || engine !== 'ready') {
      return null;
    }
    if (corrected !== null && corrected.of === saving) {
      return { differences: corrected.differences };
    }
    try {
      const before = view.abilities.map((a) => a.ability);
      return { differences: abilityPreview(view.log, before, listAfter(view, action)) };
    } catch (e) {
      console.error('in-browser engine failed', e);
      return { failure: message(e) };
    }
  }, [view, action, engine, corrected, saving]);

  const dispatch = useCallback(
    async (request: AbilityRequest) => {
      setBusy(true);
      setError(null);
      setNotice(null);
      uncertain.current = request;
      try {
        const result = await mutateAbility(id, request);
        uncertain.current = null;
        setUnsettled(false);
        setView(result.view);
        if (result.outcome === 'saved' || result.outcome === 'already_applied') {
          setForm(null);
          setCorrected(null);
          setNotice('Recorded. The sheet is up to date.');
        } else {
          if (result.outcome === 'preview_changed') {
            setCorrected({
              of: JSON.stringify([result.view.version, request.action]),
              differences: result.differences,
            });
          }
          setError(result.message ?? 'This character changed. Check it and save again.');
        }
      } catch (e) {
        const unknown = !(e instanceof ApiFailure) || e.status >= 500;
        if (!unknown) {
          uncertain.current = null;
        }
        setUnsettled(unknown);
        setError(message(e));
      } finally {
        setBusy(false);
      }
    },
    [id],
  );

  if (view === null) {
    return (
      <div className="sheet-page">
        <p role={error === null ? 'status' : 'alert'}>{error ?? 'Loading…'}</p>
        <button type="button" onClick={onExit}>
          ← Sheet
        </button>
      </div>
    );
  }

  const open = (next: Form | null) => {
    setForm(next);
    setError(null);
    setNotice(null);
    setCorrected(null);
  };
  const lost =
    form !== null && form.id !== null && !view.abilities.some((a) => a.ability.id === form.id);
  const problems = form === null ? {} : problemsOf(form);
  const waiting: string[] = [
    ...(view.blocked != null ? [view.blocked] : []),
    ...(unsettled ? ['The last save must be settled first'] : []),
    ...(lost ? ['Another tab removed this ability'] : []),
    ...(engine === 'loading' ? ['The preview is loading'] : []),
    ...(engine === 'failed' || (preview !== null && 'failure' in preview)
      ? ['The preview is not working, so nothing can be saved. Reload the page']
      : []),
    ...Object.values(problems),
  ];
  // The section lists abilities in the same order as the menu.
  const listed = view.sheet.sections.find((s) => s.title === ABILITY_SECTION)?.entries ?? [];

  return (
    <div className="sheet-page dm-menu">
      <button type="button" className="wizard-back" onClick={onExit}>
        ← Sheet
      </button>
      <h1>DM menu · {view.sheet.name !== '' ? view.sheet.name : 'Unnamed adventurer'}</h1>
      <p className="dm-intro">
        Give this character something beyond the rules. Agree on it at the table first; this page
        only records the result. Anyone who can open the campaign can read it, now and later in the
        history, so don’t write secrets here.
      </p>
      {view.blocked != null && <p role="alert">{view.blocked}</p>}
      {error !== null && <p role="alert">{error}</p>}
      {notice !== null && <p role="status">{notice}</p>}
      {unsettled && (
        <div className="dm-actions">
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              if (uncertain.current !== null) void dispatch(uncertain.current);
            }}
          >
            Retry save
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              fetchAbilities(id)
                .then((v) => {
                  const request = uncertain.current;
                  const has = (wanted: string) =>
                    v.abilities.some((a) => a.ability.id === wanted);
                  // An ability is filed under the operation that added it.
                  const landed =
                    (request?.action.kind === 'add' && has(request.operation_id)) ||
                    (request?.action.kind === 'remove' && !has(request.action.id));
                  uncertain.current = null;
                  setUnsettled(false);
                  setView(v);
                  setError(null);
                  if (landed) {
                    setForm(null);
                    setNotice('Recorded. The save had gone through.');
                  } else {
                    setError('Showing what is saved now. Check it before saving again.');
                  }
                })
                .catch((e: unknown) => setError(message(e)));
            }}
          >
            Show what was saved
          </button>
        </div>
      )}

      {form !== null && (
        <AbilityForm
          key={`${form.id ?? 'new'}:${String(form.removing)}`}
          form={form}
          view={view}
          problems={problems}
          waiting={waiting}
          busy={busy}
          locked={busy || unsettled}
          differences={preview !== null && 'differences' in preview ? preview.differences : null}
          onChange={setForm}
          onCancel={() => open(null)}
          onSave={() => {
            if (action !== null && preview !== null && 'differences' in preview) {
              void dispatch({
                operation_id: newDecisionId(),
                version: view.version,
                action,
                seen: preview.differences,
              });
            }
          }}
        />
      )}

      <h2>DM abilities</h2>
      {view.abilities.length === 0 && <p>None yet.</p>}
      <ul className="dm-list">
        {view.abilities.map(({ ability, reason }, i) => (
          <li key={ability.id} className="dm-card" data-testid="dm-ability">
            <h3>{ability.name}</h3>
            <p>{listed[i]?.value}</p>
            {listed[i]?.detail != null && <p className="dm-text">{listed[i].detail}</p>}
            <p className="dm-reason">Reason: {reason}</p>
            {view.blocked == null && !unsettled && form === null && (
              <div className="dm-actions">
                <button
                  type="button"
                  aria-label={`Edit ${ability.name}`}
                  onClick={() => open(formFor(view, ability.id, false))}
                >
                  Edit
                </button>
                <button
                  type="button"
                  aria-label={`Remove ${ability.name}`}
                  onClick={() => open(formFor(view, ability.id, true))}
                >
                  Remove
                </button>
              </div>
            )}
          </li>
        ))}
      </ul>
      {view.blocked == null && !unsettled && form === null && (
        <button ref={addButton} type="button" className="confirm" onClick={() => open(EMPTY)}>
          Add DM ability
        </button>
      )}
    </div>
  );
}

function AbilityForm({
  form,
  view,
  problems,
  waiting,
  busy,
  locked,
  differences,
  onChange,
  onCancel,
  onSave,
}: {
  form: Form;
  view: AbilityMenuView;
  problems: Record<string, string>;
  waiting: string[];
  busy: boolean;
  /** While a save is under way or unsettled, what is on screen must stay
   * what was sent. */
  locked: boolean;
  differences: SheetDiff[] | null;
  onChange: (form: Form) => void;
  onCancel: () => void;
  onSave: () => void;
}) {
  // A field complains once the DM has left it, not while it is still empty.
  const [left, setLeft] = useState<Record<string, boolean>>({});
  const heading = useRef<HTMLHeadingElement | null>(null);
  useEffect(() => heading.current?.focus(), []);
  const field = (name: string) => {
    const problem = left[name] === true ? problems[name] : undefined;
    return {
      onBlur: () => setLeft((l) => ({ ...l, [name]: true })),
      'aria-invalid': problem !== undefined,
      'aria-describedby': problem === undefined ? undefined : `dm-problem-${name}`,
    };
  };
  const problem = (name: string) =>
    left[name] === true && problems[name] !== undefined ? (
      <span id={`dm-problem-${name}`} className="dm-problem">
        {problems[name]}
      </span>
    ) : null;
  const setRow = (key: string, change: Partial<ModifierRow>) =>
    onChange({
      ...form,
      modifiers: form.modifiers.map((m) => (m.key === key ? { ...m, ...change } : m)),
    });
  const before = view.abilities.find((a) => a.ability.id === form.id)?.ability;
  const title = form.removing
    ? `Remove ${form.name}`
    : form.id === null
      ? 'New DM ability'
      : `Edit ${before?.name ?? form.name}`;

  return (
    <form
      className="dm-form"
      aria-label={title}
      onSubmit={(e) => {
        e.preventDefault();
        if (waiting.length === 0 && !busy) onSave();
      }}
    >
      <h2 ref={heading} tabIndex={-1}>
        {title}
      </h2>
      <fieldset className="dm-fields" disabled={locked}>
      {!form.removing && (
        <>
          <label>
            Name
            <input
              type="text"
              value={form.name}
              onChange={(e) => onChange({ ...form, name: e.target.value })}
              {...field('name')}
            />
            {problem('name')}
          </label>
          <label>
            Reason
            <input
              type="text"
              value={form.reason}
              onChange={(e) => onChange({ ...form, reason: e.target.value })}
              {...field('reason')}
            />
            {problem('reason')}
          </label>
          <label>
            Rules text (optional)
            <textarea
              rows={3}
              value={form.text}
              onChange={(e) => onChange({ ...form, text: e.target.value })}
              {...field('text')}
            />
            {problem('text')}
          </label>

          <h3>Changes to numbers</h3>
          {form.modifiers.map((m, i) => (
            <fieldset key={m.key} className="dm-modifier">
              <legend>Modifier {i + 1}</legend>
              <label>
                Value
                <select
                  value={m.target}
                  onChange={(e) => setRow(m.key, { target: e.target.value })}
                  {...field(`target-${m.key}`)}
                >
                  <option value="">Choose…</option>
                  {view.missing_targets
                    .filter((t) => t.id === m.target)
                    .map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.label} (not on this sheet)
                      </option>
                    ))}
                  {groups(view.targets).map(([group, targets]) => (
                    <optgroup key={group} label={group}>
                      {targets.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.label}
                        </option>
                      ))}
                    </optgroup>
                  ))}
                </select>
                {problem(`target-${m.key}`)}
              </label>
              <label>
                Amount
                <input
                  type="text"
                  placeholder="+2"
                  value={m.amount}
                  onChange={(e) => setRow(m.key, { amount: e.target.value })}
                  {...field(`amount-${m.key}`)}
                />
                {problem(`amount-${m.key}`)}
              </label>
              <label>
                Applies
                <select
                  value={m.situational ? 'situation' : 'always'}
                  onChange={(e) => setRow(m.key, { situational: e.target.value === 'situation' })}
                >
                  <option value="always">Always</option>
                  <option value="situation">In a situation</option>
                </select>
              </label>
              {m.situational && (
                <label>
                  Situation
                  <input
                    type="text"
                    placeholder="when climbing"
                    value={m.situation}
                    onChange={(e) => setRow(m.key, { situation: e.target.value })}
                    {...field(`situation-${m.key}`)}
                  />
                  {problem(`situation-${m.key}`)}
                </label>
              )}
              <button
                type="button"
                aria-label={`Remove modifier ${i + 1}`}
                onClick={() =>
                  onChange({ ...form, modifiers: form.modifiers.filter((x) => x.key !== m.key) })
                }
              >
                Remove
              </button>
            </fieldset>
          ))}
          <button
            type="button"
            onClick={() =>
              onChange({
                ...form,
                modifiers: [
                  ...form.modifiers,
                  {
                    key: newDecisionId(),
                    target: '',
                    amount: '',
                    situational: false,
                    situation: '',
                  },
                ],
              })
            }
          >
            Add a modifier
          </button>

          <GrantPicker
            options={view.grants}
            kept={before?.grants ?? []}
            chosen={form.grants}
            onChange={(grants) => onChange({ ...form, grants })}
          />
        </>
      )}
      {form.id !== null && (
        <label>
          Reason for {form.removing ? 'removing it' : 'the change'}
          <input
            type="text"
            value={form.changeReason}
            onChange={(e) => onChange({ ...form, changeReason: e.target.value })}
            {...field('change')}
          />
          {problem('change')}
        </label>
      )}

      </fieldset>

      <Differences removing={form.removing} differences={differences} recalculated={view.recalculated} />

      {waiting.length > 0 && (
        <p id="dm-waiting" className="confirm-hint">
          Before saving: {waiting.join('. ')}.
        </p>
      )}
      <div className="dm-actions">
        <button
          type="submit"
          className={form.removing ? 'danger' : 'confirm'}
          disabled={busy || waiting.length > 0}
          data-busy={busy ? true : undefined}
          aria-describedby={waiting.length > 0 ? 'dm-waiting' : undefined}
        >
          {form.removing ? 'Remove ability' : 'Save'}
        </button>
        <button type="button" disabled={busy} onClick={onCancel}>
          Cancel
        </button>
      </div>
    </form>
  );
}

function groups(targets: AbilityTarget[]): [string, AbilityTarget[]][] {
  const out = new Map<string, AbilityTarget[]>();
  for (const t of targets) {
    out.set(t.group, [...(out.get(t.group) ?? []), t]);
  }
  return [...out];
}

function Differences({
  removing,
  differences,
  recalculated,
}: {
  removing: boolean;
  differences: SheetDiff[] | null;
  recalculated: SheetDiff[];
}) {
  if (differences === null) {
    return null;
  }
  const values = differences.filter((d) => d.section !== ABILITY_SECTION);
  const own = differences.filter((d) => d.section === ABILITY_SECTION);
  return (
    <section className="dm-preview" aria-label="What will change">
      <h3>What will change</h3>
      {values.length === 0 ? (
        <p>No number on the sheet will change.</p>
      ) : (
        <SheetDiffTable differences={values} oldHeading="Now" newHeading="After saving" />
      )}
      {own.length > 0 && (
        <>
          <p>In the sheet’s DM abilities section:</p>
          <ul>
            {own.map((d) => (
              <li key={d.label}>
                <strong>{d.label}</strong>: {removing ? 'leaves the sheet' : d.new}
              </li>
            ))}
          </ul>
        </>
      )}
      {recalculated.length > 0 && (
        <>
          <p>
            These saved values were already out of date. Saving also recalculates them; the ability
            did not change them.
          </p>
          <SheetDiffTable differences={recalculated} oldHeading="Saved" newHeading="Recalculated" />
        </>
      )}
    </section>
  );
}

function GrantPicker({
  options,
  kept,
  chosen,
  onChange,
}: {
  options: GrantOption[];
  /** The ability's saved grants, for any this game no longer ships. */
  kept: AbilityGrant[];
  chosen: string[];
  onChange: (chosen: string[]) => void;
}) {
  const [query, setQuery] = useState('');
  const search = useRef<HTMLInputElement | null>(null);
  // The button just pressed is about to disappear, so focus moves on.
  const choose = (next: string[]) => {
    onChange(next);
    setQuery('');
    search.current?.focus();
  };
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const matches =
    words.length === 0
      ? []
      : options.filter((o) => {
          const text = `${o.name} ${o.kind}`.toLowerCase();
          return !chosen.includes(o.content) && words.every((w) => text.includes(w));
        });
  return (
    <>
      <h3>Feats, spells and training</h3>
      <ul className="dm-list">
        {chosen.map((content) => {
          const option = options.find((o) => o.content === content);
          const name = option?.name ?? kept.find((g) => g.content === content)?.name ?? content;
          return (
            <li key={content} className="dm-card">
              <strong>{name}</strong> <span className="dm-kind">{option?.kind}</span>
              <Handling option={option} />
              <button
                type="button"
                aria-label={`Take back ${name}`}
                onClick={() => choose(chosen.filter((c) => c !== content))}
              >
                Take back
              </button>
            </li>
          );
        })}
      </ul>
      <label>
        Find something to grant
        <input
          ref={search}
          type="search"
          placeholder="a name, or a kind such as “skill training”"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            // Enter searches here; it must not save a half-built ability.
            if (e.key === 'Enter') e.preventDefault();
          }}
        />
      </label>
      {words.length > 0 && (
        <p role="status" className="dm-kind">
          {matches.length === 0
            ? 'Nothing matches.'
            : matches.length > MATCHES_SHOWN
              ? `${matches.length} matches; showing ${MATCHES_SHOWN}. Type more to narrow them.`
              : `${matches.length} found.`}
        </p>
      )}
      <ul className="dm-list">
        {matches.slice(0, MATCHES_SHOWN).map((o) => (
          <li key={o.content} className="dm-card">
            <strong>{o.name}</strong> <span className="dm-kind">{o.kind}</span>
            <Handling option={o} />
            {o.text !== '' && (
              <details>
                <summary>Read it</summary>
                <p className="dm-text">{o.text}</p>
              </details>
            )}
            <button
              type="button"
              aria-label={`Grant ${o.name}`}
              onClick={() => choose([...chosen, o.content])}
            >
              Grant
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}

/** What the app will calculate, and what stays with the DM. */
function Handling({ option }: { option: GrantOption | undefined }) {
  if (option === undefined) {
    return <p className="dm-kind">No longer in this game’s data. Kept as saved text.</p>;
  }
  return (
    <>
      <p className="dm-kind">
        {!option.calculated
          ? 'Shown as text; the app calculates nothing for it.'
          : option.not_applied.length > 0
            ? 'Partly calculated.'
            : 'Calculated by the app.'}
      </p>
      {option.not_applied.length > 0 && (
        <ul>
          {option.not_applied.map((n) => (
            <li key={n}>Not applied: {n}</li>
          ))}
        </ul>
      )}
    </>
  );
}
