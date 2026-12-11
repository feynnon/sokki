/**
 * Windows: the texts say "PC" where they say "Mac" (KNOWN_ISSUES W12), in
 * every language at once, instead of a second text per key. "macOS",
 * "MacBook" and the like stay; the Czech and Polish forms ("Macu") and the
 * plural ("Macs") change too. Features only a Mac has don't show on
 * Windows, so their texts never meet this.
 */
export const pcText = (text: string): string =>
  text.replace(/\bMacs\b/g, "PCs").replace(/\bMac(?:u|a|em|om)?\b/g, "PC");

/** Every string in a translation tree, through [`pcText`]. */
export function forWindows<T>(tree: T): T {
  if (typeof tree === "string") return pcText(tree) as T;
  if (Array.isArray(tree)) return tree.map(forWindows) as T;
  if (tree && typeof tree === "object")
    return Object.fromEntries(
      Object.entries(tree).map(([k, v]) => [k, forWindows(v)]),
    ) as T;
  return tree;
}
