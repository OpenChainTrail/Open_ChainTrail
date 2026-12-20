import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource/atkinson-hyperlegible-next/400.css";
import "@fontsource/atkinson-hyperlegible-next/600.css";
import "@fontsource/atkinson-hyperlegible-next/700.css";
import "@fontsource/atkinson-hyperlegible-mono/400.css";
import "./styles.css";
import { App } from "./App";
import { captureToken } from "./api/client";
import { watchLinks } from "./lib/linkIntent";
import { startTheme } from "./lib/theme";

captureToken();
// Before the first paint: the theme chosen in Settings, or the system's.
startTheme();
// A trace link starts by itself only where it was clicked in this window (`lib/linkIntent.ts`).
watchLinks();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
