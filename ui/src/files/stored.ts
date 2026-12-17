// Schede ritrovate alla riapertura di Fantino.
const KEY = "schede-file";

export interface Stored { files: string[]; active: string | null }

function read(): Record<string, Stored> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}");
  } catch {
    return {};
  }
}

export const storedTabs = (project: string): Stored | undefined => read()[project];

/** Senza `tabs` il progetto si dimentica. */
export function storeTabs(project: string, tabs?: Stored): void {
  const all = read();
  if (tabs) all[project] = tabs;
  else delete all[project];
  localStorage.setItem(KEY, JSON.stringify(all));
}
