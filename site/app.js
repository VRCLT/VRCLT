"use strict";

// Gallery, menus, lyric lines and the pointer. Language preference is handled by
// locale.js. Everything here is an enhancement: the page reads fully without it.
const root = document.documentElement;
const calm = window.matchMedia("(prefers-reduced-motion: reduce)");
// Asking for less motion during a visit stops the fills and shows every line at once.
calm.addEventListener("change", () => {
  if (calm.matches) root.classList.remove("sing");
});

const tabs = [...document.querySelectorAll('[role="tab"]')];
function selectTab(tab, focus = false) {
  for (const item of tabs) {
    const selected = item === tab;
    item.setAttribute("aria-selected", String(selected));
    item.tabIndex = selected ? 0 : -1;
    document.getElementById(item.getAttribute("aria-controls")).hidden = !selected;
  }
  if (focus) tab.focus();
}
for (const tab of tabs) {
  tab.addEventListener("click", () => selectTab(tab));
  tab.addEventListener("keydown", (event) => {
    let index = tabs.indexOf(tab);
    if (event.key === "ArrowRight") index = (index + 1) % tabs.length;
    else if (event.key === "ArrowLeft") index = (index - 1 + tabs.length) % tabs.length;
    else if (event.key === "Home") index = 0;
    else if (event.key === "End") index = tabs.length - 1;
    else return;
    event.preventDefault();
    selectTab(tabs[index], true);
  });
}

// A link to a screen, such as #panel-wrist, opens the gallery on that screen.
const linked = tabs.find((tab) => `#${tab.getAttribute("aria-controls")}` === window.location.hash);
if (linked) selectTab(linked);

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

// A line is lit while it crosses the middle of the window, like the line being
// sung on a lyrics screen. Without IntersectionObserver every line stays lit.
if ("IntersectionObserver" in window) {
  const reading = new IntersectionObserver((entries) => {
    for (const entry of entries) entry.target.classList.toggle("is-now", entry.isIntersecting);
  }, { rootMargin: "-22% 0px -22% 0px" });
  document.querySelectorAll(".line").forEach((line) => reading.observe(line));
} else {
  root.classList.remove("js");
}

// In the conversation exactly one turn is being spoken: the one crossing the middle
// line. It keeps that role until another turn arrives there, and every turn before
// it counts as already spoken.
const turns = [...document.querySelectorAll(".turn")];
if (turns.length && "IntersectionObserver" in window) {
  const speaking = new IntersectionObserver((entries) => {
    const current = entries.filter((entry) => entry.isIntersecting).pop();
    if (!current) return;
    const index = turns.indexOf(current.target);
    turns.forEach((turn, i) => {
      turn.classList.toggle("is-now", i === index);
      if (i <= index) turn.classList.add("was-now");
    });
  }, { rootMargin: "-50% 0px -50% 0px" });
  turns.forEach((turn) => speaking.observe(turn));
}

// Where scroll timelines are missing, the scrubber follows the scroll position here.
if (!CSS.supports("animation-timeline: scroll()")) {
  const scrub = document.querySelector(".scrub i");
  const follow = () => {
    const room = root.scrollHeight - window.innerHeight;
    scrub.style.setProperty("--played", room > 0 ? (window.scrollY / room).toFixed(4) : "0");
  };
  window.addEventListener("scroll", follow, { passive: true });
  window.addEventListener("resize", follow, { passive: true });
  follow();
}

// Under the headline the same two sentences arrive in the other languages.
const echo = document.querySelector(".echo");
if (echo && !calm.matches) {
  const versions = JSON.parse(echo.dataset.echoes || "[]");
  const [first, second] = echo.querySelectorAll("span");
  let index = 0;
  let timer = 0;
  const show = () => {
    // The landing animation has done its part; from here the swaps are transitions.
    first.style.animation = second.style.animation = "none";
    index = (index + 1) % versions.length;
    echo.classList.add("is-leaving");
    window.setTimeout(() => {
      const next = versions[index];
      echo.lang = next.lang;
      first.textContent = next.a;
      second.textContent = next.b;
      echo.classList.replace("is-leaving", "is-entering");
      void echo.offsetWidth; // start the entrance from its hidden position
      echo.classList.remove("is-entering");
    }, 360);
  };
  const play = () => {
    window.clearInterval(timer);
    if (versions.length > 1 && !document.hidden && !calm.matches) timer = window.setInterval(show, 3400);
  };
  document.addEventListener("visibilitychange", play);
  calm.addEventListener("change", play);
  play();
}

// The pointer carries a ring whose bars bounce with its speed. Fine pointers only;
// touch and keyboard visitors, and anyone who prefers less motion, keep the system one.
const fine = window.matchMedia("(hover: hover) and (pointer: fine)");
if (fine.matches && !calm.matches) {
  const pointer = document.createElement("div");
  pointer.className = "pointer is-away";
  pointer.setAttribute("aria-hidden", "true");
  pointer.innerHTML = '<div class="pointer-ring"><b></b><b></b><b></b></div><div class="pointer-dot"></div>';
  document.body.append(pointer);
  const ring = pointer.firstChild;
  const dot = pointer.lastChild;
  root.classList.add("has-pointer");

  const target = { x: 0, y: 0 };
  const at = { x: 0, y: 0 };
  let beat = 0.25;
  let frame = 0;
  const step = () => {
    const dx = target.x - at.x;
    const dy = target.y - at.y;
    at.x += dx * 0.2;
    at.y += dy * 0.2;
    // The bars follow how far the ring still has to travel, which is its speed.
    beat += (Math.min(1, 0.25 + Math.hypot(dx, dy) / 60) - beat) * 0.3;
    ring.style.transform = `translate3d(${at.x}px, ${at.y}px, 0)`;
    ring.style.setProperty("--beat", beat.toFixed(3));
    frame = Math.abs(dx) + Math.abs(dy) > 0.2 || beat > 0.27 ? requestAnimationFrame(step) : 0;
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
    dot.style.transform = `translate3d(${target.x}px, ${target.y}px, 0)`;
    pointer.classList.toggle("is-over", Boolean(event.target.closest("a, button, summary")));
    if (!frame) frame = requestAnimationFrame(step);
  }, { passive: true });
  window.addEventListener("pointerdown", () => pointer.classList.add("is-down"));
  window.addEventListener("pointerup", () => pointer.classList.remove("is-down"));
  root.addEventListener("pointerleave", () => pointer.classList.add("is-away"));
  const restore = () => {
    if (fine.matches && !calm.matches) return;
    root.classList.remove("has-pointer");
    pointer.remove();
  };
  fine.addEventListener("change", restore);
  calm.addEventListener("change", restore);
}
