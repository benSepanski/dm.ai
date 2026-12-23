// The DM menu's own promises, with the server and engine mocked: what is
// saved is what was shown, nothing typed is lost, and an unsure save is
// settled before anything else is sent.
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AbilityMenuView, AbilityRequest, SheetDiff } from './engine';

const mocks = vi.hoisted(() => ({
  fetchAbilities: vi.fn(),
  mutateAbility: vi.fn(),
  abilityPreview: vi.fn(),
  initEngine: vi.fn(),
}));
vi.mock('./api', () => ({
  ApiFailure: class ApiFailure extends Error {
    constructor(
      message: string,
      public status: number,
    ) {
      super(message);
    }
  },
  fetchAbilities: mocks.fetchAbilities,
  mutateAbility: mocks.mutateAbility,
}));
vi.mock('./engine', () => ({
  abilityPreview: mocks.abilityPreview,
  initEngine: mocks.initEngine,
}));

import { DmMenu } from './Abilities';
import { ApiFailure } from './api';
import { Sheet } from './Sheet';

const SHOWN: SheetDiff[] = [{ section: 'Combat', label: 'Vigor', old: '3', new: '5' }];
function menu(change: Partial<AbilityMenuView> = {}): AbilityMenuView {
  return {
    id: 'c',
    version: 1,
    sheet: { name: 'Ada', summary: [], sections: [] },
    abilities: [],
    log: [],
    targets: [{ id: 'vigor', label: 'Vigor', group: 'Combat' }],
    missing_targets: [],
    grants: [
      {
        content: 'feat.a',
        name: 'Far Sight',
        kind: 'Feat',
        text: 'See far.',
        calculated: false,
        not_applied: ['a sense of your choice'],
      },
    ],
    recalculated: [],
    blocked: undefined,
    ...change,
  };
}
const HELD = {
  ability: { id: 'old', name: 'Scar', text: '', modifiers: [], grants: [] },
  reason: 'Survived the fall',
};
const sent = (n: number) => mocks.mutateAbility.mock.calls[n]?.[1] as AbilityRequest;

async function typeAbility() {
  const user = userEvent.setup();
  render(<DmMenu id="c" onExit={vi.fn()} />);
  await user.click(await screen.findByRole('button', { name: 'Add DM ability' }));
  await user.type(screen.getByLabelText('Name'), '  Boon ');
  await user.type(screen.getByLabelText('Reason'), 'Earned');
  await user.click(screen.getByRole('button', { name: 'Add a modifier' }));
  await user.selectOptions(screen.getByLabelText('Value'), 'vigor');
  await user.type(screen.getByLabelText('Amount'), '+2');
  return user;
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.initEngine.mockResolvedValue(undefined);
  mocks.fetchAbilities.mockResolvedValue(menu());
  mocks.abilityPreview.mockReturnValue(SHOWN);
});

describe('DmMenu', () => {
  it('sends exactly the trimmed input and the differences on screen', async () => {
    const user = await typeAbility();
    mocks.mutateAbility.mockResolvedValue({
      outcome: 'saved',
      differences: [],
      view: menu({ version: 2, abilities: [HELD] }),
    });
    expect(screen.getByRole('region', { name: 'What will change' })).toHaveTextContent('Vigor');
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(sent(0)).toMatchObject({
      version: 1,
      seen: SHOWN,
      action: {
        kind: 'add',
        ability: { name: 'Boon', reason: 'Earned', modifiers: [{ target: 'vigor', amount: 2 }] },
      },
    });
    expect(await screen.findByRole('status')).toHaveTextContent('Recorded');
    expect(screen.queryByRole('form')).toBeNull();
    // Reasons live here, and nothing claims anyone approved anything.
    expect(screen.getByText('Reason: Survived the fall')).toBeInTheDocument();
    expect(document.body.textContent).not.toMatch(/approved/i);
    expect(document.body.textContent).toMatch(/don’t write secrets here/);
  });

  it('explains what is missing and refuses zero, words and oversized amounts', async () => {
    const user = await typeAbility();
    const amount = screen.getByLabelText('Amount');
    for (const bad of ['0', 'two', '1000', '1.5']) {
      await user.clear(amount);
      await user.type(amount, bad);
      expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
    }
    await user.tab();
    expect(amount).toHaveAccessibleDescription(/whole number/);
    await user.clear(amount);
    await user.type(amount, '−3');
    expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled();
    await user.selectOptions(screen.getByLabelText('Applies'), 'situation');
    expect(screen.getByRole('button', { name: 'Save' })).toHaveAccessibleDescription(/situation/);
    expect(mocks.mutateAbility).not.toHaveBeenCalled();
  });

  it('keeps the typed form on a conflict and saves again on the new version', async () => {
    const user = await typeAbility();
    mocks.mutateAbility.mockResolvedValue({
      outcome: 'conflict',
      message: 'This character changed.',
      differences: [],
      view: menu({ version: 7, abilities: [HELD] }),
    });
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('This character changed.');
    expect(screen.getByLabelText('Reason')).toHaveValue('Earned');
    expect(screen.getByText('Scar')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(sent(1).version).toBe(7);
    expect(sent(1).operation_id).not.toBe(sent(0).operation_id);
  });

  it('shows the server’s differences after a refused preview, until the form changes', async () => {
    const user = await typeAbility();
    const right: SheetDiff[] = [{ section: 'Combat', label: 'Vigor', old: '3', new: '9' }];
    mocks.mutateAbility.mockResolvedValue({
      outcome: 'preview_changed',
      message: 'Nothing was saved',
      differences: right,
      view: menu(),
    });
    await user.click(screen.getByRole('button', { name: 'Save' }));
    const region = screen.getByRole('region', { name: 'What will change' });
    await waitFor(() => expect(within(region).getByText('9')).toBeInTheDocument());
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(sent(1).seen).toEqual(right);
    await user.type(screen.getByLabelText('Name'), '!');
    expect(within(region).queryByText('9')).toBeNull();
  });

  it('settles an uncertain save with the same request before allowing another', async () => {
    const user = await typeAbility();
    mocks.mutateAbility.mockRejectedValueOnce(new ApiFailure('Save outcome uncertain', 500));
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('uncertain');
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
    expect(screen.getByLabelText('Reason')).toHaveValue('Earned');
    // What is on screen must stay what was sent, so nothing can be lost.
    expect(screen.getByLabelText('Reason')).toBeDisabled();
    await user.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('button', { name: 'Add DM ability' })).toBeNull();
    mocks.mutateAbility.mockResolvedValue({
      outcome: 'already_applied',
      differences: [],
      view: menu({ version: 2, abilities: [HELD] }),
    });
    await user.click(screen.getByRole('button', { name: 'Retry save' }));
    expect(sent(1)).toEqual(sent(0));
    expect(await screen.findByRole('status')).toHaveTextContent('Recorded');
  });

  it.each([true, false])('checks what was saved after an unsure add (landed: %s)', async (landed) => {
    const user = await typeAbility();
    mocks.mutateAbility.mockRejectedValueOnce(new TypeError('network down'));
    await user.click(screen.getByRole('button', { name: 'Save' }));
    const saved = { ...HELD, ability: { ...HELD.ability, id: sent(0).operation_id } };
    mocks.fetchAbilities.mockResolvedValue(menu(landed ? { version: 2, abilities: [saved] } : {}));
    await user.click(await screen.findByRole('button', { name: 'Show what was saved' }));
    if (landed) {
      // Leaving the filled form open would invite a second copy.
      expect(await screen.findByText(/^Recorded/)).toBeInTheDocument();
      expect(screen.queryByRole('form')).toBeNull();
    } else {
      expect(await screen.findByText(/^Showing what is saved now/)).toBeInTheDocument();
      expect(screen.getByLabelText('Reason')).toHaveValue('Earned');
      expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled();
    }
  });

  it('never previews an ability another tab removed as a new one', async () => {
    const user = userEvent.setup();
    mocks.fetchAbilities.mockResolvedValue(menu({ abilities: [HELD] }));
    render(<DmMenu id="c" onExit={vi.fn()} />);
    await user.click(await screen.findByRole('button', { name: 'Edit Scar' }));
    await user.type(screen.getByLabelText('Reason for the change'), 'typo');
    mocks.mutateAbility.mockResolvedValue({
      outcome: 'conflict',
      differences: [],
      view: menu({ version: 2 }),
    });
    await user.click(screen.getByRole('button', { name: 'Save' }));
    await screen.findByText(/Another tab removed this ability/);
    const [, before, after] = mocks.abilityPreview.mock.lastCall as [unknown, unknown[], unknown[]];
    expect(after).toEqual(before);
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
  });

  it('cannot save what it cannot preview', async () => {
    mocks.initEngine.mockRejectedValue(new Error('no engine'));
    await typeAbility();
    const save = screen.getByRole('button', { name: 'Save' });
    expect(save).toBeDisabled();
    expect(save).toHaveAccessibleDescription(/preview is not working/);
  });

  it('is readable but offers no change while blocked', async () => {
    mocks.fetchAbilities.mockResolvedValue(
      menu({ blocked: 'A build revision is open.', abilities: [HELD] }),
    );
    render(<DmMenu id="c" onExit={vi.fn()} />);
    expect(await screen.findByRole('alert')).toHaveTextContent('revision is open');
    expect(screen.getByText('Scar')).toBeInTheDocument();
    for (const name of [/Add/, /Edit/, /Remove/]) {
      expect(screen.queryByRole('button', { name })).toBeNull();
    }
  });

  it('says what a grant leaves to the DM, before and after granting it', async () => {
    const user = await typeAbility();
    await user.type(screen.getByLabelText('Find something to grant'), 'far{Enter}');
    expect(screen.getByText(/a sense of your choice/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Grant Far Sight' }));
    expect(screen.getByRole('button', { name: 'Take back Far Sight' })).toBeInTheDocument();
    expect(screen.getByText(/a sense of your choice/)).toBeInTheDocument();
    expect(mocks.mutateAbility).not.toHaveBeenCalled();
  });
});

describe('Sheet with DM abilities', () => {
  const sheet = {
    name: 'Ada',
    summary: [],
    sections: [{ title: 'Combat', entries: [{ label: 'Vigor', value: '5', detail: undefined }] }],
  };
  it('marks a changed value and names the ability in its breakdown', async () => {
    const mark = { section: 'Combat', label: 'Vigor', ability: 'Boon', text: '+2 Vigor' };
    render(<Sheet sheet={{ ...sheet, adjustments: [{ ...mark, situational: false }] }} />);
    expect(screen.getByText('DM')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'breakdown for Vigor' }));
    expect(screen.getByText('DM: +2 Vigor (Boon)')).toBeInTheDocument();
  });
  it('puts a situational note beside the value without marking the value', () => {
    const note = { section: 'Combat', label: 'Vigor', ability: 'Boon', text: '+2 at dawn' };
    render(<Sheet sheet={{ ...sheet, adjustments: [{ ...note, situational: true }] }} />);
    expect(screen.getByText('+2 at dawn (Boon)')).toBeInTheDocument();
    expect(screen.queryByText('DM')).toBeNull();
    expect(screen.getByText('5')).toHaveClass('sheet-value');
  });
});
