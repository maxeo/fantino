// Icone come in Rider: sigle colorate per i linguaggi, disegni per gli altri file. Niente simboli presi dai caratteri
// del sistema, che su Linux possono mancare (REQ-8).
import { type Role, roles } from "./nesting";

const EXT: Record<string, [string, string]> = {
  cs: ["C#", "green"], razor: ["@", "purple"], cshtml: ["@", "purple"], sln: ["S", "purple"], slnx: ["S", "purple"],
  json: ["{}", "yellow"], xml: ["<>", "orange"], config: ["<>", "orange"], props: ["<>", "orange"], targets: ["<>", "orange"], xaml: ["<>", "blue"], user: ["<>", "gray"],
  html: ["<>", "orange"], css: ["#", "blue"], scss: ["#", "pink"], js: ["JS", "yellow"], mjs: ["JS", "yellow"], ts: ["TS", "blue"],
  md: ["M↓", "blue"], resx: ["R", "orange"], sql: ["DB", "orange"], yml: ["Y", "pink"], yaml: ["Y", "pink"],
  ps1: [">_", "blue"], sh: [">_", "green"], cmd: [">_", "gray"], bat: [">_", "gray"], py: ["Py", "yellow"], rs: ["Rs", "orange"], toml: ["T", "gray"],
  vb: ["VB", "blue"], fs: ["F#", "blue"], less: ["#", "blue"], jsx: ["JS", "yellow"], cjs: ["JS", "yellow"], tsx: ["TS", "blue"],
  xsl: ["<>", "orange"], xslt: ["<>", "orange"], xsd: ["<>", "orange"], nuspec: ["<>", "orange"], manifest: ["<>", "orange"], htm: ["<>", "orange"],
  // Linguaggi di REQ-186
  go: ["Go", "blue"], c: ["C", "blue"], h: ["H", "purple"], cpp: ["C++", "blue"], cc: ["C++", "blue"], cxx: ["C++", "blue"], hpp: ["H", "purple"],
  java: ["J", "orange"], kt: ["Kt", "purple"], kts: ["Kt", "purple"], scala: ["Sc", "red"], dart: ["Dt", "blue"], swift: ["Sw", "orange"],
  rb: ["Rb", "red"], php: ["PHP", "purple"], lua: ["Lu", "blue"], pl: ["Pl", "blue"], r: ["R", "blue"], jl: ["Ju", "purple"], hs: ["Hs", "purple"],
  erl: ["Er", "red"], clj: ["Cj", "green"], groovy: ["Gy", "blue"], gradle: ["G", "green"], pas: ["Pa", "blue"], sass: ["#", "pink"],
  proto: ["Pb", "green"], tex: ["Tx", "green"], diff: ["+-", "green"], patch: ["+-", "green"], vue: ["V", "green"], svelte: ["S", "orange"],
  mts: ["TS", "blue"], cts: ["TS", "blue"], jsonc: ["{}", "yellow"], psm1: [">_", "blue"], psd1: [">_", "blue"], bash: [">_", "green"], zsh: [">_", "green"],
  fsx: ["F#", "blue"], fsi: ["F#", "blue"], axaml: ["<>", "blue"],
};

const PAGE = "M3.5 1h5.8L12.5 4v9h-9zM9.2 1v3.1h3.2";
/** Disegni su 16x14, solo contorno. */
const SHAPES = {
  file: PAGE,
  text: `${PAGE}M5.5 6.4h5M5.5 8.5h5M5.5 10.6h3`,
  image: "M2 2h12v10H2zM2.3 10.6l3.4-3.8 2.7 2.8 1.8-1.7 3.5 3.3M10.3 4.7h.9v.9h-.9z",
  app: "M2 2h12v10H2zM2 4.8h12M4 3.4h.4M6 3.4h.4",
  library: "M8 1l5.4 2.9v6.2L8 13l-5.4-2.9V3.9zM2.8 4L8 6.9 13.2 4M8 6.9V13",
  key: "M5.2 9.6a2.6 2.6 0 1 0 0-5.2 2.6 2.6 0 0 0 0 5.2zM7.8 7h6.4v2.6M11.6 7v2",
  archive: "M3 1.5h10v11H3zM8 1.5v1.4M8 4.2v1.4M6.8 7.4h2.4v2.8H6.8z",
  table: "M2 2h12v10H2zM2 5.3h12M2 8.7h12M6.4 2v10",
  slides: "M2 2h12v8H2zM8 10v2.6M5.6 12.8h4.8M5 7.6V5.8M8 7.6V4.2M11 7.6V5",
  audio: "M6 10.8V2.6l6.4-1.2v8.2M6 10.8a1.7 1.4 0 1 1-3.4 0 1.7 1.4 0 0 1 3.4 0zM12.4 9.6a1.7 1.4 0 1 1-3.4 0 1.7 1.4 0 0 1 3.4 0z",
  video: "M2 2h12v10H2zM6.6 4.6v4.8L10.6 7z",
  font: "M3 12.4L7.4 1.6h1.2L13 12.4M4.7 8.4h6.6",
  database: "M3 3.4c0-2.4 10-2.4 10 0s-10 2.4-10 0zM3 3.4v7.2c0 2.4 10 2.4 10 0V3.4M3 7c0 2.4 10 2.4 10 0",
  lock: "M3.6 6.4h8.8v6.2H3.6zM5.4 6.4V4.2a2.6 2.6 0 0 1 5.2 0v2.2",
  settings: "M2 3.4h6.2M11.6 3.4H14M2 10.6h2.4M7.8 10.6H14M8.2 1.7h3.4v3.4H8.2zM4.4 8.9h3.4v3.4H4.4z",
  git: "M4.6 4.8v4.4M4.6 4.8a1.6 1.6 0 1 0 0-3.2 1.6 1.6 0 0 0 0 3.2zM4.6 12.4a1.6 1.6 0 1 0 0-3.2 1.6 1.6 0 0 0 0 3.2zM11.4 5.8a1.6 1.6 0 1 0 0-3.2 1.6 1.6 0 0 0 0 3.2zM11.4 5.8c0 2.6-6.8 1.2-6.8 3.4",
  form: "M2 1.5h12v11H2zM2 4.3h12M4.2 6.8h2.6M8.6 6h3.2v1.7H8.6zM4.2 9.9h2.6M8.6 9.1h3.2v1.7H8.6z",
  component: "M2.2 1.5h4.6v4.6H2.2zM9.2 1.5h4.6v4.6H9.2zM2.2 8h4.6v4.6H2.2zM9.2 10.3h4.6M11.5 8v4.6",
  page: `${PAGE}M6.6 6.6L4.9 8.4l1.7 1.8M9.4 6.6l1.7 1.8-1.7 1.8`,
  window: "M2 1.5h12v11H2zM2 4.3h12M8 4.3v8.2M9.8 2.9h.4M11.7 2.9h.4",
};
type Shape = keyof typeof SHAPES;

const DRAWN: Record<string, [Shape, string]> = {};
const draw = (shape: Shape, color: string, names: string) => { for (const n of names.split(" ")) DRAWN[n] = [shape, color]; };
draw("text", "gray", "txt log license readme changelog notice");
draw("image", "green", "png jpg jpeg gif bmp ico webp tif tiff avif cur");
draw("image", "yellow", "svg");
draw("app", "blue", "exe msi msix appx com");
draw("library", "gray", "dll so dylib lib pdb winmd");
draw("archive", "orange", "zip 7z rar gz tar tgz nupkg snupkg cab jar");
draw("key", "yellow", "pfx p12 snk pem key cer crt der p7b pub");
draw("text", "blue", "doc docx rtf odt");
draw("text", "red", "pdf");
draw("table", "green", "xls xlsx csv tsv ods");
draw("slides", "orange", "ppt pptx odp");
draw("audio", "purple", "mp3 wav ogg flac m4a wma");
draw("video", "purple", "mp4 webm mkv mov avi wmv");
draw("font", "gray", "ttf otf woff woff2 eot");
draw("database", "orange", "db sqlite sqlite3 mdf ldf mdb accdb bak");
draw("lock", "gray", "lock");
draw("settings", "gray", "editorconfig ini env conf cfg settings ruleset iss reg dockerfile makefile npmrc properties");
draw("git", "orange", "gitignore gitattributes gitmodules gitkeep gitconfig");

/** Ruoli dei file del progetto attivo (REQ-188). */
let mains = new Map<string, Role>();
export function setMains(paths: string[]): void {
  mains = roles(paths);
}

function drawing(i: HTMLElement, shape: Shape, color: string): HTMLElement {
  i.className = `ic draw ${color}`;
  i.dataset.shape = shape;
  i.innerHTML = `<svg width="16" height="14" viewBox="0 0 16 14" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linejoin="round"><path d="${SHAPES[shape]}"/></svg>`;
  return i;
}

export type Icon = "folder" | "solution" | "project" | "file";

/** `name`: nome del file o, per i file del progetto attivo, il percorso, da cui si riconoscono form e componenti. */
export function icon(kind: Icon, name = ""): HTMLElement {
  const i = document.createElement("span");
  if (kind === "folder") {
    i.className = "ic folder";
    return i;
  }
  const ext = name.slice(name.lastIndexOf(".") + 1).toLowerCase();
  // Di qualunque linguaggio: .csproj, .fsproj, .vbproj...
  if (kind === "file" && ext.endsWith("proj")) {
    i.className = "ic gear";
    return i;
  }
  const role = kind === "file" ? mains.get(name.toLowerCase()) : undefined;
  if (role) return drawing(i, role, EXT[ext][1]);
  const drawn = kind === "file" && !Object.hasOwn(EXT, ext) ? (Object.hasOwn(DRAWN, ext) ? DRAWN[ext] : (["file", "gray"] as const)) : undefined;
  if (drawn) return drawing(i, drawn[0], drawn[1]);
  const [text, color] = kind === "solution" ? EXT.sln : kind === "project" ? EXT.cs : EXT[ext];
  i.className = `ic ${color}${kind === "file" ? "" : " box"}`;
  i.textContent = text;
  return i;
}
