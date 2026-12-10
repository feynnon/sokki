import type { TFunction } from "i18next";
import type { ScreenChoice } from "@/bindings";

/** The pill's words for what the screen video shows; null when there is
 * nothing to say (the main display, recorded without asking). */
export function screenChoiceText(
  choice: ScreenChoice,
  t: TFunction,
): string | null {
  if (choice.picking) return t("meetingPill.choosing");
  const name = choice.name ?? "";
  switch (choice.kind) {
    case "window":
      return name
        ? t("meetingPill.choiceWindowOf", { name })
        : t("meetingPill.choiceWindow");
    case "application":
      return name || t("meetingPill.choiceApp");
    case "display":
      return t("meetingPill.choiceDisplay");
    default:
      return null;
  }
}
