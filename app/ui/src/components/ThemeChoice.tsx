// Settings' "Appearance": light, dark, or as the system says (`lib/theme.ts`). Display only.

import { useId } from "react";
import { THEME_CHOICES, useThemeChoice } from "../lib/theme";

export function ThemeSection() {
  const [choice, setChoice] = useThemeChoice();
  const title = useId();
  return (
    <section className="panel" style={{ display: "grid", gap: 10 }} aria-labelledby={title} id="appearance">
      <h2 id={title}>Appearance</h2>
      <div className="theme-choice" role="radiogroup" aria-labelledby={title}>
        {THEME_CHOICES.map((c) => (
          <label key={c.value} className={choice === c.value ? "chosen" : undefined}>
            <input type="radio" name="theme" value={c.value} checked={choice === c.value} onChange={() => setChoice(c.value)} />
            <span>{c.name}</span>
          </label>
        ))}
      </div>
      <p className="muted small">River, Route and 3D are drawn on a night sky in the dark theme and on the page in the light one.</p>
    </section>
  );
}
