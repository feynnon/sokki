import { test, expect, type Page } from "@playwright/test";
import { open, type Scenario } from "./fake-app";

/**
 * People's tags (design B, Robin 2026-12-02): the tag row on the Sprecher
 * page and in a meeting's speaker card, the automatic internal/external
 * chip, the filter, and "for the whole domain?". Invented people and
 * domains only.
 */

const SHOTS = process.env.SHOT_DIR ?? "test-results/people-tags";

async function shot(page: Page, name: string) {
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

const args = (page: Page, cmd: string) =>
  page.evaluate(
    (cmd) =>
      ((window as any).__args as [string, any][])
        .filter(([c]) => c === cmd)
        .map(([, a]) => a),
    cmd,
  );

const scenario = (extra: Partial<Scenario> = {}): Scenario => ({
  lang: "de",
  theme: "dark",
  section: "speakers",
  emails: {
    "Jonas Weber": ["jonas@acme.example"],
  },
  tags: {
    own: ["acme.example"],
    people: { "Mara Lind": ["customer", "vip"], "Lea Brandt": ["partner"] },
    voices: [
      ["Mara Lind", "mara@nordwind.example", 6],
      ["Tom Akers", "tom@nordwind.example", 3],
      ["Ida Berg", "ida.berg@gmail.com", 2],
    ],
  },
  ...extra,
});

test.describe("People's tags", () => {
  test("Sprecher page: automatic chip, own tags, filter", async ({ page }) => {
    await open(page, scenario());
    // The filter shows once there are own tags.
    const filter = page.getByRole("group", { name: "Nach Tag filtern" });
    await expect(filter.getByRole("button", { name: "Alle" })).toBeVisible();
    await expect(
      filter.getByRole("button", { name: "customer" }),
    ).toBeVisible();

    await page.getByRole("button", { name: /Mara Lind/ }).click();
    await expect(
      page.getByRole("button", { name: /extern · nordwind\.example/ }),
    ).toBeVisible();
    await expect(
      page.getByText(
        "„extern“ setzt Sokki selbst: nordwind.example ist keine deiner Domains. Klick darauf stellt es um.",
      ),
    ).toBeVisible();
    await expect(
      page.getByRole("button", { name: "vip entfernen" }),
    ).toBeVisible();
    await shot(page, "sprecher-mara");

    // Jonas is at the own domain: internal, green chip in the list.
    await expect(
      page.getByRole("button", { name: /Jonas Weber/ }).getByText("intern"),
    ).toBeVisible();

    await filter.getByRole("button", { name: "customer" }).click();
    await expect(page.getByRole("button", { name: /Mara Lind/ })).toBeVisible();
    await expect(page.getByRole("button", { name: /Jonas Weber/ })).toHaveCount(
      0,
    );
    await filter.getByRole("button", { name: "Alle" }).click();

    await page.getByRole("button", { name: "vip entfernen" }).click();
    expect((await args(page, "set_person_tags")).at(-1)).toEqual({
      name: "Mara Lind",
      tags: ["customer"],
    });
    await expect(
      page.getByRole("button", { name: "vip entfernen" }),
    ).toHaveCount(0);
  });

  test("a new tag asks once about the whole domain", async ({ page }) => {
    await open(page, scenario());
    await page.getByRole("button", { name: /Tom Akers/ }).click();
    await page.getByRole("button", { name: "+ Tag" }).click();
    await page.getByRole("textbox", { name: "Tag" }).fill("cu");
    const option = page.getByRole("option", { name: /customer/ });
    await expect(option).toContainText("1 Person");
    await page.keyboard.press("Enter");
    expect((await args(page, "set_person_tags")).at(-1)).toEqual({
      name: "Tom Akers",
      tags: ["customer"],
    });
    const ask = page.getByRole("group", { name: "Für die ganze Domain?" });
    await expect(
      ask.getByText("„customer“ für alle von @nordwind.example?"),
    ).toBeVisible();
    await expect(
      ask.getByText(/Mara Lind und alle, die neu dazukommen/),
    ).toBeVisible();
    await shot(page, "domain-frage");

    await ask
      .getByRole("button", { name: "Ja, alle @nordwind.example" })
      .click();
    expect((await args(page, "answer_domain_tag")).at(-1)).toEqual({
      domain: "nordwind.example",
      tag: "customer",
      yes: true,
    });
    await expect(ask).toHaveCount(0);

    // A new tag at the same domain, answered no: not asked again.
    await page.getByRole("button", { name: "+ Tag" }).click();
    await page.getByRole("textbox", { name: "Tag" }).fill("beta");
    await page.keyboard.press("Enter");
    await page
      .getByRole("group", { name: "Für die ganze Domain?" })
      .getByRole("button", { name: "Nein, nur Tom" })
      .click();
    expect((await args(page, "answer_domain_tag")).at(-1)).toEqual({
      domain: "nordwind.example",
      tag: "beta",
      yes: false,
    });
  });

  test("freemail never asks; the automatic chip switches", async ({ page }) => {
    await open(page, scenario());
    await page.getByRole("button", { name: /Ida Berg/ }).click();
    // gmail.com: external like any other domain, but never asked about.
    await expect(
      page.getByRole("button", { name: /extern · gmail\.com/ }),
    ).toBeVisible();
    await page.getByRole("button", { name: "+ Tag" }).click();
    await page.getByRole("textbox", { name: "Tag" }).fill("vip");
    await page.keyboard.press("Enter");
    await expect(
      page.getByRole("button", { name: "vip entfernen" }),
    ).toBeVisible();
    await expect(
      page.getByRole("group", { name: "Für die ganze Domain?" }),
    ).toHaveCount(0);

    // A contractor on their own domain: click "extern" to make them internal.
    await page.getByRole("button", { name: /Mara Lind/ }).click();
    await page
      .getByRole("button", { name: /extern · nordwind\.example/ })
      .click();
    expect((await args(page, "set_person_tags")).at(-1)).toEqual({
      name: "Mara Lind",
      tags: ["customer", "vip", "internal"],
    });
  });

  test("meeting: the speaker card has the same tag row", async ({ page }) => {
    await open(
      page,
      scenario({
        section: undefined,
        m1: { speakers: ["Du", "Jonas Weber", "Mara Lind"] },
      }),
    );
    await page.getByText("Wochenplanung Produkt").first().click();
    await page.getByRole("button", { name: "Mara Lind", exact: true }).click();
    // Tags belong to the person: in "Sprecher bearbeiten" (design B).
    await page.getByRole("button", { name: /Sprecher bearbeiten/ }).click();
    const card = page.getByRole("dialog", { name: "Sprecher bearbeiten" });
    await expect(card.getByRole("button", { name: /^extern/ })).toBeVisible();
    await expect(
      card.getByRole("button", { name: "customer entfernen" }),
    ).toBeVisible();
    await card.getByRole("button", { name: "+ Tag" }).click();
    await card.getByRole("textbox", { name: "Tag" }).fill("pa");
    await expect(card.getByRole("option", { name: /partner/ })).toBeVisible();
    await shot(page, "meeting-karte");
    await page.keyboard.press("Enter");
    expect((await args(page, "set_person_tags")).at(-1)).toEqual({
      name: "Mara Lind",
      tags: ["customer", "vip", "partner"],
    });
    // Enter in the tag field doesn't close the card.
    await expect(card).toBeVisible();
    await expect(
      card.getByRole("group", { name: "Für die ganze Domain?" }),
    ).toBeVisible();
    await shot(page, "meeting-karte-domain");
  });
});
