// Finestra di creazione, rinomina, spostamento ed eliminazione. Resta aperta se l'operazione non riesce, con l'errore
// sotto la casella (REQ-290).
import { span } from "../api";

/** Esito del controllo del testo: `go` è ciò che l'operazione deve fare, assente se non si può confermare. */
export interface Verdict<T> { go?: T; error?: string; hint?: string }

export interface Form<T> {
  title: string;
  text?: string;
  ok: string;
  input?: {
    label: string;
    value: string;
    /** Quanti caratteri selezionare all'apertura; tutti se assente. */
    select?: number;
    placeholder?: string;
    /** Proposte mentre si scrive. */
    suggest?: (value: string) => string[];
  };
  check: (value: string, linked: boolean) => Promise<Verdict<T>>;
  /** File collegati con il loro nuovo nome (REQ-286). */
  linked?: (value: string) => string[];
  /** Avvisi in grigio. */
  notes?: (linked: boolean) => string[];
  /** Restituisce l'errore da mostrare; senza errore la finestra si chiude. */
  run?: (go: T) => Promise<string | undefined>;
}

/** Ciò che si è confermato, o `undefined` con «Annulla». */
export function askEntry<T>(f: Form<T>): Promise<T | undefined> {
  const dialog = document.createElement("dialog");
  dialog.className = "confirm identity entry";
  dialog.append(span("title", f.title));
  if (f.text) dialog.append(span("text", f.text));
  const input = document.createElement("input");
  const error = span("error", "");
  const list = span("suggest", "");
  let offered: string[] = [];
  let sel = -1;
  let go: T | undefined;
  let turn = 0;
  let checking = Promise.resolve();
  let busy = false;

  const button = (text: string, run: () => void) => {
    const b = document.createElement("button");
    b.textContent = text;
    b.onclick = run;
    return b;
  };
  const ok = button(f.ok, () => void submit());
  const cancel = button("Annulla", () => dialog.close());
  ok.className = "primary";

  const apply = document.createElement("input");
  apply.type = "checkbox";
  apply.checked = true;
  const linked = () => !!f.linked && apply.checked;
  const others = span("list", "");
  const notes = span("notes", "");
  const say = (text: string, hint = false) => {
    error.textContent = text;
    error.classList.toggle("hint", hint);
  };
  const check = () => {
    const id = ++turn;
    ok.disabled = true;
    const value = input.value;
    others.replaceChildren(...(f.linked?.(value) ?? []).map((i) => span("item", i)));
    others.classList.toggle("off", !linked());
    notes.replaceChildren(...(f.notes?.(linked()) ?? []).map((n) => span("text", n)));
    checking = f.check(value, linked()).then((v) => {
      if (id !== turn) return;
      go = v.go;
      say(v.error ?? v.hint ?? "", !v.error);
      ok.disabled = go === undefined;
    });
  };
  const offer = (items: string[]) => {
    offered = items;
    sel = -1;
    list.replaceChildren(...items.map((i) => {
      const s = span("item", i);
      s.onmousedown = (e) => e.preventDefault();
      s.onclick = () => take(i);
      return s;
    }));
    list.hidden = !items.length;
  };
  const take = (text: string) => {
    input.value = text;
    offer([]);
    check();
  };
  const submit = async () => {
    await checking;
    if (busy || ok.disabled || !dialog.open) return;
    if (f.run) {
      busy = input.readOnly = ok.disabled = cancel.disabled = apply.disabled = true;
      const why = await f.run(go!).catch(String);
      busy = input.readOnly = ok.disabled = cancel.disabled = apply.disabled = false;
      if (why) {
        say(why);
        return input.focus();
      }
    }
    dialog.close("ok");
  };

  if (f.input) {
    const box = document.createElement("label");
    input.spellcheck = false;
    input.autocomplete = "off";
    input.value = f.input.value;
    input.placeholder = f.input.placeholder ?? "";
    input.oninput = () => {
      if (f.input!.suggest) offer(f.input!.suggest(input.value));
      check();
    };
    box.append(span("label", f.input.label), input, error);
    dialog.append(box, list);
    offer([]);
  }
  if (f.linked) {
    const box = document.createElement("label");
    box.className = "go";
    box.append(apply, "Applica anche ai file collegati");
    apply.onchange = check;
    dialog.append(box, others);
  }
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  buttons.append(ok, cancel);
  dialog.append(notes, buttons);

  input.addEventListener("keydown", (k) => {
    const step = ["ArrowUp", "ArrowDown"].indexOf(k.key);
    if (step >= 0 && offered.length) {
      sel = sel < 0 ? (step ? 0 : offered.length - 1) : (sel + (step ? 1 : -1) + offered.length) % offered.length;
      [...list.children].forEach((c, i) => c.classList.toggle("sel", i === sel));
      list.children[sel].scrollIntoView({ block: "nearest" });
    } else if (k.key === "Enter") {
      if (sel >= 0) take(offered[sel]);
      else void submit();
    } else return;
    k.preventDefault();
  });
  dialog.addEventListener("cancel", (e) => { if (busy) e.preventDefault(); });
  check();
  document.body.append(dialog);
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      dialog.remove();
      resolve(dialog.returnValue === "ok" ? go : undefined);
    });
    dialog.showModal();
    if (f.input) {
      input.focus();
      input.setSelectionRange(0, f.input.select ?? input.value.length);
    } else cancel.focus();
  });
}
