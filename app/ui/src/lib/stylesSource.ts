// The app's styles as one text, for the tests that read them: the files `styles.css` imports, in its order.

import order from "../styles.css?raw";

const files = import.meta.glob<string>("../styles/*.css", { query: "?raw", import: "default", eager: true });

export default [...order.matchAll(/^@import "\.\/(styles\/.+)";$/gm)]
  .map((m) => {
    const part = files[`../${m[1]}`];
    if (part === undefined) throw new Error(`styles.css imports ${m[1]}, which is not there`);
    return part;
  })
  .join("\n");
