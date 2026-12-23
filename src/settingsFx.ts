// New feel for the settings controls: it dresses up what settingsWindow.ts draws, without changing how settings are saved.

const page = document.getElementById("page")!; // everything we dress lives in here
const last = new Map<string, string>(); // what each control looked like before the page was redrawn
let menu: HTMLElement | null = null; // the open drop-down list, if any

// Close the open list.
function closeMenu(): void {
  menu?.remove(); // take it off the page
  menu = null; // nothing is open now
}

// A name for a control that stays the same across redraws.
function keyOf(el: Element): string {
  const title = document.getElementById("page-title")?.textContent; // which page
  return `${title}/${el.closest(".row")?.firstElementChild?.firstElementChild?.textContent}`; // which row
}

// Open our own list under a drop-down button.
function openMenu(button: HTMLButtonElement, select: HTMLSelectElement): void {
  closeMenu(); // only one list at a time
  menu = document.createElement("div"); // the floating list
  menu.className = "fx-menu"; // its look
  menu.setAttribute("role", "listbox"); // tell screen readers what it is
  for (const option of select.options) { // one line per choice
    const item = document.createElement("button"); // the line
    item.type = "button"; // a plain button
    item.textContent = option.label; // its words
    item.setAttribute("role", "option"); // it is a choice
    item.setAttribute("aria-selected", String(option.value === select.value)); // mark the chosen one
    item.addEventListener("click", () => { // picked
      closeMenu(); // hide the list
      select.value = option.value; // put the value in the real (hidden) select
      button.textContent = option.label; // show it on the button
      select.dispatchEvent(new Event("change")); // the normal save code runs
    });
    menu.append(item); // add the line
  }
  menu.addEventListener("keydown", (e) => { // keyboard inside the list
    if (e.key === "Escape") { closeMenu(); button.focus(); } // leave without choosing
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return; // only arrows move
    e.preventDefault(); // do not scroll the page
    const items = [...menu!.children] as HTMLElement[]; // all lines
    const at = items.indexOf(document.activeElement as HTMLElement); // where we are
    items[(at + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length].focus(); // next line, wrapping
  });
  document.body.append(menu); // on top of everything
  const r = button.getBoundingClientRect(); // where the button is
  const h = menu.offsetHeight; // how tall the list is
  const up = r.bottom + h + 8 > innerHeight && r.top > h + 8; // no room below: open upwards
  menu.style.top = `${up ? r.top - h - 6 : r.bottom + 6}px`; // vertical place
  menu.style.right = `${document.documentElement.clientWidth - r.right}px`; // right edges line up
  menu.style.minWidth = `${r.width}px`; // never narrower than the button
  (menu.querySelector('[aria-selected="true"]') as HTMLElement | null)?.focus(); // start on the chosen line
}

// Dress every control that is not dressed yet.
function dress(): void {
  for (const select of page.querySelectorAll<HTMLSelectElement>("select:not([data-fx])")) { // drop-downs
    select.dataset.fx = "1"; // done once
    const button = document.createElement("button"); // our button
    button.type = "button"; // plain button
    button.className = "fx-select"; // its look
    button.setAttribute("aria-haspopup", "listbox"); // it opens a list
    button.textContent = select.selectedOptions[0]?.label ?? ""; // the chosen words
    button.addEventListener("click", () => (menu ? closeMenu() : openMenu(button, select))); // open or close
    select.hidden = true; // keep the real one for saving, but unseen
    select.after(button); // show ours
  }
  for (const input of page.querySelectorAll<HTMLInputElement>('input[type="range"]:not([data-fx])')) { // sliders
    input.dataset.fx = "1"; // done once
    const fill = (): void => input.style.setProperty("--p", `${((+input.value - +input.min) / (+input.max - +input.min || 1)) * 100}%`); // how full
    input.addEventListener("input", fill); // follow the drag
    fill(); // and set it now
  }
  for (const seg of page.querySelectorAll<HTMLElement>(".seg:not([data-fx])")) { // choice rows
    seg.dataset.fx = "1"; // done once
    const on = seg.querySelector<HTMLElement>("button.on"); // the chosen one
    if (!on) continue; // nothing chosen
    const drop = document.createElement("span"); // the sliding black island behind the choice
    drop.className = "fx-drop"; // its look
    seg.prepend(drop); // behind the buttons
    const key = keyOf(seg); // remember by row
    const now = `left:${on.offsetLeft}px;top:${on.offsetTop}px;width:${on.offsetWidth}px;height:${on.offsetHeight}px`; // its new place
    drop.style.cssText = last.get(key) ?? now; // start where it was before
    drop.getBoundingClientRect(); // make the browser apply the start
    drop.style.cssText = now; // then glide to the new place
    last.set(key, now); // remember
  }
  for (const toggle of page.querySelectorAll<HTMLElement>(".switch:not([data-fx])")) { // on / off switches
    toggle.dataset.fx = "1"; // done once
    const key = keyOf(toggle); // remember by row
    const now = toggle.classList.contains("on") ? "on" : "off"; // state now
    if (last.has(key) && last.get(key) !== now) toggle.classList.add("flip"); // it just changed: animate
    last.set(key, now); // remember
  }
}

new MutationObserver(() => { dress(); if (menu) closeMenu(); }).observe(page, { childList: true, subtree: true }); // dress after every redraw
addEventListener("pointerdown", (e) => { if (menu && !menu.contains(e.target as Node) && !(e.target as Element).closest(".fx-select")) closeMenu(); }); // click elsewhere closes
page.addEventListener("scroll", closeMenu); // scrolling closes
addEventListener("resize", closeMenu); // resizing closes
page.addEventListener("pointermove", (e) => { // a soft light follows the cursor over a card
  const card = (e.target as Element).closest<HTMLElement>(".card"); // the card under the cursor
  if (!card) return; // not on a card
  const r = card.getBoundingClientRect(); // its place
  card.style.setProperty("--mx", `${e.clientX - r.left}px`); // light x
  card.style.setProperty("--my", `${e.clientY - r.top}px`); // light y
});
dress(); // dress what is already there
