// Finestra «Configurazioni di avvio» (REQ-345 - REQ-350): a sinistra le configurazioni dei progetti, in sola lettura, e
// le mie; a destra i campi di quella selezionata. «OK» salva tutto, «Annulla» scarta.
import { fullPath, span } from "../api";
import { type Config, type Configs, plain } from "./api";
import { pickFolder } from "./folder";

/** Copia modificabile di una configurazione: un indirizzo relativo diventa assoluto sul primo indirizzo del profilo,
 * così si vede nel campo «Indirizzo» e non resta una base nascosta (REQ-355). */
function copyOf(x: Config, name: string): Config {
  const copy = { ...plain(x), name, base: "" };
  const first = x.base.split(";").map((u) => u.trim()).find(Boolean);
  const url = x.url.trim();
  if (first && url && !url.startsWith("http://") && !url.startsWith("https://")) {
    const host = first.replace(/^(\w+:\/\/)(\*|\+|0\.0\.0\.0|\[::\])(?=[:/]|$)/, "$1localhost");
    copy.url = `${host.replace(/\/+$/, "")}/${url.replace(/^\/+/, "")}`;
  }
  return copy;
}

export interface ConfigsEvents {
  save: (mine: Config[], selected: string | null) => Promise<void>;
  /** Apre in una scheda il file da cui è letta una configurazione automatica. */
  open: (path: string) => void;
}

const windows = navigator.userAgent.includes("Windows");
const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
const sameVar = (a: string, b: string) => (windows ? same(a, b) : a === b);
const byName = (a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name, "it", { sensitivity: "base" });

/** Errori di una configurazione, per campo (REQ-348). */
interface Errors { name?: string; project?: string; vars?: string }

/** Apre la finestra sulle configurazioni `c` del progetto nella cartella `root`. */
export function editConfigs(c: Configs, root: string, on: ConfigsEvents): void {
  const auto = [...c.auto];
  const mine: Config[] = c.mine.map(plain);
  /** Configurazione mostrata: automatica o mia, per posizione; il nome della scelta segue le rinomine. */
  let shown: { mine: boolean; i: number } | undefined = auto.length ? { mine: false, i: 0 } : mine.length ? { mine: true, i: 0 } : undefined;
  let selected: Config | undefined = [...auto, ...mine].find((x) => x.name === c.selected);
  const dialog = document.createElement("dialog");
  dialog.className = "run-configs";
  dialog.innerHTML = `<div class="head">Configurazioni di avvio</div><div class="body"><div class="side">
    <div class="tools"><button class="new">Nuova</button><button class="copy">Duplica</button><button class="del">Elimina</button></div>
    <div class="list" tabindex="0"></div></div><div class="fields"></div></div>
    <div class="buttons"><button class="primary ok">OK</button><button class="cancel">Annulla</button></div>`;
  const q = <T extends HTMLElement>(s: string) => dialog.querySelector<T>(s)!;
  const list = q("div.list"), fields = q("div.fields");
  const ok = q<HTMLButtonElement>("button.ok"), copy = q<HTMLButtonElement>("button.copy"), del = q<HTMLButtonElement>("button.del");
  const current = (): Config | undefined => (shown ? (shown.mine ? mine[shown.i] : auto[shown.i]) : undefined);

  const errors = (x: Config): Errors => {
    const e: Errors = {};
    if (!x.name.trim()) e.name = "Scrivi un nome";
    else if ([...auto, ...mine].filter((y) => same(y.name.trim(), x.name.trim())).length > 1) e.name = `Esiste già la configurazione ${x.name.trim()}`;
    if (!x.project) e.project = "Scegli un progetto";
    const bad = x.vars.find((v) => !v.name.trim() || v.name.includes("="));
    const twice = x.vars.find((v, i) => x.vars.findIndex((w) => sameVar(w.name, v.name)) !== i);
    if (bad) e.vars = "Nome della variabile non valido";
    else if (twice) e.vars = `Variabile ripetuta: ${twice.name}`;
    return e;
  };
  const wrong = (x: Config) => Object.keys(errors(x)).length > 0;

  const paintList = () => {
    const item = (x: Config, isMine: boolean, i: number) => {
      const row = span("item", x.name || " ");
      row.classList.toggle("sel", shown?.mine === isMine && shown.i === i);
      row.classList.toggle("wrong", isMine && wrong(x));
      row.onclick = () => { shown = { mine: isMine, i }; paint(); };
      return row;
    };
    const order = (xs: Config[]) => xs.map((x, i) => [x, i] as const).sort(([a], [b]) => byName(a, b));
    list.replaceChildren(
      span("section", "Dai progetti"), ...order(auto).map(([x, i]) => item(x, false, i)),
      span("section", "Mie configurazioni"), ...order(mine).map(([x, i]) => item(x, true, i)),
    );
    ok.disabled = mine.some(wrong);
    copy.disabled = !shown;
    del.disabled = !shown?.mine;
  };

  const paintFields = () => {
    const x = current();
    fields.replaceChildren();
    if (!x) return;
    const readonly = !shown!.mine;
    const e = readonly ? {} : errors(x);
    const source = readonly ? auto[shown!.i].source : null;
    if (source) {
      const note = span("note", "");
      const link = document.createElement("a");
      link.textContent = source;
      link.href = "#";
      link.onclick = (ev) => { ev.preventDefault(); on.open(source); };
      note.append("Letta da ", link, ": per cambiarla modifica il file o duplica la configurazione");
      fields.append(note);
    }
    const project = c.projects.find((p) => p.file === x.project);
    if (!readonly && x.project && !project) fields.append(span("note warn", `Il progetto ${nameOf(x.project)} non è più nella soluzione`));
    const field = (label: string, control: HTMLElement, error?: string) => {
      const row = document.createElement("label");
      row.append(span("caption", label), control);
      fields.append(row);
      if (error) fields.append(span("error", error));
    };
    const input = (value: string, set: (v: string) => void, structural = false) => {
      const i = document.createElement("input");
      i.type = "text";
      i.spellcheck = false;
      i.value = value;
      i.readOnly = readonly;
      i.oninput = () => { set(i.value); refresh(structural); };
      return i;
    };
    field("Nome", input(x.name, (v) => (x.name = v), true), e.name);
    const select = document.createElement("select");
    select.disabled = readonly;
    const options = c.projects.map((p) => new Option(p.name, p.file));
    if (x.project && !project) options.unshift(new Option(`${nameOf(x.project)} (non più nella soluzione)`, x.project));
    if (!x.project) options.unshift(new Option("", ""));
    select.append(...options);
    select.value = x.project;
    select.onchange = () => { x.project = select.value; x.framework = ""; refresh(true); paintFields(); };
    field("Progetto", select, e.project);
    if (project && project.frameworks.length > 1) {
      const fw = document.createElement("select");
      fw.disabled = readonly;
      fw.append(...project.frameworks.map((f) => new Option(f, f)));
      fw.value = x.framework || project.frameworks[0];
      fw.onchange = () => { x.framework = fw.value; };
      field("Framework di destinazione", fw);
    }
    field("Argomenti", input(x.args, (v) => (x.args = v)));
    const dir = document.createElement("span");
    dir.className = "row";
    const browse = document.createElement("button");
    browse.type = "button";
    browse.textContent = "Sfoglia...";
    browse.disabled = readonly;
    const workdir = input(x.workdir, (v) => (x.workdir = v));
    browse.onclick = async () => {
      const base = fullPath(root, x.project.split("/").slice(0, -1).join("/"));
      const picked = await pickFolder(x.workdir ? (/^([a-z]:|[\\/])/i.test(x.workdir) ? x.workdir : `${base}${windows ? "\\" : "/"}${x.workdir}`) : base);
      if (picked !== undefined) { x.workdir = workdir.value = picked; }
    };
    dir.append(workdir, browse);
    field("Cartella di lavoro", dir);
    fields.append(vars(x, readonly, refresh), ...(e.vars ? [span("error", e.vars)] : []));
    const browser = document.createElement("input");
    browser.type = "checkbox";
    browser.checked = x.browser;
    browser.disabled = readonly;
    browser.onchange = () => { x.browser = browser.checked; };
    const check = document.createElement("label");
    check.className = "check";
    check.append(browser, "Apri il browser");
    fields.append(check);
    field("Indirizzo", input(x.url, (v) => (x.url = v)));
  };

  /** Dopo una modifica: con `structural` cambiano gli errori dei campi, quindi si ridisegnano. */
  const refresh = (structural: boolean) => {
    paintList();
    if (!structural) return;
    const focused = document.activeElement as HTMLInputElement | null;
    const at = [...fields.querySelectorAll("input, select")].indexOf(focused as Element);
    const caret = focused?.selectionStart ?? null;
    paintFields();
    const again = fields.querySelectorAll<HTMLInputElement>("input, select")[at];
    again?.focus();
    if (again && caret !== null && "setSelectionRange" in again && again.type === "text") again.setSelectionRange(caret, caret);
  };
  const paint = () => { paintList(); paintFields(); };

  const add = (x: Config) => {
    mine.push(x);
    shown = { mine: true, i: mine.length - 1 };
    paint();
    fields.querySelector<HTMLInputElement>("input")?.focus();
  };
  q<HTMLButtonElement>("button.new").onclick = () => {
    let name = "Nuova configurazione";
    for (let n = 2; [...auto, ...mine].some((y) => same(y.name, name)); n++) name = `Nuova configurazione ${n}`;
    add({ name, project: c.projects[0]?.file ?? "", framework: "", args: "", workdir: "", vars: [], browser: false, url: "", base: "" });
  };
  copy.onclick = () => { const x = current(); if (x) add(copyOf(x, `${x.name} (copia)`)); };
  del.onclick = () => {
    if (!shown?.mine) return;
    if (selected === mine[shown.i]) selected = undefined;
    mine.splice(shown.i, 1);
    shown = mine.length ? { mine: true, i: Math.min(shown.i, mine.length - 1) } : auto.length ? { mine: false, i: 0 } : undefined;
    paint();
  };
  ok.onclick = async () => {
    if (mine.some(wrong)) return;
    ok.disabled = true;
    const clean = mine.map((x) => ({ ...plain(x), name: x.name.trim(), vars: x.vars.map((v) => ({ ...v, name: v.name.trim(), value: v.ask ? "" : v.value })) }));
    await on.save(clean, selected ? selected.name.trim() : null);
    dialog.close();
  };
  q<HTMLButtonElement>("button.cancel").onclick = () => dialog.close();
  dialog.addEventListener("close", () => dialog.remove());
  document.body.append(dialog);
  paint();
  dialog.showModal();
  list.focus();
}

const nameOf = (file: string) => file.split("/").pop()!.replace(/\.[^.]+$/, "");

/** Tabella «Variabili d'ambiente» con «Nome», «Valore» e «Chiedi a ogni avvio» (REQ-346, REQ-351). */
function vars(x: Config, readonly: boolean, refresh: (structural: boolean) => void): HTMLElement {
  const box = document.createElement("div");
  box.className = "vars";
  const table = document.createElement("table");
  table.innerHTML = "<thead><tr><th>Nome</th><th>Valore</th><th>Chiedi a ogni avvio</th><th></th></tr></thead>";
  const body = document.createElement("tbody");
  const cell = (control: HTMLElement) => { const td = document.createElement("td"); td.append(control); return td; };
  x.vars.forEach((v, i) => {
    const tr = document.createElement("tr");
    const name = document.createElement("input");
    name.value = v.name;
    name.readOnly = readonly;
    name.oninput = () => { v.name = name.value; refresh(true); };
    const value = document.createElement("input");
    value.value = v.ask ? "" : v.value;
    value.disabled = v.ask;
    value.readOnly = readonly;
    value.oninput = () => { v.value = value.value; };
    const ask = document.createElement("input");
    ask.type = "checkbox";
    ask.checked = v.ask;
    ask.disabled = readonly;
    ask.onchange = () => { v.ask = ask.checked; value.disabled = v.ask; value.value = v.ask ? "" : v.value; };
    const remove = document.createElement("button");
    remove.type = "button";
    remove.textContent = "×";
    remove.title = "Togli la variabile";
    remove.disabled = readonly;
    remove.onclick = () => { x.vars.splice(i, 1); refresh(true); };
    tr.append(cell(name), cell(value), cell(ask), cell(remove));
    body.append(tr);
  });
  table.append(body);
  const add = document.createElement("button");
  add.type = "button";
  add.className = "add";
  add.textContent = "+ Aggiungi variabile";
  add.disabled = readonly;
  add.onclick = () => {
    x.vars.push({ name: "", value: "", ask: false });
    refresh(true);
    [...document.querySelectorAll<HTMLInputElement>(".run-configs .vars tbody tr:last-child input")][0]?.focus();
  };
  box.append(span("caption", "Variabili d'ambiente"), table, add);
  return box;
}
