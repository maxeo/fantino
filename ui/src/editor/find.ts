// Cerca e sostituisci nel file: Ctrl+F solo la ricerca, Ctrl+R anche la sostituzione.
import { type EditorState, StateEffect, StateField } from "@codemirror/state";
import { type EditorView, type Panel, type ViewUpdate, runScopeHandlers } from "@codemirror/view";
import {
  SearchQuery, closeSearchPanel, findNext, findPrevious, getSearchQuery, openSearchPanel, replaceAll, replaceNext, search, searchPanelOpen, selectMatches, setSearchQuery,
} from "@codemirror/search";

const setReplace = StateEffect.define<boolean>();
const replacing = StateField.define<boolean>({
  create: () => false,
  update: (v, tr) => tr.effects.reduce((a, e) => (e.is(setReplace) ? e.value : a), v),
});

// Messaggi più comuni del motore delle espressioni regolari, in italiano.
const REGEX_ERRORS: [RegExp, string][] = [
  [/Unterminated group/, "gruppo non chiuso"],
  [/Unmatched '\)'/, "parentesi chiusa senza quella aperta"],
  [/Unterminated character class/, "classe di caratteri non chiusa"],
  [/Nothing to repeat/, "quantificatore senza niente da ripetere"],
  [/\\ at end of pattern/, "barra rovesciata alla fine"],
  [/Invalid group/, "gruppo non valido"],
  [/numbers out of order/, "quantificatore con i numeri invertiti"],
  [/Invalid escape/, "sequenza di escape non valida"],
];

function regexError(q: SearchQuery): string {
  try {
    new RegExp(q.search, "u");
    return "Espressione regolare non valida";
  } catch (e) {
    const raw = String((e as Error).message ?? e);
    const known = REGEX_ERRORS.find(([r]) => r.test(raw));
    return `Espressione regolare non valida: ${known ? known[1] : raw}`;
  }
}

function hasMatch(q: SearchQuery, state: EditorState): boolean {
  return !q.getCursor(state).next().done;
}

/** Ultima ricerca, riproposta nelle altre schede. */
let last: SearchQuery | undefined;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]>, ...children: (Node | string)[]): HTMLElementTagNameMap[K] {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
}

class FindPanel implements Panel {
  dom: HTMLElement;
  top = true;
  private search: HTMLInputElement;
  private replace: HTMLInputElement;
  private second: HTMLElement;
  private options: Record<"caseSensitive" | "wholeWord" | "regexp", HTMLInputElement>;

  constructor(private view: EditorView) {
    const q = getSearchQuery(view.state);
    const input = () => this.commit();
    this.search = el("input", { value: q.search, placeholder: "Cerca", spellcheck: false, oninput: input });
    this.search.setAttribute("main-field", "true");
    this.replace = el("input", { value: q.replace, placeholder: "Sostituisci con", spellcheck: false, oninput: input });
    const option = (label: string, title: string, checked: boolean) => {
      const box = el("input", { type: "checkbox", checked, onchange: input });
      return { box, label: el("label", { title }, box, label) };
    };
    const cs = option("Cc", "Maiuscole/minuscole", q.caseSensitive);
    const ww = option("W", "Parola intera", q.wholeWord);
    const re = option(".*", "Espressione regolare", q.regexp);
    this.options = { caseSensitive: cs.box, wholeWord: ww.box, regexp: re.box };
    const button = (text: string, run: () => void, title = "") => el("button", { type: "button", textContent: text, title, onclick: run });
    const close = el("button", { type: "button", className: "close", textContent: "×", title: "Chiudi (Esc)", onclick: () => this.close() });
    this.second = el("div", { className: "row" }, this.replace,
      button("Sostituisci", () => replaceNext(view)), button("Sostituisci tutto", () => replaceAll(view)));
    this.dom = el("div", { className: "cm-find", onkeydown: (e: KeyboardEvent) => this.key(e) },
      el("div", { className: "row" }, this.search, cs.label, ww.label, re.label,
        button("Precedente", () => findPrevious(view), "Maiusc+Invio"), button("Successivo", () => findNext(view), "Invio"),
        button("Seleziona tutti", () => selectMatches(view)), close),
      this.second);
    this.sync();
  }

  mount(): void {
    this.search.select();
  }

  update(u: ViewUpdate): void {
    for (const tr of u.transactions) for (const e of tr.effects) {
      if (e.is(setSearchQuery) && !e.value.eq(this.query())) this.fill(e.value);
    }
    if (u.docChanged || u.transactions.some((tr) => tr.effects.length) || u.startState.readOnly !== u.state.readOnly) this.sync();
  }

  private query(): SearchQuery {
    const o = this.options;
    return new SearchQuery({
      search: this.search.value, replace: this.replace.value,
      caseSensitive: o.caseSensitive.checked, wholeWord: o.wholeWord.checked, regexp: o.regexp.checked,
    });
  }

  private fill(q: SearchQuery): void {
    this.search.value = q.search;
    this.replace.value = q.replace;
    this.options.caseSensitive.checked = q.caseSensitive;
    this.options.wholeWord.checked = q.wholeWord;
    this.options.regexp.checked = q.regexp;
  }

  private commit(): void {
    const q = this.query();
    if (!q.eq(getSearchQuery(this.view.state))) this.view.dispatch({ effects: setSearchQuery.of(q) });
    last = q;
  }

  /** Seconda riga e casella rossa quando non c'è nulla da trovare. */
  private sync(): void {
    const state = this.view.state;
    this.second.hidden = !state.field(replacing) || state.readOnly;
    const q = getSearchQuery(state);
    const bad = !!q.search && (!q.valid || !hasMatch(q, state));
    this.search.classList.toggle("bad", bad);
    this.search.title = q.search && !q.valid ? regexError(q) : bad ? "Nessuna corrispondenza" : "";
  }

  private close(): void {
    closeSearchPanel(this.view);
    this.view.focus();
  }

  private key(e: KeyboardEvent): void {
    if (e.key === "Escape") this.close();
    else if (e.key === "Enter" && e.target === this.search) (e.shiftKey ? findPrevious : findNext)(this.view);
    else if (e.key === "Enter" && e.target === this.replace) replaceNext(this.view);
    else {
      if (runScopeHandlers(this.view, e, "search-panel")) e.preventDefault();
      return;
    }
    e.preventDefault();
  }
}

export const find = [search({ top: true, createPanel: (view) => new FindPanel(view) }), replacing];

/** Apre il pannello; con il testo selezionato su una sola riga la ricerca parte da quello. */
export function openFind(view: EditorView, replace: boolean): void {
  const before = searchPanelOpen(view.state) ? getSearchQuery(view.state) : last ?? getSearchQuery(view.state);
  const sel = view.state.selection.main;
  const text = view.state.sliceDoc(sel.from, sel.to);
  const single = !sel.empty && !/[\r\n]/.test(text);
  view.dispatch({ effects: setReplace.of(replace) });
  openSearchPanel(view);
  const q = new SearchQuery({ ...before, search: single ? (before.regexp ? text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") : text) : before.search });
  view.dispatch({ effects: setSearchQuery.of(q) });
  last = q;
  const input = view.dom.querySelector<HTMLInputElement>(".cm-find [main-field]");
  input?.focus();
  input?.select();
}
