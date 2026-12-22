import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { test, expect, type Page } from "@playwright/test";
import { TestServer } from "./server";
import { expectSaneLayout } from "./layout";
import { gotoStep, slot } from "./helpers";
const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
function fixture(system: string, name: string) {
  const server = new TestServer();
  const read = (path: string) =>
    JSON.parse(readFileSync(join(root, path), "utf8")) as Record<
      string,
      unknown
    >;
  const log = read(`checks/fixtures/${name}.log.json`) as unknown as unknown[];
  const sheet = read(`checks/fixtures/${name}.sheet.json`);
  writeFileSync(
    join(server.dataDir, "campaign.json"),
    JSON.stringify({ schema_version: 1, system }),
  );
  mkdirSync(join(server.dataDir, "characters"));
  writeFileSync(
    join(server.dataDir, "characters/editor.json"),
    JSON.stringify({
      schema_version: 6,
      id: "editor",
      system,
      rules_version: read(`rules-data/${system}/manifest.json`)["version"],
      state: "finalized",
      current_step: "details",
      draft_version: 1,
      finalized_through: log.length,
      log,
      sheet,
    }),
  );
  return server;
}
async function changeName(page: Page, name: string) {
  await gotoStep(page, "Details");
  const card = slot(page, "pf2e.details.name");
  await card.getByRole("button", { name: "Change…" }).click();
  await page.getByRole("button", { name: "Clear and change" }).click();
  await card.getByRole("textbox").fill(name);
  await card.getByRole("button", { name: /Confirm/ }).click();
  await expect(card.locator(".slot-confirmed-value")).toContainText(name);
}
for (const width of [375, 768, 1440]) {
  test(`details and staged revision retain baseline, resume, apply, and history at ${width}`, async ({
    page,
  }) => {
    const s = fixture("pf2e", "torvald");
    await s.start();
    await page.setViewportSize({ width, height: 812 });
    try {
      await page.goto(`${s.url}/#/c/editor/sheet`);
      await page
        .getByRole("button", { name: "Edit character", exact: true })
        .click();
      await page
        .getByRole("button", { name: "Edit details", exact: true })
        .click();
      await page.getByLabel("Name", { exact: true }).fill("Torvald Corrected");
      await page.getByRole("button", { name: "Save details" }).click();
      await expect(
        page
          .getByRole("heading", { name: "Torvald Corrected", exact: true })
          .first(),
      ).toBeVisible();
      await expectSaneLayout(page);
      await page
        .getByRole("button", { name: "Edit character", exact: true })
        .click();
      await page
        .getByRole("button", { name: "Edit creation", exact: true })
        .click();
      await page.getByRole("button", { name: "Reopen and continue" }).click();
      await changeName(page, "Working Torvald");
      await page.getByRole("button", { name: "← Playable sheet" }).click();
      await expect(
        page.getByRole("heading", { name: "Torvald Corrected", exact: true }),
      ).toBeVisible();
      await expect(
        page.getByText(
          "Revision in progress. This is your playable baseline until the changes are applied.",
        ),
      ).toBeVisible();
      await page.getByRole("button", { name: "Resume revision" }).click();
      await page.reload();
      await expect(
        slot(page, "pf2e.details.name").locator(".slot-confirmed-value"),
      ).toContainText("Working Torvald");
      await page
        .getByRole("button", { name: "Review changes", exact: true })
        .click();
      await page
        .getByLabel("Reason for this correction")
        .fill("Correcting a recorded name");
      await expectSaneLayout(page);
      await page
        .getByRole("button", { name: "Apply changes", exact: true })
        .click();
      await expect(
        page.getByRole("heading", { name: "Working Torvald", exact: true }),
      ).toBeVisible();
      await page.getByRole("button", { name: "Change history" }).click();
      await page.getByRole("button", { name: /^applied ·/ }).click();
      await expect(
        page.getByRole("heading", { name: "Confirmed operations" }),
      ).toBeVisible();
      await expectSaneLayout(page);
    } finally {
      await s.stop();
    }
  });
}

test("early level preview names later choices and cancellation preserves recorded dice", async ({
  page,
}) => {
  const s = fixture("dnd5e", "ysolde-3");
  await s.start();
  await page.setViewportSize({ width: 375, height: 812 });
  try {
    await page.goto(`${s.url}/#/c/editor/edit`);
    await page
      .getByRole("button", { name: "Edit level 2", exact: true })
      .click();
    await expect(
      page.getByRole("dialog", { name: "Reopen level preview" }),
    ).toContainText("Level 3");
    await expect(
      page.getByRole("dialog", { name: "Reopen level preview" }),
    ).toContainText("Champion");
    await page.getByRole("button", { name: "Reopen and continue" }).click();
    await page
      .getByText("Previous choices and recorded dice", { exact: true })
      .click();
    await page
      .getByRole("button", { name: "Show recorded dice", exact: true })
      .click();
    await expect(page.locator(".saved-roll")).not.toHaveCount(0);
    await expectSaneLayout(page);
    await page
      .getByRole("button", { name: "Cancel revision", exact: true })
      .click();
    await page.getByRole("button", { name: "Cancel and keep history" }).click();
    await page.getByRole("button", { name: "Change history" }).click();
    await page.getByRole("button", { name: /^canceled ·/ }).click();
    await expect(
      page.getByRole("heading", { name: "Confirmed operations" }),
    ).toBeVisible();
    await expectSaneLayout(page);
  } finally {
    await s.stop();
  }
});

async function keyboardActivate(page: Page, name: string) {
  const target = page.getByRole("button", { name, exact: true });
  for (let i = 0; i < 100; i++) {
    if (await target.evaluate((el) => el === document.activeElement)) {
      await page.keyboard.press("Enter");
      return;
    }
    await page.keyboard.press("Tab");
  }
  throw new Error(`Could not reach ${name} by keyboard`);
}
test("details and revision confirmation are usable by keyboard", async ({
  page,
}) => {
  const s = fixture("pf2e", "torvald");
  await s.start();
  try {
    await page.goto(`${s.url}/#/c/editor/edit`);
    await keyboardActivate(page, "Edit details");
    await expect(page.getByLabel("Character concept", { exact: true })).toBeFocused();
    await page.keyboard.press("Tab");
    await expect(page.getByLabel("Name", { exact: true })).toBeFocused();
    await page.keyboard.press("ControlOrMeta+A");
    await page.keyboard.type("Keyboard Torvald");
    await keyboardActivate(page, "Save details");
    await expect(
      page.getByRole("heading", { name: "Keyboard Torvald", exact: true }),
    ).toBeVisible();
    await keyboardActivate(page, "Edit character");
    await keyboardActivate(page, "Edit creation");
    await expect(
      page.getByRole("dialog", { name: "Reopen level preview" }),
    ).toBeFocused();
    await keyboardActivate(page, "Reopen and continue");
    await keyboardActivate(page, "Cancel revision");
    await expect(
      page.getByRole("dialog", { name: "Cancel revision preview" }),
    ).toBeFocused();
    await keyboardActivate(page, "Cancel and keep history");
    await expect(
      page.getByRole("heading", { name: "Keyboard Torvald", exact: true }),
    ).toBeVisible();
  } finally {
    await s.stop();
  }
});
