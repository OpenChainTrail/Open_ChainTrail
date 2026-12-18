// The 3D scene as a picture for a report (ADR-0058). The scene needs three.js and WebGL, so it
// is loaded and drawn only when a report is saved, and a computer that cannot draw it gets the
// report without it: the picture is display only, the graph and the tables say everything.

import type { AnyTrace } from "./graph";
import { toTrace } from "./model";
import type { ScenePicture } from "./report";

export async function scenePicture(view: AnyTrace): Promise<ScenePicture | null> {
  if (typeof document === "undefined") return null;
  try {
    const { scenePng } = await import("../components/Scene3D");
    return await scenePng(toTrace(view));
  } catch {
    return null;
  }
}
