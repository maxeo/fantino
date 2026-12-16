// Icone come in Rider: sigle colorate per i file, disegni solo dove servono.
const EXT: Record<string, [string, string]> = {
  cs: ["C#", "green"], razor: ["@", "purple"], cshtml: ["@", "purple"], sln: ["S", "purple"], slnx: ["S", "purple"],
  json: ["{}", "yellow"], xml: ["<>", "orange"], config: ["<>", "orange"], props: ["<>", "orange"], targets: ["<>", "orange"], xaml: ["<>", "blue"], user: ["<>", "gray"],
  html: ["<>", "orange"], css: ["#", "blue"], scss: ["#", "pink"], js: ["JS", "yellow"], mjs: ["JS", "yellow"], ts: ["TS", "blue"],
  md: ["M↓", "blue"], txt: ["≡", "gray"], resx: ["R", "orange"], sql: ["DB", "orange"], yml: ["Y", "pink"], yaml: ["Y", "pink"],
  ps1: [">_", "blue"], sh: [">_", "green"], cmd: [">_", "gray"], bat: [">_", "gray"], py: ["Py", "yellow"], rs: ["Rs", "orange"], toml: ["T", "gray"],
  png: ["▣", "green"], jpg: ["▣", "green"], jpeg: ["▣", "green"], gif: ["▣", "green"], bmp: ["▣", "green"], ico: ["▣", "green"], svg: ["▣", "yellow"],
  editorconfig: ["⚙", "gray"], gitignore: ["⊘", "gray"], gitattributes: ["⊘", "gray"],
};

export type Icon = "folder" | "solution" | "project" | "file";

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
  const [text, color] = kind === "solution" ? EXT.sln : kind === "project" ? EXT.cs : EXT[ext] ?? ["≡", "gray"];
  i.className = `ic ${color}${kind === "file" ? "" : " box"}`;
  i.textContent = text;
  return i;
}
