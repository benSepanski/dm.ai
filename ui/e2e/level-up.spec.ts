// level-up walks: the first level-up (gains panel, the level's slots in
// the unchanged wizard shell, finalize deltas), straight-to-cap with the
// cap note, illegal picks at the card, the changed mind, abandon through
// the existing clear dialog, crash resume, and the pending-level clone.
// Every screen visited rides the generic layout sweep.
import { expect, test, type Page } from '@playwright/test';
import { expectSaneLayout } from './layout';
import {
  confirmBoosts,
  confirmMultiUntilFull,
  declareFirstGame,
  finishLevel,
  gotoStep,
  repoJson,
  serveFixture,
  serveHero,
  slot,
} from './helpers';
import { TestServer } from './server';

const server = new TestServer();

test.beforeAll(async () => {
  await server.start();
  await declareFirstGame(server);
});
test.afterAll(async () => {
  await server.stop();
});

/** A finalized quick-build Fighter under `name`; lands on the sheet page. */
async function finalizedFighter(page: Page, name: string) {
  await page.goto(server.url);
  await page.getByPlaceholder('Working name (optional)').fill(name);
  await page.getByRole('button', { name: 'Quick build a Fighter' }).click();
  await expect(page.locator('.wizard')).toBeVisible();
  await page.getByRole('button', { name: 'Finalize character' }).click();
  await expect(page.locator('.sheet-page')).toBeVisible();
  await expectSaneLayout(page);
}

/** Pick the first available option in a slot and confirm it. */
async function confirmFirstAvailable(page: Page, slotId: string) {
  const card = page.locator(`[data-slot="${slotId}"]`);
  await card.scrollIntoViewIfNeeded();
  await card.locator('label:not(:has(input:disabled)) input').first().check();
  await card.getByRole('button', { name: /confirm/i }).click();
  await expect(card.locator('.slot-confirmed-value')).toBeVisible();
}

test('first level-up: gains panel, the same wizard shell, deltas, a leveled sheet', async ({
  page,
}) => {
  await finalizedFighter(page, 'Torvald Rising');
  await page.getByRole('button', { name: 'Level up to 2' }).click();
  await expect(page.locator('.wizard')).toBeVisible();
  await expectSaneLayout(page);

  // The gains panel and the level's step, rendered by the unchanged shell
  // (same nav, checklist, cards, confirm affordances by their existing
  // selectors).
  await expect(page.getByRole('heading', { name: /At level 2 you gain/ })).toBeVisible();
  await expect(page.locator('.level-gains .version-diff')).toContainText('Hit Points');
  await expect(page.locator('.wizard-steps .step-link')).toHaveCount(1);
  await expect(page.locator('.wizard-steps .step-link')).toContainText('Level 2');
  await expect(page.locator('.wizard-side .checklist')).toBeVisible();
  await expect(page.locator('[data-slot="pf2e.level.2.class-feat"]')).toBeVisible();
  await expect(page.locator('[data-slot="pf2e.level.2.skill-feat"]')).toBeVisible();

  // Finalize is blocked until both slots are filled, at the card.
  await expect(page.getByRole('button', { name: 'Finalize level 2' })).toBeDisabled();
  await confirmFirstAvailable(page, 'pf2e.level.2.class-feat');
  await confirmFirstAvailable(page, 'pf2e.level.2.skill-feat');
  // A feat may ask for a choice of its own.
  await fillLevel(page);
  await expect(page.locator('.level-deltas')).toContainText('Hit Points');
  await expectSaneLayout(page);
  await finishLevel(page, 2, 'sheet');

  // The leveled sheet: Fighter 2, and the next level is offered.
  await expect(page.locator('.sheet-page')).toBeVisible();
  await expect(page.locator('.sheet-page')).toContainText('Fighter 2');
  await expect(page.getByRole('button', { name: 'Level up to 3' })).toBeVisible();
  await expectSaneLayout(page);
});

/** Answer everything the open level asks for, first legal option each. */
async function fillLevel(page: Page) {
  const finish = page.getByRole('button', { name: /^Finalize level/ });
  for (let i = 0; i < 20 && !(await finish.isEnabled()); i++) {
    const entry = page.getByTestId('checklist').locator('.checklist-jump').first();
    await entry.click();
    const open = page.locator('.wizard-main [data-slot]:not(.confirmed)').first();
    await open.scrollIntoViewIfNeeded();
    const id = (await open.getAttribute('data-slot')) ?? '';
    const card = slot(page, id);
    const selects = card.locator('select');
    if ((await selects.count()) > 0) {
      for (const [n, select] of (await selects.all()).entries()) {
        await select.selectOption({ index: n + 1 });
      }
    } else if ((await card.getByRole('textbox').count()) > 0 && (await card.getByRole('radio').count()) === 0) {
      await card.getByRole('textbox').first().fill('Sailing Lore');
    } else {
      const boxes = card.locator('label:not(:has(input:disabled)) input[type=checkbox]');
      if ((await boxes.count()) > 0) {
        await boxes.first().check();
      } else {
        await card.locator('label:not(:has(input:disabled)) input[type=radio]').first().check();
      }
    }
    await card.getByRole('button', { name: /^Confirm/ }).click();
    await expect(card.locator('.slot-confirmed-value')).toBeVisible();
  }
  await expect(finish).toBeEnabled();
}

test('starting at 5: one level after another without going back to the sheet', async ({ page }) => {
  await finalizedFighter(page, 'Fast Track');
  await page.getByRole('button', { name: 'Level up to 2' }).click();
  for (const level of [2, 3, 4]) {
    await fillLevel(page);
    await finishLevel(page, level, 'next');
    await expect(page.locator('.sheet-page')).toHaveCount(0);
  }
  await fillLevel(page);
  await expect(page.locator('.level-deltas')).toContainText('Fighter Weapon Mastery');
  await expectSaneLayout(page);
  await page.getByRole('button', { name: 'Finalize level 5' }).click();
  // The offer is the page's, not the character's: reloading shows the sheet.
  await expect(page.getByRole('heading', { name: 'Level 5 finished' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Level up to 6' })).toBeFocused();
  await page.reload();
  await expect(page.locator('.sheet-page')).toContainText('Fighter 5');
  await expect(page.getByRole('button', { name: 'Level up to 6' })).toBeVisible();
});

test('a change of heart: abandoning the level just offered lands on the sheet', async ({ page }) => {
  await finalizedFighter(page, 'Enough');
  await page.getByRole('button', { name: 'Level up to 2' }).click();
  await fillLevel(page);
  await finishLevel(page, 2, 'next');
  await page.getByRole('button', { name: 'Abandon level 3' }).click();
  const discard = page.getByRole('button', { name: 'Discard and go back' });
  await discard.click();
  await expect(page.locator('.sheet-page')).toContainText('Fighter 2');
  await expect(page.getByRole('heading', { name: 'Level 2 finished' })).toHaveCount(0);
});

test('the top offers nothing further; a class that stops early says more is coming', async ({
  page,
}) => {
  await page.setViewportSize({ width: 375, height: 812 });
  for (const [system, name, note] of [
    ['pf2e', 'torvald-20', 0],
    ['dnd5e', 'brannock-20', 0],
    ['pf2e', 'sylvenne-3', 1],
  ] as const) {
    const s = await serveFixture(system, name);
    try {
      await page.goto(`${s.url}/#/c/hero`);
      await expect(page.locator('.sheet-page .sheet')).toBeVisible();
      await expect(page.getByRole('button', { name: /Level up to/ })).toHaveCount(0);
      await expect(page.locator('.level-cap-note')).toHaveCount(note);
      await expectSaneLayout(page);
    } finally {
      await s.stop();
    }
  }
});

interface SavedDecision {
  slot: string;
}
test('a long feat list: highest level first, nothing too high, by filter and by keyboard', async ({
  page,
}) => {
  const log = repoJson('checks/fixtures/torvald-20.log.json') as SavedDecision[];
  const cut = log.findIndex((d) => d.slot === 'pf2e.level.12.advance');
  const s = await serveHero('pf2e', {
    log: log.slice(0, cut),
    sheet: repoJson('checks/fixtures/torvald-20.sheet.json'),
  });
  try {
    await page.goto(`${s.url}/#/c/hero`);
    await page.getByRole('button', { name: 'Level up to 12' }).click();
    const card = slot(page, 'pf2e.level.12.class-feat');
    await expect(card).toBeVisible();
    for (const width of [375, 768, 1440]) {
      await page.setViewportSize({ width, height: 900 });
      const levels = (await card.locator('.option-group-heading').allInnerTexts()).map((t) =>
        Number(/\d+/.exec(t)?.[0]),
      );
      expect(levels[0]).toBe(12);
      expect(levels.length).toBeGreaterThan(4);
      expect(levels).toEqual([...levels].sort((a, b) => b - a));
      await expectSaneLayout(page);
    }
    const all = await card.getByRole('radio').count();
    // Keyboard only: filter, move into the list, pick, confirm.
    const filter = card.getByTestId('option-filter');
    await filter.focus();
    await page.keyboard.type('stance');
    await expect.poll(() => card.getByRole('radio').count()).toBeLessThan(all);
    const enabled = card.locator('input[type=radio]:not(:disabled)');
    await page.keyboard.press('Tab');
    await expect(enabled.first()).toBeFocused();
    await page.keyboard.press('Space');
    await expect(enabled.first()).toBeChecked();
    await page.keyboard.press('ArrowDown');
    await expect(enabled.nth(1)).toBeChecked();
    const confirm = card.getByRole('button', { name: /^Confirm/ });
    for (let i = 0; i < 80; i++) {
      await page.keyboard.press('Tab');
      if (await confirm.evaluate((b) => b === document.activeElement)) break;
    }
    await expect(confirm).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(card.locator('.slot-confirmed-value')).toBeVisible();
  } finally {
    await s.stop();
  }
});

test('a smarter Fighter: the boost asks for a skill and a language; taking it back leaves nothing stuck', async ({
  page,
}) => {
  const log = repoJson('checks/fixtures/torvald-20.log.json') as SavedDecision[];
  const s = await serveHero('pf2e', {
    log: log.slice(0, log.findIndex((d) => d.slot === 'pf2e.level.5.advance')),
    sheet: repoJson('checks/fixtures/torvald-20.sheet.json'),
  });
  try {
    await page.goto(`${s.url}/#/c/hero`);
    await page.getByRole('button', { name: 'Level up to 5' }).click();
    const boosts = slot(page, 'pf2e.level.5.boosts');
    const skill = slot(page, 'pf2e.level.5.skills');
    await confirmBoosts(page, 'pf2e.level.5.boosts', ['Intelligence', 'Dexterity', 'Constitution', 'Wisdom']);
    await expect(slot(page, 'pf2e.level.5.languages')).toBeVisible();
    await confirmMultiUntilFull(page, 'pf2e.level.5.skills', ['Arcana']);
    await boosts.getByRole('button', { name: 'Change…' }).click();
    await page.getByRole('button', { name: 'Clear and change' }).click();
    await confirmBoosts(page, 'pf2e.level.5.boosts', ['Strength', 'Dexterity', 'Constitution', 'Wisdom']);
    await expect(slot(page, 'pf2e.level.5.languages')).toHaveCount(0);
    await expect(skill).toHaveClass(/status-illegal/);
    await skill.getByRole('button', { name: 'Remove…' }).click();
    await page.getByRole('button', { name: 'Clear and change' }).click();
    await expect(skill).toHaveCount(0);
    await fillLevel(page);
    await finishLevel(page, 5, 'sheet');
  } finally {
    await s.stop();
  }
});

test('an old friend: the review names what is missing, and the next level asks for it', async ({
  page,
}) => {
  const old = repoJson('checks/fixtures/compat/pf2e-pc.0.4.0/builds.json') as {
    builds: { name: string; log: unknown[]; sheet: unknown }[];
  };
  const held = (part: string) => {
    const b = old.builds.find((x) => x.name.includes(part));
    if (b === undefined) throw new Error(`no saved ${part}`);
    return serveHero('pf2e', { ...b, rules_version: 'pf2e-pc.0.4.0' });
  };
  await page.setViewportSize({ width: 375, height: 812 });
  const asks = await held('fighter with feat.skill.skill-training in pf2e.level.2');
  try {
    await page.goto(`${asks.url}/#/c/hero`);
    const missing = page.getByRole('region', { name: 'Still to choose' });
    await expect(missing).toContainText('Level 2, Skill Training: choose 1 skill');
    await expect(missing).toContainText('at your next level-up');
    await expect(page.getByRole('region', { name: 'Kept from older rules' })).toHaveCount(0);
    await expectSaneLayout(page);
    await page.locator('.version-actions .confirm').click();
    await page.getByRole('button', { name: 'Level up to 4' }).click();
    await expect(missing).toContainText('Level 2, Skill Training: choose 1 skill');
    await expect(missing).toContainText('Unfinished from earlier levels');
    await gotoStep(page, 'Unfinished from earlier levels');
    await expect(page.locator('.wizard-main [data-slot]')).toHaveCount(1);
    await fillLevel(page);
    await finishLevel(page, 4, 'sheet');
  } finally {
    await asks.stop();
  }
  const kept = await held('fighter with feat.general.untrained-improvisation');
  try {
    await page.goto(`${kept.url}/#/c/hero`);
    const refused = page.getByRole('region', { name: 'Kept from older rules' });
    await expect(refused).toContainText('Untrained Improvisation');
    await expect(page.getByRole('region', { name: 'Still to choose' })).toHaveCount(0);
    await page.locator('.version-actions .confirm').click();
    await page.getByRole('button', { name: 'Edit character' }).click();
    await page.getByRole('button', { name: 'Edit creation' }).click();
    await page.getByRole('button', { name: 'Reopen and continue' }).click();
    await expect(page.locator('.checklist-carried')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Continue to next level' })).toBeEnabled();
    await expectSaneLayout(page);
  } finally {
    await kept.stop();
  }
});

test('illegal picks at the card: a prerequisite the build fails is greyed with its reason', async ({
  page,
}) => {
  await finalizedFighter(page, 'Gatekeeper');
  await page.getByRole('button', { name: 'Level up to 2' }).click();
  await expect(page.locator('.wizard')).toBeVisible();
  const card = page.locator('[data-slot="pf2e.level.2.skill-feat"]');
  // A level-2 skill feat needs expert rank — nobody has one at level 2.
  const greyed = card.locator('label:has(input:disabled)', { hasText: 'Powerful Leap' });
  await expect(greyed).toBeVisible();
  await expect(greyed).toContainText(/expert in Athletics/i);
});

test('the changed mind and the retreat: swap a pick, then abandon through the clear dialog', async ({
  page,
}) => {
  await finalizedFighter(page, 'Second Thoughts');
  await page.getByRole('button', { name: 'Level up to 2' }).click();
  await expect(page.locator('.wizard')).toBeVisible();
  await confirmFirstAvailable(page, 'pf2e.level.2.class-feat');
  // Change the confirmed feat: the cascade prompt scopes to the pending level.
  const card = page.locator('[data-slot="pf2e.level.2.class-feat"]');
  await card.getByRole('button', { name: /change/i }).click();
  await expect(page.getByRole('dialog')).toContainText('Class feat (level 2)');
  await page.getByRole('button', { name: 'Clear and change' }).click();
  await expect(card.locator('.slot-confirmed-value')).toHaveCount(0);
  await confirmFirstAvailable(page, 'pf2e.level.2.class-feat');

  // Abandon: the dialog lists exactly the pending picks, then the sheet
  // is its clean level-1 self.
  await page.getByRole('button', { name: 'Abandon level 2' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Abandon level 2?');
  await expect(dialog).toContainText('Advance to level 2');
  await expect(dialog).toContainText('Class feat (level 2)');
  await expectSaneLayout(page);
  await page.getByRole('button', { name: 'Discard and go back' }).click();
  await expect(page.locator('.sheet-page')).toContainText('Fighter 1');
  await expect(page.getByRole('button', { name: 'Level up to 2' })).toBeVisible();
});

test('the crash: kill -9 mid-level-up, restart, resume with the old level showing everywhere', async ({
  page,
}) => {
  await finalizedFighter(page, 'Survivor');
  await page.getByRole('button', { name: 'Level up to 2' }).click();
  await expect(page.locator('.wizard')).toBeVisible();
  await confirmFirstAvailable(page, 'pf2e.level.2.class-feat');

  server.killNine();
  await server.start(server.port);
  await page.goto(`${server.url}/#/`);
  const entry = page.locator('.roster-entry', { hasText: 'Survivor' });
  await expect(entry).toContainText('Leveling up — resume');
  await expect(entry).toContainText('Fighter 1');
  await entry.locator('.roster-open').click();
  await expect(page.locator('.wizard')).toBeVisible();
  await expect(
    page.locator('[data-slot="pf2e.level.2.class-feat"] .slot-confirmed-value'),
  ).toBeVisible();
});

test('the fork first: cloning mid-level-up carries the pending level independently', async ({
  page,
}) => {
  await finalizedFighter(page, 'Forkbearer');
  await page.getByRole('button', { name: 'Level up to 2' }).click();
  await expect(page.locator('.wizard')).toBeVisible();
  await confirmFirstAvailable(page, 'pf2e.level.2.class-feat');
  await page.goto(`${server.url}/#/`);
  const entry = page.locator('.roster-entry', { hasText: 'Forkbearer' }).first();
  await entry.getByRole('button', { name: 'clone Forkbearer' }).click();
  await page.getByLabel(/name for the clone of/i).fill('Forkbearer B');
  await page.getByRole('button', { name: 'Clone', exact: true }).click();
  // The clone opens leveling, at the same spot, with the confirmed feat.
  await expect(page.locator('.wizard')).toBeVisible();
  await expect(
    page.locator('[data-slot="pf2e.level.2.class-feat"] .slot-confirmed-value'),
  ).toBeVisible();
  await expectSaneLayout(page);
});
