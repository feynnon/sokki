import type { Page } from "@playwright/test";

/**
 * Measures the contrast of every piece of text on the page, as the browser
 * draws it (docs/design/contrast.md): the text color against the colors
 * stacked behind it, translucent layers and opacity included. WCAG 2.2 AA:
 * 4.5:1 for normal text, 3:1 for large text (24 px, or 18.66 px bold).
 *
 * Not measured: disabled controls (WCAG exempts them), placeholders, text
 * that isn't shown (hidden, opacity 0, aria-hidden), and text over an image
 * or gradient, where no single background color exists. An element can opt
 * out with `data-contrast-ok="<reason>"`, e.g. a drawn illustration.
 */
export type Low = {
  text: string;
  where: string;
  ratio: number;
  need: number;
  fg: string;
  bg: string;
};

export async function lowContrast(page: Page): Promise<Low[]> {
  return page.evaluate(() => {
    const ctx = document.createElement("canvas").getContext("2d", {
      willReadFrequently: true,
    })!;
    /** Any CSS color (rgb, color(srgb …), oklab, color-mix) → RGBA 0..1. */
    const rgba = (css: string): [number, number, number, number] => {
      ctx.clearRect(0, 0, 1, 1);
      ctx.fillStyle = "rgba(0,0,0,0)";
      ctx.fillStyle = css;
      ctx.fillRect(0, 0, 1, 1);
      const d = ctx.getImageData(0, 0, 1, 1).data;
      return [d[0] / 255, d[1] / 255, d[2] / 255, d[3] / 255];
    };
    const over = (
      top: [number, number, number, number],
      under: [number, number, number],
    ): [number, number, number] => [
      top[0] * top[3] + under[0] * (1 - top[3]),
      top[1] * top[3] + under[1] * (1 - top[3]),
      top[2] * top[3] + under[2] * (1 - top[3]),
    ];
    const lum = (c: [number, number, number]) => {
      const [r, g, b] = c.map((v) =>
        v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4,
      );
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const hex = (c: number[]) =>
      "#" +
      c
        .slice(0, 3)
        .map((v) =>
          Math.round(v * 255)
            .toString(16)
            .padStart(2, "0"),
        )
        .join("");
    const pageBg = rgba(
      getComputedStyle(document.documentElement).getPropertyValue(
        "--color-background",
      ) || "#000",
    );

    const out: any[] = [];
    const all = document.body.querySelectorAll<HTMLElement>("*");
    for (const el of all) {
      const own = [...el.childNodes]
        .filter((n) => n.nodeType === Node.TEXT_NODE)
        .map((n) => n.textContent ?? "")
        .join("")
        .trim();
      if (!own) continue;
      if (el.closest("[data-contrast-ok],[aria-hidden='true'],svg")) continue;
      if (el.closest(":disabled,[aria-disabled='true']")) continue;
      if (["SCRIPT", "STYLE", "TEXTAREA", "OPTION"].includes(el.tagName))
        continue;
      const r = el.getBoundingClientRect();
      if (r.width < 1 || r.height < 1) continue;
      if (
        r.right < 0 ||
        r.bottom < 0 ||
        r.left > innerWidth ||
        r.top > innerHeight
      )
        continue;
      if (
        !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })
      )
        continue;

      const cs = getComputedStyle(el);
      const fg = rgba(cs.color);
      // Opacity of the element and its ancestors fades the text into
      // what's behind; collect the background layers on the way up.
      let alpha = fg[3];
      const layers: [number, number, number, number][] = [];
      let complex = false;
      let solid = false;
      for (let a: HTMLElement | null = el; a; a = a.parentElement) {
        const s = getComputedStyle(a);
        alpha *= Number(s.opacity);
        if (s.backgroundImage !== "none" && a !== document.documentElement) {
          complex = true;
          break;
        }
        const bg = rgba(s.backgroundColor);
        if (bg[3] > 0) layers.push(bg);
        if (bg[3] >= 0.999) {
          solid = true;
          break;
        }
      }
      if (complex || alpha < 0.05) continue;
      let base: [number, number, number] = solid
        ? [0, 0, 0]
        : [pageBg[0], pageBg[1], pageBg[2]];
      for (const l of layers.reverse()) base = over(l, base);
      const text = over([fg[0], fg[1], fg[2], alpha], base);
      const a = lum(text);
      const b = lum(base);
      const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      const px = parseFloat(cs.fontSize);
      const bold = Number(cs.fontWeight) >= 700;
      const need = px >= 24 || (bold && px >= 18.66) ? 3 : 4.5;
      if (ratio + 1e-6 < need) {
        const cls = (el.getAttribute("class") ?? "").split(/\s+/).slice(0, 3);
        out.push({
          text: own.slice(0, 40),
          where: [el.tagName.toLowerCase(), ...cls].join("."),
          ratio: Math.round(ratio * 100) / 100,
          need,
          fg: hex(text),
          bg: hex(base),
        });
      }
    }
    return out;
  });
}

/** One line per low pair, for a failing test's message. */
export const describe = (lows: Low[]) =>
  lows
    .map(
      (l) =>
        `${l.ratio}:1 < ${l.need}:1  "${l.text}"  ${l.fg} on ${l.bg}  (${l.where})`,
    )
    .join("\n");
