"use strict";

// Tabs, the language menu, the turning sample conversation and the ink pointer. Language
// preference is handled by locale.js. Everything here is an enhancement: the page
// reads fully without it.
const root = document.documentElement;
const calm = window.matchMedia("(prefers-reduced-motion: reduce)");
// Asking for less motion during a visit puts every plate in register at once.
calm.addEventListener("change", () => {
  if (calm.matches) root.classList.remove("press");
});

// Printing is done by the stylesheet. When a direction or a screen is shown again,
// its plates are pressed again by restarting their pass.
function reprint(panel) {
  for (const plate of panel.matches(".plate") ? [panel] : panel.querySelectorAll(".bubble")) {
    plate.style.animation = "none";
    void plate.offsetWidth; // let the pass start over from its first frame
    plate.style.animation = "";
  }
}

// Each tab list owns its panels: the two directions in the hero, the four app screens.
const tabLists = [...document.querySelectorAll('[role="tablist"]')].map((list) => [...list.querySelectorAll('[role="tab"]')]);
function selectTab(tab, focus = false) {
  const tabs = tabLists.find((list) => list.includes(tab));
  for (const item of tabs) {
    const selected = item === tab;
    const panel = document.getElementById(item.getAttribute("aria-controls"));
    item.setAttribute("aria-selected", String(selected));
    item.tabIndex = selected ? 0 : -1;
    if (selected && panel.hidden) {
      panel.hidden = false;
      reprint(panel);
    } else if (!selected) {
      panel.hidden = true;
    }
  }
  if (focus) tab.focus();
}
for (const tabs of tabLists) {
  for (const tab of tabs) {
    tab.addEventListener("click", () => selectTab(tab));
    tab.addEventListener("keydown", (event) => {
      let index = tabs.indexOf(tab);
      if (event.key === "ArrowRight" || event.key === "ArrowDown") index = (index + 1) % tabs.length;
      else if (event.key === "ArrowLeft" || event.key === "ArrowUp") index = (index - 1 + tabs.length) % tabs.length;
      else if (event.key === "Home") index = 0;
      else if (event.key === "End") index = tabs.length - 1;
      else return;
      event.preventDefault();
      selectTab(tabs[index], true);
    });
  }
}
// A link to a screen, such as #panel-wrist, opens the gallery on that screen.
const linked = tabLists.flat().find((tab) => `#${tab.getAttribute("aria-controls")}` === window.location.hash);
if (linked) selectTab(linked);

// The hero prints the other direction every few seconds until the visitor takes
// over: choosing a direction stops it, and it waits while the sheet is hovered or
// focused, while the page is hidden, and whenever less motion is asked for.
const sheet = document.querySelector(".sheet");
const turns = tabLists.find((tabs) => sheet && sheet.contains(tabs[0]));
if (turns) {
  let timer = 0;
  let held = false;
  let stopped = false;
  const play = () => {
    window.clearInterval(timer);
    if (stopped || held || document.hidden || calm.matches) return;
    timer = window.setInterval(() => {
      selectTab(turns.find((tab) => tab.getAttribute("aria-selected") !== "true"));
    }, 6000);
  };
  const hold = (value) => () => { held = value; play(); };
  sheet.addEventListener("pointerenter", hold(true));
  sheet.addEventListener("pointerleave", hold(false));
  sheet.addEventListener("focusin", hold(true));
  sheet.addEventListener("focusout", hold(false));
  for (const tab of turns) {
    tab.addEventListener("click", () => { stopped = true; play(); });
    tab.addEventListener("keydown", () => { stopped = true; play(); });
  }
  document.addEventListener("visibilitychange", play);
  calm.addEventListener("change", play);
  play();
}

// The ruler under the measured number is spoken in real time when it comes on
// screen. Until then, and without IntersectionObserver, it shows its final state.
const ruler = document.querySelector(".ruler");
if (ruler && "IntersectionObserver" in window) {
  const heard = new IntersectionObserver((entries) => {
    if (!entries.some((entry) => entry.isIntersecting)) return;
    ruler.classList.add("is-running");
    heard.disconnect();
  }, { threshold: 0.8 });
  heard.observe(ruler);
}

const languageMenu = document.querySelector(".language-menu");
document.addEventListener("click", (event) => {
  if (!languageMenu.contains(event.target)) languageMenu.open = false;
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && languageMenu.open) {
    languageMenu.open = false;
    languageMenu.querySelector("summary").focus();
  }
});

// The pointer is the third ink: a sunflower spot trails it and overprints whatever
// it crosses, with a crosshair at the exact position. Fine pointers only; touch and
// keyboard visitors, and anyone who prefers less motion, keep the system pointer.
const fine = window.matchMedia("(hover: hover) and (pointer: fine)");
if (fine.matches && !calm.matches) {
  const pointer = document.createElement("div");
  pointer.className = "is-away";
  pointer.setAttribute("aria-hidden", "true");
  pointer.innerHTML = '<div class="ink-spot"><i></i></div><div class="ink-cross"></div>';
  document.body.append(pointer);
  const spot = pointer.firstChild;
  const cross = pointer.lastChild;
  root.classList.add("has-pointer");

  const target = { x: 0, y: 0 };
  const at = { x: 0, y: 0 };
  let frame = 0;
  const step = () => {
    const dx = target.x - at.x;
    const dy = target.y - at.y;
    at.x += dx * 0.16;
    at.y += dy * 0.16;
    spot.style.transform = `translate3d(${at.x}px, ${at.y}px, 0)`;
    frame = Math.abs(dx) + Math.abs(dy) > 0.2 ? requestAnimationFrame(step) : 0;
  };
  window.addEventListener("pointermove", (event) => {
    if (event.pointerType !== "mouse") return;
    target.x = event.clientX;
    target.y = event.clientY;
    if (pointer.classList.contains("is-away")) {
      at.x = target.x;
      at.y = target.y;
      pointer.classList.remove("is-away");
    }
    cross.style.transform = `translate3d(${target.x}px, ${target.y}px, 0)`;
    pointer.classList.toggle("is-over", Boolean(event.target.closest("a, button, summary")));
    if (!frame) frame = requestAnimationFrame(step);
  }, { passive: true });
  root.addEventListener("pointerleave", () => pointer.classList.add("is-away"));
  const restore = () => {
    if (fine.matches && !calm.matches) return;
    root.classList.remove("has-pointer");
    pointer.remove();
  };
  fine.addEventListener("change", restore);
  calm.addEventListener("change", restore);
}
