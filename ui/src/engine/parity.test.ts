// @vitest-environment node
// WASM <-> native parity smoke: the browser copy of the engine, run on the
// committed fixture logs, must reproduce byte-for-byte the sheets the
// native engine derived (checks/fixtures/*.sheet.json, asserted native-side
// by checks/replay.rs).
import { mkdirSync, writeFileSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import {
  initEngine,
  project,
  selectSystem,
  editPreview,
  clearPreview,
} from "./index";
import { TestServer } from "../../e2e/server";
import type {
  DecisionInput,
  EditView,
  EditOutcome,
  Decision,
  SheetView,
} from "./index";

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = join(here, "../../../checks/fixtures");
const wasmBytes = readFileSync(join(here, "pkg/wasm_bg.wasm"));

// serde writes an absent Option as JSON null; the wasm boundary surfaces it
// as undefined. Same value, different spelling — canonicalize both sides.
function normalize(value: unknown): unknown {
  return JSON.parse(
    JSON.stringify(value, (_key, v: unknown) => v ?? undefined) ?? "null",
  ) as unknown;
}

// A stale committed binary is caught here, not by a byte comparison (the
// binary embeds environment-dependent bytes): every fixture of both games
// must project, and the 5.5e set includes logs that use every slot the
// dice slice added (the choice, the die, the roll history).
const cases: [string, string][] = [
  ["pf2e", "sylvenne-3"],
  ["pf2e", "torvald"],
  ["pf2e", "elyse"],
  ["pf2e", "krivvy"],
  ["dnd5e", "brannock"],
  ["dnd5e", "brannock-3"],
  ["dnd5e", "nell-gold"],
  ["dnd5e", "ysolde"],
  ["dnd5e", "ysolde-3"],
];

describe("wasm/native parity", () => {
  for (const [system, name] of cases) {
    it(`replays ${name} to the native sheet`, async () => {
      await initEngine(wasmBytes);
      // A test may name a system; shipped source only ever relays the
      // campaign view's id.
      selectSystem(system);
      const log = JSON.parse(
        readFileSync(join(fixtures, `${name}.log.json`), "utf8"),
      ) as Decision[];
      const expected = JSON.parse(
        readFileSync(join(fixtures, `${name}.sheet.json`), "utf8"),
      ) as SheetView;
      const projection = project(log);
      expect(normalize(projection.sheet)).toEqual(normalize(expected));
      expect(projection.can_finalize).toBe(true);
    });
  }
});

describe("revision WASM contract", () => {
  it("reopens and validates each level and previews the real cascade", async () => {
    const { engineRequest, editPreview } = await import("./index");
    await initEngine(wasmBytes);
    selectSystem("dnd5e");
    const log = JSON.parse(
      readFileSync(join(fixtures, "brannock-3.log.json"), "utf8"),
    ) as Decision[];
    expect(engineRequest({ request: "validate_levels", log })).toEqual({
      response: "valid",
    });
    const cut = engineRequest({ request: "reopen", log, level: 1 });
    expect(cut.response).toBe("reopened");
    if (cut.response !== "reopened") throw new Error("expected reopened log");
    expect(cut.log.length).toBeLessThan(log.length);
    expect(cut.log).toEqual(log.slice(0, cut.log.length));
    const changed = editPreview(cut.log, [
      {
        id: "revision-name",
        slot: "dnd5e.details.name",
        selection: { kind: "text", value: "New name" },
        source: "player",
      },
    ]);
    expect(changed.sheet.name).toBe("New name");
    const incomplete = cut.log
      .filter((d) => d.slot !== "dnd5e.details.name")
      .map((d, order) => ({ ...d, order }));
    expect(
      engineRequest({ request: "validate_levels", log: incomplete }).response,
    ).toBe("error");
  });
});

// The real native server is the authority; compare the complete browser
// projection (including checklist, derived values and cleared choices).
describe("revision server/WASM parity", () => {
  for (const [system, name, slot, option] of [
    ["pf2e", "sylvenne-3", "pf2e.ancestry", "ancestry.dwarf"],
    ["dnd5e", "brannock-3", "dnd5e.background", "background.sage"],
  ] as const) {
    it(`matches dependent cascade and checklist for ${system}`, async () => {
      await initEngine(wasmBytes);
      selectSystem(system);
      const server = new TestServer();
      const log = JSON.parse(
        readFileSync(join(fixtures, `${name}.log.json`), "utf8"),
      ) as Decision[];
      const sheet = JSON.parse(
        readFileSync(join(fixtures, `${name}.sheet.json`), "utf8"),
      ) as SheetView;
      const manifest = JSON.parse(
        readFileSync(
          join(here, `../../../rules-data/${system}/manifest.json`),
          "utf8",
        ),
      ) as { version: string };
      writeFileSync(
        join(server.dataDir, "campaign.json"),
        JSON.stringify({ schema_version: 1, system }),
      );
      mkdirSync(join(server.dataDir, "characters"));
      writeFileSync(
        join(server.dataDir, "characters/parity.json"),
        JSON.stringify({
          schema_version: 6,
          id: "parity",
          system,
          rules_version: manifest.version,
          state: "finalized",
          current_step: "details",
          draft_version: 1,
          finalized_through: log.length,
          log,
          sheet,
        }),
      );
      await server.start();
      try {
        const url = `${server.url}/api/characters/parity/edits`;
        let view = (await (await fetch(url)).json()) as EditView;
        const send = async (operation_id: string, action: unknown) => {
          const response = await fetch(url, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              operation_id,
              version: view.version,
              session: view.session,
              action,
            }),
          });
          const result = (await response.json()) as EditOutcome;
          expect(response.status, JSON.stringify(result)).toBe(200);
          view = result.view;
        };
        await send("start", { kind: "start", level: 1 });
        const working = view.draft!.log;
        const preview = clearPreview(working, slot);
        expect(preview.cleared.length).toBeGreaterThan(0);
        const candidate: DecisionInput = {
          id: "parent-change",
          slot,
          selection: { kind: "option", value: option },
          source: "player",
        };
        const expected = editPreview(working, [candidate]);
        await send(candidate.id, { kind: "confirm", decision: candidate });
        expect(normalize(view.draft!.projection)).toEqual(normalize(expected));
        expect(normalize(view.candidate)).toEqual(normalize(expected.sheet));
        expect(view.deltas.length).toBeGreaterThan(0);
        const clearing = clearPreview(view.draft!.log, slot);
        await send("clear-parent", { kind: "clear", slot });
        for (const removed of clearing.cleared)
          expect(view.draft!.log.some((d) => d.slot === removed.slot)).toBe(
            false,
          );
        expect(view.draft!.log.some((d) => d.slot === slot)).toBe(false);
        expect(normalize(project(view.draft!.log))).toEqual(
          normalize(view.draft!.projection),
        );
      } finally {
        await server.stop();
      }
    }, 30000);
  }
});
