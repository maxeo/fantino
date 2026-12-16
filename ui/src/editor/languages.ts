// Quale linguaggio colora un file o un blocco di codice Markdown (REQ-113 - REQ-115, REQ-186). C#, Razor e i tipi
// più comuni nei progetti .NET sono pronti da subito; gli altri si scaricano alla prima apertura di un file o di un
// blocco di quel tipo, così chi non li usa non paga memoria (REQ-187).
import { Language, LRLanguage, StreamLanguage, type StreamParser } from "@codemirror/language";
import { c, cpp, dart, java, kotlin, objectiveC, objectiveCpp, scala } from "@codemirror/legacy-modes/mode/clike";
import { css, less, sCSS } from "@codemirror/legacy-modes/mode/css";
import { javascript, json, typescript } from "@codemirror/legacy-modes/mode/javascript";
import { html, xml } from "@codemirror/legacy-modes/mode/xml";
import { csharp } from "./csharp";
import { razor } from "./razor";

type Mode = StreamParser<unknown>;
/** Linguaggio pronto, modo già caricato oppure come scaricarlo. */
type Source = Language | Mode | (() => Promise<Language | Mode>);

// PHP e JSX mancano in legacy-modes, che non capisce i tag dentro JavaScript: per loro le grammatiche di Lezer.
const php = (top?: string) => () => import("@lezer/php").then((m) => LRLanguage.define({ name: "php", parser: top ? m.parser.configure({ top }) : m.parser }));
const jsx = (dialect: string) => () => import("@lezer/javascript").then((m) => LRLanguage.define({ name: dialect, parser: m.parser.configure({ dialect }) }));

/** Per ogni linguaggio (il nome vale anche dopo i tre apici): da dove viene e le estensioni dei file. */
const TABLE: Record<string, [Source, string]> = {
  csharp: [csharp, "cs"],
  razor: [razor, "razor cshtml"],
  xml: [xml, "xml csproj props targets config resx xaml axaml svg slnx nuspec xsd xsl xslt plist"],
  html: [html, "html htm vue svelte"],
  css: [css, "css"],
  scss: [sCSS, "scss"],
  less: [less, "less"],
  javascript: [javascript, "js mjs cjs"],
  typescript: [typescript, "ts mts cts"],
  json: [json, "json jsonc"],
  c: [c, "c h"],
  cpp: [cpp, "cpp cc cxx hpp hh hxx"],
  objectivec: [objectiveC, "m"],
  objectivecpp: [objectiveCpp, "mm"],
  java: [java, "java"],
  kotlin: [kotlin, "kt kts"],
  scala: [scala, "scala"],
  dart: [dart, "dart"],
  markdown: [() => import("../markdown/language").then((m) => m.markdown), "md"],
  python: [() => import("@codemirror/legacy-modes/mode/python").then((m) => m.python), "py"],
  powershell: [() => import("@codemirror/legacy-modes/mode/powershell").then((m) => m.powerShell), "ps1 psm1 psd1"],
  yaml: [() => import("@codemirror/legacy-modes/mode/yaml").then((m) => m.yaml), "yml yaml"],
  shell: [() => import("@codemirror/legacy-modes/mode/shell").then((m) => m.shell), "sh bash zsh"],
  rust: [() => import("@codemirror/legacy-modes/mode/rust").then((m) => m.rust), "rs"],
  toml: [() => import("@codemirror/legacy-modes/mode/toml").then((m) => m.toml), "toml"],
  go: [() => import("@codemirror/legacy-modes/mode/go").then((m) => m.go), "go"],
  swift: [() => import("@codemirror/legacy-modes/mode/swift").then((m) => m.swift), "swift"],
  ruby: [() => import("@codemirror/legacy-modes/mode/ruby").then((m) => m.ruby), "rb rake gemspec"],
  php: [php(), "php"],
  // Nei blocchi Markdown il PHP spesso non inizia con <?php.
  "php-code": [php("Program"), ""],
  sql: [() => import("@codemirror/legacy-modes/mode/sql").then((m) => m.msSQL), "sql"],
  vb: [() => import("@codemirror/legacy-modes/mode/vb").then((m) => m.vb), "vb"],
  fsharp: [() => import("@codemirror/legacy-modes/mode/mllike").then((m) => m.fSharp), "fs fsi fsx"],
  lua: [() => import("@codemirror/legacy-modes/mode/lua").then((m) => m.lua), "lua"],
  perl: [() => import("@codemirror/legacy-modes/mode/perl").then((m) => m.perl), "pl pm"],
  r: [() => import("@codemirror/legacy-modes/mode/r").then((m) => m.r), "r"],
  julia: [() => import("@codemirror/legacy-modes/mode/julia").then((m) => m.julia), "jl"],
  haskell: [() => import("@codemirror/legacy-modes/mode/haskell").then((m) => m.haskell), "hs"],
  erlang: [() => import("@codemirror/legacy-modes/mode/erlang").then((m) => m.erlang), "erl hrl"],
  clojure: [() => import("@codemirror/legacy-modes/mode/clojure").then((m) => m.clojure), "clj cljs cljc edn"],
  lisp: [() => import("@codemirror/legacy-modes/mode/commonlisp").then((m) => m.commonLisp), "lisp lsp el"],
  groovy: [() => import("@codemirror/legacy-modes/mode/groovy").then((m) => m.groovy), "groovy gradle"],
  pascal: [() => import("@codemirror/legacy-modes/mode/pascal").then((m) => m.pascal), "pas dpr"],
  sass: [() => import("@codemirror/legacy-modes/mode/sass").then((m) => m.sass), "sass"],
  cmake: [() => import("@codemirror/legacy-modes/mode/cmake").then((m) => m.cmake), "cmake"],
  dockerfile: [() => import("@codemirror/legacy-modes/mode/dockerfile").then((m) => m.dockerFile), "dockerfile"],
  diff: [() => import("@codemirror/legacy-modes/mode/diff").then((m) => m.diff), "diff patch"],
  protobuf: [() => import("@codemirror/legacy-modes/mode/protobuf").then((m) => m.protobuf), "proto"],
  // Il modo chiama «def» le chiavi e «quote» i valori: si colorano come in TOML.
  ini: [() => import("@codemirror/legacy-modes/mode/properties").then(({ properties: p }): Mode => ({
    ...p,
    token(stream, state) {
      const k = p.token(stream, state);
      return k === "def" ? "property" : k === "quote" ? "string" : k;
    },
  })), "ini cfg properties"],
  latex: [() => import("@codemirror/legacy-modes/mode/stex").then((m) => m.stex), "tex sty ltx"],
  vhdl: [() => import("@codemirror/legacy-modes/mode/vhdl").then((m) => m.vhdl), "vhd vhdl"],
  verilog: [() => import("@codemirror/legacy-modes/mode/verilog").then((m) => m.verilog), "v sv svh"],
  jsx: [jsx("jsx"), "jsx"],
  tsx: [jsx("jsx ts"), "tsx"],
};

/** File riconosciuti dal nome intero (REQ-186). */
const NAMES: Record<string, string> = {
  dockerfile: "dockerfile", containerfile: "dockerfile", "cmakelists.txt": "cmake",
  "cargo.lock": "toml", "poetry.lock": "toml", "uv.lock": "toml", pipfile: "toml",
  gemfile: "ruby", rakefile: "ruby", vagrantfile: "ruby", jenkinsfile: "groovy",
  ".bashrc": "shell", ".bash_profile": "shell", ".bash_aliases": "shell", ".profile": "shell", ".zshrc": "shell", ".zprofile": "shell",
  ".editorconfig": "ini", ".gitconfig": "ini", ".gitmodules": "ini",
};

/** Nomi dei blocchi di codice Markdown (REQ-115) diversi dal nome del linguaggio e dalle estensioni. */
const ALIASES: Record<string, string> = {
  "c#": "csharp", ps: "powershell", pwsh: "powershell", golang: "go", "c++": "cpp", objc: "objectivec", "objective-c": "objectivec",
  "objective-c++": "objectivecpp", php: "php-code", tsql: "sql", mssql: "sql", vbnet: "vb", "vb.net": "vb", "f#": "fsharp",
  elisp: "lisp", "emacs-lisp": "lisp", commonlisp: "lisp", delphi: "pascal", docker: "dockerfile", systemverilog: "verilog",
};

const EXT = new Map<string, string>();
for (const [name, [, exts]] of Object.entries(TABLE)) for (const e of exts.split(" ")) if (e) EXT.set(e, name);

/** Linguaggio del file `path`, dal nome intero o dall'estensione. */
export function fileKind(path: string): string | undefined {
  const name = path.slice(Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1).toLowerCase();
  if (Object.hasOwn(NAMES, name)) return NAMES[name];
  if (name.startsWith("dockerfile.")) return "dockerfile";
  const ext = name.slice(name.lastIndexOf(".") + 1);
  // Di qualunque linguaggio: .fsproj, .vbproj, .vcxproj...
  return name.includes(".") ? EXT.get(ext) ?? (ext.endsWith("proj") ? "xml" : undefined) : undefined;
}

/** Linguaggio di un blocco di codice dal testo dopo i tre apici; mai il Markdown dentro il Markdown. */
export function codeKind(info: string): string | undefined {
  const name = info.trim().split(/[\s{,]/)[0].toLowerCase();
  const kind = Object.hasOwn(ALIASES, name) ? ALIASES[name] : Object.hasOwn(TABLE, name) ? name : fileKind("." + name);
  return kind === "markdown" ? undefined : kind;
}

/** Linguaggi pronti o in arrivo: ognuno si prepara una volta sola, alla prima richiesta; `null` se non è arrivato. */
const loaded = new Map<string, Language | Promise<Language | undefined> | null>();

/** Il linguaggio `kind` se è pronto, altrimenti la promessa del suo arrivo; `undefined` se manca o non si carica. */
export function load(kind: string): Language | Promise<Language | undefined> | undefined {
  let l = loaded.get(kind);
  if (l !== undefined || !Object.hasOwn(TABLE, kind)) return l ?? undefined;
  const source = TABLE[kind][0];
  const make = (s: Language | Mode) => (s instanceof Language ? s : StreamLanguage.define(s));
  if (typeof source !== "function") l = make(source);
  else {
    l = source().then((s) => {
      const ready = make(s);
      loaded.set(kind, ready);
      return ready;
    }, () => {
      // Un pezzo che non arriva lascia il testo senza colori, senza errori e senza riprovare a ogni analisi (REQ-187).
      loaded.set(kind, null);
      return undefined;
    });
  }
  loaded.set(kind, l);
  return l;
}
