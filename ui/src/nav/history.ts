import { EditorView } from "@codemirror/view";
import { filesExist, type Recent } from "../api";
import { external } from "../editor/editor";
import type { TextPosition } from "../editor/setup";
import { fileName } from "../files/tab";

type Place = TextPosition & { path: string };
type Direction = -1 | 1;
interface Trail { places: Place[]; at: number }

const position = (view: EditorView, path: string, head = view.state.selection.main.head): Place => {
  const row = view.state.doc.lineAt(head);
  return { path, line: row.number, column: head - row.from + 1 };
};

/** Posizioni dei progetti aperti, aggiornate dalle transazioni dell'editor. */
export class VisitedPositions {
  private trails = new Map<string, Trail>();

  constructor(private project: () => Recent | undefined, private status: (text: string) => void) {}

  record(path: string, view: EditorView, head?: number): void {
    const project = this.project();
    if (project) this.remember(project.path, position(view, path, head));
  }

  /** Posizione da ricordare più tardi con `add`, per esempio la partenza di un salto che può ancora essere annullato. */
  place(path: string, view: EditorView, head?: number): Place {
    return position(view, path, head);
  }

  add(place: Place): void {
    const project = this.project();
    if (project) this.remember(project.path, place);
  }

  /** Aggiorna la posizione corrente senza cancellare le successive, prima di Indietro e Avanti (REQ-575, REQ-576). */
  update(path: string, view: EditorView): void {
    const project = this.project();
    const trail = project && this.trails.get(project.path);
    const current = trail?.places[trail.at];
    if (current?.path === path) Object.assign(current, position(view, path));
    else this.record(path, view);
  }

  forget(project: string): void {
    this.trails.delete(project);
  }

  observe(path: string) {
    const project = this.project();
    return EditorView.updateListener.of((u) => {
      if (!project || u.transactions.some((t) => t.annotation(external))) return;
      const trail = this.trails.get(project.path);
      if (u.docChanged) {
        for (const p of trail?.places ?? []) {
          if (p.path !== path) continue;
          const row = u.startState.doc.line(Math.min(p.line, u.startState.doc.lines));
          const at = u.changes.mapPos(Math.min(row.from + p.column - 1, row.to), 1);
          const next = u.state.doc.lineAt(at);
          Object.assign(p, { line: next.number, column: at - next.from + 1 });
        }
      } else if (u.selectionSet && u.transactions.some((t) => t.isUserEvent("select") && !t.isUserEvent("select.pointer"))) {
        const from = u.startState.doc.lineAt(u.startState.selection.main.head).number;
        const to = position(u.view, path);
        if (Math.abs(to.line - from) <= 20) return;
        const row = u.startState.doc.line(from);
        this.remember(project.path, { path, line: from, column: u.startState.selection.main.head - row.from + 1 });
        this.remember(project.path, to);
      }
    });
  }

  private remember(project: string, place: Place): void {
    let trail = this.trails.get(project);
    if (!trail) {
      trail = { places: [], at: -1 };
      this.trails.set(project, trail);
    }
    const at = trail.at;
    const previous = trail.places[at];
    if (previous?.path === place.path && Math.abs(previous.line - place.line) < 20) {
      trail.places[at] = place;
      return;
    }
    trail.places.splice(at + 1, trail.places.length, place);
    if (trail.places.length > 100) trail.places.shift();
    trail.at = trail.places.length - 1;
  }

  canMove(direction: Direction): boolean {
    const project = this.project();
    const trail = project && this.trails.get(project.path);
    return !!trail?.places[trail.at + direction];
  }

  async move(direction: Direction, open: (place: Place) => Promise<void>): Promise<void> {
    const project = this.project();
    const trail = project && this.trails.get(project.path);
    if (!project || !trail) return;
    const from = trail.at;
    const places = direction > 0 ? trail.places.slice(from + 1) : trail.places.slice(0, from).reverse();
    if (!places.length) return;
    const exists = await filesExist(project.root, places.map((p) => p.path));
    if (project !== this.project() || trail.at !== from) return;
    const next = exists.indexOf(true);
    const missing = next < 0 ? places.length : next;
    if (missing) {
      const first = direction > 0 ? from + 1 : from - missing;
      trail.places.splice(first, missing);
      if (direction < 0) trail.at -= missing;
    }
    if (next >= 0) {
      trail.at += direction;
      await open(places[next]);
    }
    if (missing && project === this.project()) this.status(`${fileName(places[missing - 1].path)} non esiste più`);
  }
}
