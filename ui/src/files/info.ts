// Informazioni su un file che non si mostra come testo (REQ-103, REQ-189), anche di due versioni affiancate (REQ-165).
import { type FileInfo, fileInfo, filePicture, fullPath, openWithDefault, showInFolder, span } from "../api";
import { fileName } from "./tab";

/** Una versione del file: su disco senza `rev`, altrimenti quella del commit. */
export interface InfoSide {
  root: string;
  path: string;
  rev?: string;
  /** Intestazione nel confronto, per esempio «Su disco». */
  title?: string;
  /** Perché il file non si apre come testo, nella scheda del file. */
  reason?: string;
}

const sameSides = (a: InfoSide[], b: InfoSide[]) =>
  a.length === b.length && a.every((s, i) => s.root === b[i].root && s.path === b[i].path && s.rev === b[i].rev && s.title === b[i].title && s.reason === b[i].reason);

/** Dimensione come in Esplora risorse, con i byte esatti: «2,4 MB (2.517.248 byte)». */
export function sizeText(bytes: number): string {
  const exact = `${bytes.toLocaleString("it-IT")} byte`;
  if (bytes < 1024) return exact;
  const units = ["KB", "MB", "GB", "TB"];
  let v = bytes / 1024;
  let u = 0;
  for (; v >= 1024 && u < units.length - 1; u++) v /= 1024;
  return `${v.toFixed(1).replace(".", ",")} ${units[u]} (${exact})`;
}

const dateText = (ms: number) => new Date(ms).toLocaleString("it-IT", { dateStyle: "short", timeStyle: "short" });

export class InfoView {
  private sides: InfoSide[] = [];
  private request = 0;
  private urls: string[] = [];

  constructor(readonly box: HTMLElement, private status: (text: string) => void) {}

  get shown(): InfoSide[] {
    return this.sides;
  }

  /** Mostra le versioni; si rilegge anche se sono le stesse, perché il file può essere cambiato. */
  async show(sides: InfoSide[]): Promise<void> {
    const request = ++this.request;
    const changed = !sameSides(sides, this.sides);
    this.sides = sides;
    if (changed) this.empty();
    // Le immagini appartengono a questa richiesta: se nel frattempo ne è partita un'altra si buttano.
    const urls: string[] = [];
    const cards = await Promise.all(sides.map((s) => this.card(s, urls)));
    if (request !== this.request) {
      for (const u of urls) URL.revokeObjectURL(u);
      return;
    }
    this.empty();
    this.urls = urls;
    this.box.classList.toggle("pair", sides.length > 1);
    this.box.append(...cards);
  }

  /** Se mostra la versione su disco di `path`. */
  shows(root: string, path: string): boolean {
    return this.sides.some((s) => !s.rev && s.root === root && s.path === path);
  }

  /** Rilegge le versioni mostrate se c'è quella su disco di `path`. */
  refresh(root: string, path: string): void {
    if (this.shows(root, path)) void this.show(this.sides);
  }

  clear(): void {
    ++this.request;
    this.sides = [];
    this.empty();
  }

  private empty(): void {
    for (const u of this.urls.splice(0)) URL.revokeObjectURL(u);
    this.box.replaceChildren();
  }

  private async card(s: InfoSide, urls: string[]): Promise<HTMLElement> {
    const card = document.createElement("div");
    card.className = "info-card";
    if (s.title) card.append(span("info-title", s.title));
    if (s.reason) card.append(span("info-reason", `${fileName(s.path)} non si può aprire come testo: ${s.reason}`));
    let info: FileInfo | undefined;
    try {
      info = await fileInfo(s.root, s.path, s.rev);
    } catch (e) {
      // Il motivo lo dice già la riga sopra, nella scheda del file.
      if (!s.reason) card.append(span("info-reason", `${fileName(s.path)}: ${e}`));
    }
    if (info?.picture) {
      const bytes = await filePicture(s.root, s.path, s.rev).catch(() => undefined);
      if (bytes?.byteLength) {
        const img = document.createElement("img");
        const url = URL.createObjectURL(new Blob([bytes], { type: info.picture }));
        urls.push(url);
        img.src = url;
        img.alt = "";
        card.append(img);
      }
    }
    const rows: [string, string][] = [["Nome", fileName(s.path)], ["Percorso", s.rev ? s.path : fullPath(s.root, s.path)]];
    if (info) {
      rows.push(["Dimensione", sizeText(info.size)]);
      if (info.created !== null) rows.push(["Creato", dateText(info.created)]);
      if (info.modified !== null) rows.push(["Modificato", dateText(info.modified)]);
      rows.push(["Tipo", info.kind]);
      if (info.readonly) rows.push(["Attributi", "Sola lettura"]);
      for (const r of info.rows) rows.push([r.label, r.value]);
    }
    const table = document.createElement("dl");
    const item = (tag: string, text: string) => Object.assign(document.createElement(tag), { textContent: text });
    for (const [label, value] of rows) table.append(item("dt", label), item("dd", value));
    card.append(table);
    if (!s.rev) card.append(this.actions(s));
    return card;
  }

  private actions(s: InfoSide): HTMLElement {
    const bar = document.createElement("div");
    bar.className = "info-actions";
    const button = (label: string, run: () => Promise<void>) => {
      const b = document.createElement("button");
      b.textContent = label;
      b.onclick = () => void run().catch((e) => this.status(`${fileName(s.path)}: ${e}`));
      return b;
    };
    bar.append(button("Apri con il programma predefinito", () => openWithDefault(s.root, s.path)), button("Mostra nella cartella", () => showInFolder(s.root, s.path)));
    return bar;
  }
}
