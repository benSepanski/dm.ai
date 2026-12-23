// The spec's user stories, driven through the real server and browser.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, test, type Page } from '@playwright/test';
import { expectSaneLayout } from './layout';
import { TestServer } from './server';

const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
const json = (path: string): unknown => JSON.parse(readFileSync(join(root, path), 'utf8'));

async function serve(system: string, name: string): Promise<TestServer> {
  const server = new TestServer();
  const log = json(`checks/fixtures/${name}.log.json`) as unknown[];
  const manifest = json(`rules-data/${system}/manifest.json`) as { version: string };
  writeFileSync(
    join(server.dataDir, 'campaign.json'),
    JSON.stringify({ schema_version: 1, system }),
  );
  mkdirSync(join(server.dataDir, 'characters'));
  writeFileSync(
    join(server.dataDir, 'characters/hero.json'),
    JSON.stringify({
      schema_version: 6,
      id: 'hero',
      system,
      rules_version: manifest.version,
      state: 'finalized',
      current_step: 'details',
      draft_version: 1,
      finalized_through: log.length,
      log,
      sheet: json(`checks/fixtures/${name}.sheet.json`),
    }),
  );
  await server.start();
  return server;
}

function row(page: Page, section: string, label: string) {
  return page
    .locator('.sheet-section')
    .filter({ has: page.getByRole('heading', { name: section, exact: true }) })
    .locator('.sheet-entry')
    .filter({ has: page.locator('dt', { hasText: new RegExp(`^${label}[+−]?$`) }) });
}
const value = (page: Page, section: string, label: string) =>
  row(page, section, label).locator('.sheet-value').innerText();

async function openMenu(page: Page) {
  await page.getByRole('button', { name: 'DM menu', exact: true }).click();
  await expect(page.getByRole('heading', { name: /^DM menu/ })).toBeVisible();
}
async function begin(page: Page, name: string, reason: string) {
  await page.getByRole('button', { name: 'Add DM ability' }).click();
  await page.getByLabel('Name', { exact: true }).fill(name);
  await page.getByLabel('Reason', { exact: true }).fill(reason);
}
async function modify(page: Page, target: string, amount: string, situation?: string) {
  await page.getByRole('button', { name: 'Add a modifier' }).click();
  const last = page.locator('.dm-modifier').last();
  await last.getByLabel('Value').selectOption({ label: target });
  await last.getByLabel('Amount').fill(amount);
  if (situation !== undefined) {
    await last.getByLabel('Applies').selectOption('situation');
    await last.getByLabel('Situation', { exact: true }).fill(situation);
  }
}
async function save(page: Page, button = 'Save') {
  await expectSaneLayout(page);
  await page.getByRole('button', { name: button, exact: true }).click();
  await expect(page.getByRole('status')).toContainText('Recorded');
  await expectSaneLayout(page);
}
const back = (page: Page) => page.getByRole('button', { name: '← Sheet' }).click();

for (const width of [375, 768, 1440]) {
  test(`a boon, a situational trick, a correction and a removal at ${width}`, async ({ page }) => {
    const s = await serve('dnd5e', 'ysolde-3');
    await page.setViewportSize({ width, height: 812 });
    try {
      await page.goto(`${s.url}/#/c/hero/sheet`);
      const strength = await value(page, 'Ability Scores', 'Strength');
      const athletics = await value(page, 'Skills', 'Athletics');
      await openMenu(page);
      await expectSaneLayout(page);
      await begin(page, 'Giant’s Blood', 'Drank from the horn');
      await modify(page, 'Strength', '+20');
      const shown = page.getByRole('region', { name: 'What will change' });
      await expect(shown).toContainText('Athletics');
      await save(page);

      await begin(page, 'Cliffborn', 'Raised on the crags');
      await modify(page, 'Athletics', '+2', 'when climbing');
      await expect(shown).toContainText('No number on the sheet will change');
      await save(page);

      // A mistake: +20 should have been +2.
      await page.getByRole('button', { name: 'Edit Giant’s Blood' }).click();
      await page.getByLabel('Amount').fill('+2');
      await page.getByLabel('Reason for the change').fill('typo');
      await save(page);
      await back(page);

      await expect(row(page, 'Ability Scores', 'Strength').getByText('DM', { exact: true })).toBeVisible();
      expect(await value(page, 'Ability Scores', 'Strength')).not.toBe(strength);
      const climbing = row(page, 'Skills', 'Athletics');
      await expect(climbing.getByText('+2 when climbing (Cliffborn)')).toBeVisible();
      await climbing.getByRole('button', { name: 'breakdown for Athletics' }).click();
      await expect(climbing.getByText('DM: +2 Strength (Giant’s Blood)')).toBeVisible();
      await expect(page.getByText('Drank from the horn')).toHaveCount(0);
      await expectSaneLayout(page);

      await openMenu(page);
      await page.getByRole('button', { name: 'Remove Giant’s Blood' }).click();
      await page.getByLabel('Reason for removing it').fill('The horn cracked');
      await save(page, 'Remove ability');
      await back(page);
      await expect(row(page, 'Ability Scores', 'Strength').locator('.sheet-value')).toHaveText(strength);
      expect(await value(page, 'Skills', 'Athletics')).toBe(athletics);

      await page.getByRole('button', { name: 'Change history' }).click();
      const entries = page.locator('.revision-history li');
      await expect(entries.nth(0)).toContainText('DM ability removed: Giant’s Blood');
      await expect(entries.nth(0)).toContainText('The horn cracked');
      await expect(entries.nth(1)).toContainText('typo');
      await expect(entries.nth(3)).toContainText('DM ability added: Giant’s Blood');
      await entries.nth(1).getByRole('button').click();
      const detail = page.locator('.revision-history article');
      await expect(detail).toContainText('+20 Strength');
      await expect(detail).toContainText('+2 Strength');
      await expectSaneLayout(page);
    } finally {
      await s.stop();
    }
  });
}

test('borrowed magic says what is calculated, survives a level-up and adds no choices', async ({
  page,
}) => {
  const s = await serve('pf2e', 'torvald');
  try {
    await page.goto(`${s.url}/#/c/hero/sheet`);
    const arcana = await value(page, 'Skills', 'Arcana');
    await openMenu(page);
    await begin(page, 'Borrowed magic', 'A pact at the standing stones');
    const find = page.getByLabel('Find something to grant');
    for (const [query, name] of [
      ['arcana', /^Grant Arcana/],
      ['cantrip expansion', /^Grant Cantrip Expansion/],
      ['shield', /^Grant Shield$/],
    ] as const) {
      await find.fill(query);
      await page.getByRole('button', { name }).first().click();
    }
    await expect(page.getByText('Shown as text; the app calculates nothing for it.').first()).toBeVisible();
    await save(page);
    await expect(page.getByTestId('dm-ability')).toContainText('(as text)');

    // The menu says when something is both chosen and granted.
    await begin(page, 'Again', 'Already has it');
    await find.fill('sudden charge');
    await page.getByRole('button', { name: 'Grant Sudden Charge' }).click();
    await expect(page.getByRole('region', { name: 'What will change' })).toContainText('already chosen, counts once');
    await page.getByRole('button', { name: 'Cancel' }).click();
    await back(page);
    expect(await value(page, 'Skills', 'Arcana')).not.toBe(arcana);

    await page.getByRole('button', { name: 'Level up to 2' }).click();
    await expect(page.locator('.wizard')).toBeVisible();
    // Named where it is part of a value, never listed as something gained.
    await expect(page.locator('.level-gains')).toContainText('DM: Arcana training (Borrowed magic)');
    await expect(page.locator('.level-gains')).not.toContainText('DM abilities');
    await expect(page.locator('.wizard-side')).toContainText('Borrowed magic');
    await expect(page.locator('.wizard').getByRole('button', { name: /DM/ })).toHaveCount(0);
    // The menu still reads, and says why it cannot change anything.
    await page.goto(`${s.url}/#/c/hero/dm`);
    await expect(page.getByRole('alert')).toContainText('level-up is in progress');
    await expect(page.getByTestId('dm-ability')).toContainText('A pact at the standing stones');
    await expect(page.getByRole('button', { name: 'Add DM ability' })).toHaveCount(0);
  } finally {
    await s.stop();
  }
});

test('an open revision blocks changes until it is canceled', async ({ page }) => {
  const s = await serve('pf2e', 'torvald');
  try {
    await page.goto(`${s.url}/#/c/hero/edit`);
    await page.getByRole('button', { name: 'Edit creation' }).click();
    await page.getByRole('button', { name: 'Reopen and continue' }).click();
    await expect(page.locator('.wizard')).toBeVisible();
    await expect(page.getByRole('button', { name: /DM/ })).toHaveCount(0);
    await page.getByRole('button', { name: '← Playable sheet' }).click();
    await openMenu(page);
    await expect(page.getByRole('alert')).toContainText('build revision is open');
    await back(page);
    await page.getByRole('button', { name: 'Resume revision' }).click();
    await page.getByRole('button', { name: 'Cancel revision', exact: true }).click();
    await page.getByRole('button', { name: 'Cancel and keep history' }).click();
    await openMenu(page);
    await begin(page, 'Withered Hand', 'Touched the idol');
    await modify(page, 'Attack rolls', '-1');
    await save(page);
  } finally {
    await s.stop();
  }
});

test('two tabs: the second save stops, keeps the form, then both abilities stand', async ({
  page,
  context,
}) => {
  const s = await serve('dnd5e', 'ysolde-3');
  try {
    const other = await context.newPage();
    for (const tab of [page, other]) {
      await tab.goto(`${s.url}/#/c/hero/dm`);
      await tab.getByRole('button', { name: 'Add DM ability' }).waitFor();
    }
    await begin(other, 'Second', 'later tab');
    await modify(other, 'Speed', '+5');
    await begin(page, 'First', 'earlier tab');
    await save(page);
    await other.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(other.getByRole('alert')).toBeVisible();
    await expect(other.getByTestId('dm-ability')).toContainText('First');
    await expect(other.getByLabel('Reason', { exact: true })).toHaveValue('later tab');
    await save(other);
    await expect(other.getByTestId('dm-ability')).toHaveCount(2);
  } finally {
    await s.stop();
  }
});

test('an ability can be given by keyboard alone', async ({ page }) => {
  const s = await serve('dnd5e', 'ysolde-3');
  const tabTo = async (label: string | RegExp, role: 'button' | 'textbox' | 'combobox') => {
    const target = page.getByRole(role, { name: label, exact: typeof label === 'string' });
    for (let i = 0; i < 80; i += 1) {
      if (await target.evaluate((el) => el === document.activeElement)) return;
      await page.keyboard.press('Tab');
    }
    throw new Error(`could not reach ${String(label)}`);
  };
  try {
    await page.goto(`${s.url}/#/c/hero/dm`);
    await page.getByRole('button', { name: 'Add DM ability' }).waitFor();
    await tabTo('Add DM ability', 'button');
    await page.keyboard.press('Enter');
    await expect(page.getByRole('heading', { name: 'New DM ability' })).toBeFocused();
    await tabTo('Name', 'textbox');
    await page.keyboard.type('Fleet');
    await tabTo('Reason', 'textbox');
    await page.keyboard.type('Won the race');
    await tabTo('Add a modifier', 'button');
    await page.keyboard.press('Enter');
    await page.keyboard.press('Shift+Tab');
    await tabTo('Value', 'combobox');
    await page.keyboard.type('Speed');
    await tabTo('Amount', 'textbox');
    await page.keyboard.type('+10');
    await tabTo('Save', 'button');
    await page.keyboard.press('Enter');
    await expect(page.getByRole('status')).toContainText('Recorded');
    await expect(page.getByTestId('dm-ability')).toContainText('+10 Speed');
    await expect(page.getByRole('button', { name: 'Add DM ability' })).toBeFocused();
  } finally {
    await s.stop();
  }
});
