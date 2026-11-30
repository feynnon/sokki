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

// The video starts muted (browsers allow sound only after a click).
const sound = document.querySelector("[data-sound]");
if (demo && sound) {
  sound.addEventListener("click", () => {
    demo.muted = !demo.muted;
    if (!demo.muted) demo.play();
    sound.textContent = demo.muted ? "Sound on" : "Sound off";
    sound.setAttribute("aria-pressed", String(!demo.muted));
  });
}
