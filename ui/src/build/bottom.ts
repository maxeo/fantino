// Pannelli in basso (REQ-326): se ne vede uno alla volta, e aprendone uno quello visibile lascia il posto.
let shown: { name: string; close: () => void } | undefined;

/** Il pannello `name` si apre: quello aperto prima si chiude con la sua `close`. */
export function claimBottom(name: string, close: () => void): void {
  const before = shown;
  shown = { name, close };
  if (before && before.name !== name) before.close();
}

/** Il pannello `name` si è chiuso. */
export function releaseBottom(name: string): void {
  if (shown?.name === name) shown = undefined;
}
