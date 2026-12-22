// The menu of a point in the Graph or the 3D view (ADR-0073): what lib/pointMenu.ts lists for
// it, at the place it was opened. A menu in the ARIA sense: arrows move through it, Enter or a
// click picks, Escape or a click beside it closes it, and the focus goes back where it was.

import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type Menu, type MenuItem, type PointAction, menuItems } from "../lib/pointMenu";
import { MARK_WORDS } from "../lib/workspace";

export function PointMenu({
  menu,
  at,
  name,
  on,
  onPick,
  onClose,
}: {
  menu: Menu;
  /** Where it was opened, in the window. */
  at: { x: number; y: number };
  /** The point's name, for the menu's own name. */
  name: string;
  /** The first item of this action has the focus on opening; else the first of all. */
  on?: PointAction;
  onPick: (item: MenuItem) => void;
  onClose: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const opener = useRef<Element | null>(document.activeElement);
  const [place, setPlace] = useState({ left: at.x, top: at.y });
  const items = menuItems(menu);

  // Inside the window, beside the place it was opened.
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const left = Math.max(8, Math.min(at.x + 4, window.innerWidth - r.width - 8));
    const top = Math.max(8, Math.min(at.y + 4, window.innerHeight - r.height - 8));
    setPlace({ left, top });
    (el.querySelector<HTMLElement>(`[data-action="${on}"]`) ?? el.querySelector<HTMLElement>("[role^=menuitem]"))?.focus();
  }, [at.x, at.y, on]);

  const close = () => {
    onClose();
    if (opener.current instanceof HTMLElement) opener.current.focus();
  };
  const closeRef = useRef(close);
  closeRef.current = close;
  // A click or a touch anywhere else closes it.
  useEffect(() => {
    const away = (e: PointerEvent) => {
      if (box.current && !box.current.contains(e.target as Node)) closeRef.current();
    };
    document.addEventListener("pointerdown", away, true);
    return () => document.removeEventListener("pointerdown", away, true);
  }, []);

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const all = [...(box.current?.querySelectorAll<HTMLElement>("[role^=menuitem]") ?? [])];
    const at = all.indexOf(document.activeElement as HTMLElement);
    const to = (i: number) => all[(i + all.length) % all.length]?.focus();
    if (e.key === "ArrowDown") to(at + 1);
    else if (e.key === "ArrowUp") to(at - 1);
    else if (e.key === "Home") to(0);
    else if (e.key === "End") to(all.length - 1);
    else if (e.key === "Escape" || e.key === "Tab") close();
    else return;
    e.preventDefault();
    e.stopPropagation();
  };

  // Closed first, the focus back on the view: an action that moves it (to a finding's form) then can.
  const pick = (item: MenuItem) => {
    close();
    onPick(item);
  };
  let k = 0;
  return (
    <div
      ref={box}
      className="point-menu"
      role="menu"
      aria-label={`What to do with ${name}`}
      style={{ left: place.left, top: place.top }}
      onKeyDown={onKeyDown}
    >
      <p className="point-menu-name" aria-hidden="true">
        {name}
      </p>
      {menu.map((group, g) => (
        <div key={g} role="group" className="point-menu-group">
          {g > 0 && <div role="separator" className="point-menu-rule" />}
          {group.map((item) => {
            const key = `${item.action}-${item.colour ?? ""}-${k++}`;
            const body = (
              <>
                {item.colour && <span className={`mark-dot mark-${item.colour}`} aria-hidden="true" />}
                {item.label}
              </>
            );
            if (item.href)
              return (
                <a key={key} role="menuitem" data-action={item.action} tabIndex={-1} href={item.href} title={item.title} onClick={() => onClose()}>
                  {body}
                </a>
              );
            return (
              <button
                key={key}
                type="button"
                role={item.colour ? "menuitemradio" : "menuitem"}
                data-action={item.action}
                aria-checked={item.colour ? Boolean(item.checked) : undefined}
                tabIndex={-1}
                title={item.title ?? (item.colour ? `Your own mark, in ${MARK_WORDS[item.colour].toLowerCase()}: it says only what you mean by it` : undefined)}
                onClick={() => pick(item)}
              >
                {body}
              </button>
            );
          })}
        </div>
      ))}
      {items.length === 0 && <p className="small muted">Nothing to do here.</p>}
    </div>
  );
}
