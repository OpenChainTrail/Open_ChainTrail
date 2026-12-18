import { beforeEach, expect, it } from "vitest";
import { CASE_WRITES, LAYOUT_WRITES, resetSaveStatus, saveStatus, trackSave } from "./saveStatus";

beforeEach(resetSaveStatus);

it("reports saving, then saved once every write finished", async () => {
  let finish!: () => void;
  const slow = trackSave(() => new Promise<void>((r) => (finish = r)));
  const fast = trackSave(async () => 1);
  expect(saveStatus().state).toBe("saving");
  await fast;
  expect(saveStatus().state).toBe("saving");
  finish();
  await slow;
  expect(saveStatus().state).toBe("saved");
});

it("reports a failed write with its message and passes the error on", async () => {
  await expect(trackSave(() => Promise.reject({ kind: "conflict", message: "changed in another window" }))).rejects.toMatchObject({
    kind: "conflict",
  });
  expect(saveStatus()).toMatchObject({ state: "failed", message: "changed in another window" });
});

it("covers the case writes and no reads", () => {
  expect(CASE_WRITES.has("case_annotate")).toBe(true);
  expect(CASE_WRITES.has("case_set_workspace")).toBe(true);
  expect(CASE_WRITES.has("case_get")).toBe(false);
  expect(CASE_WRITES.has("case_workspace")).toBe(false);
});

it("keeps a failure shown when a write started before it succeeds after it (audit LU-10)", async () => {
  let finishA!: () => void;
  const a = trackSave(() => new Promise<void>((r) => (finishA = r)));
  await expect(trackSave(() => Promise.reject(new Error("disk full")))).rejects.toThrow();
  expect(saveStatus().state).toBe("failed");
  finishA();
  await a;
  expect(saveStatus()).toMatchObject({ state: "failed", message: "disk full" });
  // A write started after the failure that succeeds clears it.
  await trackSave(async () => 1);
  expect(saveStatus().state).toBe("saved");
});

it("shows the failure again when the last to finish is older than it (audit LU-10)", async () => {
  let finishA!: () => void;
  const a = trackSave(() => new Promise<void>((r) => (finishA = r)));
  await expect(trackSave(() => Promise.reject(new Error("disk full")))).rejects.toThrow();
  let finishC!: () => void;
  const c = trackSave(() => new Promise<void>((r) => (finishC = r)));
  expect(saveStatus().state).toBe("saving");
  finishC();
  await c;
  finishA();
  await a;
  expect(saveStatus().state).toBe("saved");
});

it("keeps a failed note shown when only the layout is saved after it (audit UI-8)", async () => {
  expect(LAYOUT_WRITES.has("case_set_workspace") && !LAYOUT_WRITES.has("case_annotate")).toBe(true);
  await expect(trackSave(() => Promise.reject(new Error("disk full")))).rejects.toThrow();
  // The graph is touched: its layout is saved.
  await trackSave(async () => 1, false);
  expect(saveStatus()).toMatchObject({ state: "failed", message: "disk full" });
  // A content write that succeeds clears it.
  await trackSave(async () => 1);
  expect(saveStatus().state).toBe("saved");
});

it("clears a failed layout save on any later success (audit UI-8)", async () => {
  await expect(trackSave(() => Promise.reject(new Error("busy")), false)).rejects.toThrow();
  await trackSave(async () => 1, false);
  expect(saveStatus().state).toBe("saved");
  await expect(trackSave(() => Promise.reject(new Error("busy")), false)).rejects.toThrow();
  await trackSave(async () => 1);
  expect(saveStatus().state).toBe("saved");
});
