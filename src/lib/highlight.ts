import Prism from "prismjs";
import "prismjs/components/prism-markup";
import "prismjs/components/prism-css";
import "prismjs/components/prism-clike";
import "prismjs/components/prism-javascript";
import "prismjs/components/prism-typescript";
import "prismjs/components/prism-jsx";
import "prismjs/components/prism-tsx";
import "prismjs/components/prism-json";
import "prismjs/components/prism-python";
import "prismjs/components/prism-c";
import "prismjs/components/prism-cpp";
import "prismjs/components/prism-rust";
import "prismjs/components/prism-bash";
import "prismjs/components/prism-powershell";
import "prismjs/components/prism-sql";
import "prismjs/components/prism-java";
import "prismjs/components/prism-go";
import "prismjs/components/prism-csharp";
import "prismjs/components/prism-toml";
import "prismjs/components/prism-yaml";
import "prismjs/components/prism-ini";
import "prismjs/components/prism-markdown";

export const MAX_HIGHLIGHT_CHARS = 300_000;

const fenceAliases: Record<string, string> = {
  py: "python",
  python: "python",
  c: "c",
  h: "c",
  cpp: "cpp",
  "c++": "cpp",
  cxx: "cpp",
  rs: "rust",
  rust: "rust",
  js: "javascript",
  javascript: "javascript",
  mjs: "javascript",
  jsx: "jsx",
  ts: "typescript",
  typescript: "typescript",
  tsx: "tsx",
  json: "json",
  jsonc: "json",
  md: "markdown",
  markdown: "markdown",
  toml: "toml",
  yaml: "yaml",
  yml: "yaml",
  ini: "ini",
  cfg: "ini",
  sh: "bash",
  bash: "bash",
  shell: "bash",
  zsh: "bash",
  ps1: "powershell",
  powershell: "powershell",
  html: "markup",
  htm: "markup",
  xml: "markup",
  svg: "markup",
  css: "css",
  scss: "css",
  less: "css",
  sql: "sql",
  java: "java",
  go: "go",
  cs: "csharp",
  "c#": "csharp",
  csharp: "csharp",
};

const languageByExtension: Record<string, string> = {
  py: "python",
  pyw: "python",
  c: "c",
  h: "c",
  cpp: "cpp",
  cxx: "cpp",
  hpp: "cpp",
  hxx: "cpp",
  cc: "cpp",
  rs: "rust",
  js: "javascript",
  mjs: "javascript",
  cjs: "javascript",
  jsx: "jsx",
  ts: "typescript",
  mts: "typescript",
  tsx: "tsx",
  json: "json",
  jsonc: "json",
  json5: "json",
  jsonl: "json",
  ndjson: "json",
  md: "markdown",
  markdown: "markdown",
  mdx: "markdown",
  toml: "toml",
  yaml: "yaml",
  yml: "yaml",
  ini: "ini",
  cfg: "ini",
  conf: "ini",
  sh: "bash",
  bash: "bash",
  zsh: "bash",
  ps1: "powershell",
  psm1: "powershell",
  html: "markup",
  htm: "markup",
  xml: "markup",
  svg: "markup",
  css: "css",
  scss: "css",
  less: "css",
  sql: "sql",
  java: "java",
  go: "go",
  cs: "csharp",
};

export function normalizeFenceLanguage(
  language: string | null | undefined,
): string | null {
  if (!language) return null;
  const first = language.trim().toLowerCase().split(/\s+/)[0];
  if (!first) return null;
  return fenceAliases[first] ?? null;
}

export function languageForPath(path: string): string | null {
  const name = path.replace(/\\/g, "/").split("/").pop() ?? "";
  const extension = name.includes(".")
    ? name.split(".").pop()?.toLowerCase()
    : "";
  if (!extension) return null;
  return languageByExtension[extension] ?? null;
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

export function highlightCode(code: string, language: string | null): string {
  if (!language) return escapeHtml(code);
  const grammar = Prism.languages[language];
  if (!grammar) return escapeHtml(code);

  try {
    return Prism.highlight(code, grammar, language);
  } catch {
    return escapeHtml(code);
  }
}
