// sokki.org: the copy button and the demo video in the hero. Page views are counted by website-counter/ (no script here).
document.querySelectorAll("[data-copy]").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const text = document.getElementById(btn.dataset.copy).textContent.trim();
    try {
      await navigator.clipboard.writeText(text);
      btn.textContent = "Copied";
    } catch {
      btn.textContent = "Select and copy";
    }
    setTimeout(() => (btn.textContent = "Copy command"), 1800);
  });
});

const still = matchMedia("(prefers-reduced-motion: reduce)").matches;

// With reduced motion, the demo video waits for a click instead of playing.
const demo = document.querySelector("video.demo");
if (demo && still) {
  demo.removeAttribute("autoplay");
  demo.pause();
  demo.controls = true;
}

// The video starts muted (browsers allow sound only after a click). The
// button says "Click for sound" in the middle for 4 s, then shrinks to an icon.
const sound = document.querySelector("[data-sound]");
if (demo && sound) {
  const shrink = () => sound.classList.add("small");
  if (still) shrink();
  else setTimeout(shrink, 4000);
  sound.addEventListener("click", () => {
    demo.muted = !demo.muted;
    if (!demo.muted) demo.play();
    shrink();
    sound.setAttribute("aria-pressed", String(!demo.muted));
    sound.setAttribute("aria-label", demo.muted ? "Turn sound on" : "Turn sound off");
  });
}
