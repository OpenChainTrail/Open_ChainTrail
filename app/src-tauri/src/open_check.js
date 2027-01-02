// The check of an installed app (open_check.rs): put into the page only when the program was
// started with --open-check. It does what a person does first, by the same buttons, and says
// each step it saw done; the program writes them down. Nothing here runs otherwise.
(() => {
  const { traceLink, saved: files } = window.__OPEN_CHECK__;
  const say = (payload) => window.__TAURI_INTERNALS__.invoke("plugin:event|emit", { event: "open-check", payload });
  const fail = (why) => say({ failed: String(why) });
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  window.addEventListener("error", (e) => fail(`an error in the page: ${e.message}`));
  window.addEventListener("unhandledrejection", (e) => fail(`an error in the page: ${e.reason?.message ?? e.reason}`));

  // Waits for `find` to give something; the program itself ends a check that takes too long.
  let waiting = "the page";
  const until = async (what, find) => {
    waiting = what;
    for (;;) {
      const found = find();
      if (found) return found;
      await sleep(100);
    }
  };
  // Seen by a person: it has a size and is inside the window.
  const seen = (el) => {
    const r = el?.getBoundingClientRect();
    return r && r.width > 20 && r.height > 8 && r.top < innerHeight && r.left < innerWidth ? el : null;
  };
  // Something is on the canvas: an empty one has the right size too.
  const drawn = (canvas) => {
    if (canvas.width < 100 || canvas.height < 100) return false;
    const pixels = canvas.getContext("2d")?.getImageData(0, 0, canvas.width, canvas.height).data ?? [];
    let inked = 0;
    for (let i = 3; i < pixels.length; i += 4) if (pixels[i] > 0) inked += 1;
    return inked > 2000;
  };
  const named = (selector, name) => [...document.querySelectorAll(selector)].find((el) => el.textContent.trim() === name);
  const painted = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  // A step is said once the window has drawn it; then a moment, so a picture can be taken.
  const step = async (name) => {
    waiting = `the window to draw ${name}`;
    await painted();
    await say({ step: name });
    await sleep(1500);
  };
  const saved = async (button, ending) => {
    document.querySelector(".export-menu > summary").click();
    (await until(`the button "${button}"`, () => seen(named(".export-menu button", button)))).click();
    await until(`the saved ${ending} report`, () => files.some((name) => name.endsWith(`.${ending}`)));
    await step(`a saved report (${ending})`);
  };

  const run = async () => {
    await until("the start page", () => seen(named("h1", "Where did the money go?")));
    await document.fonts.ready;
    await step("the start page");
    location.hash = traceLink;
    await until("the stored trace", () => seen(document.querySelector(".export-menu > summary")));
    await until("the trace's Story", () => seen(document.querySelector(".story-answer")));
    await step("a stored trace");
    (await until('the button "Open the full graph"', () => seen(named("button", "Open the full graph")))).click();
    await until("the graph to be drawn", () => [...document.querySelectorAll("canvas")].some((c) => seen(c) && drawn(c)));
    await step("its graph");
    await saved("Save report (HTML)", "html");
    await saved("Save full report (PDF)", "pdf");
    await say("done");
  };
  setInterval(() => say({ waiting }), 2000);
  window.addEventListener("DOMContentLoaded", () => run().catch((e) => fail(e?.message ?? e)));
})();
