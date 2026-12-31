export interface Options {
  /** Included sources, themes, fonts and pictures, by path from the project's
   * folder, such as `shared/network.mermarch` or `brand/logo.svg`. The icon
   * `azure/Key-Vaults` is the file `azure/Key-Vaults.svg`, or one that ends in
   * `.png`, `.jpg`, `.jpeg` or `.webp`. */
  files?: Record<string, string | Uint8Array | ArrayBuffer>;
  /** The name of a theme, or the path of one in `files`. It wins over the
   * theme in the source. */
  theme?: string;
  /** It wins over the view in the source. */
  view?: "flow" | "layers" | "map" | "board" | "concepts" | "entities" | "matrix" | "transit" | "meaning" | "focus";
  /** For `draw`, adds the title, caption, footer and border that the source
   * and the theme ask for. */
  standalone?: boolean;
  /** What to call the source in problems. */
  name?: string;
}

export interface Problem {
  severity: "error" | "warning";
  /** Stays the same when the message is reworded, such as `E217`. */
  code: string;
  /** Lines and columns count from 1. The line is 0 when it's about the whole
   * drawing. `file` is the source's name or a path in `files`. */
  at: { file: string; line: number; col: number; len: number };
  message: string;
  /** The word to use instead, when one is close. */
  suggest?: string;
  /** What went wrong inside, when Mermarch itself stopped (`E499`). */
  detail?: string;
}

export interface Drawing {
  /** Missing when a problem is an error. */
  svg?: string;
  /** In CSS pixels. */
  width?: number;
  height?: number;
  problems: Problem[];
}

export interface Mermarch {
  draw(source: string, options?: Options): Drawing;
  /** The same problems as `draw`, without the drawing. */
  check(source: string, options?: Options): { problems: Problem[] };
  /** Everything the source says, as the command line's `model` writes it. It's
   * there even when there are errors. */
  model(source: string, options?: Options): { model?: unknown; problems: Problem[] };
  /** The interactive page as one HTML document that needs nothing else. Give it
   * to an `iframe` through `srcdoc`, with `sandbox="allow-scripts"`. */
  page(source: string, options?: Options): { html?: string; problems: Problem[] };
  mermaid(source: string, options?: Options): { text?: string; problems: Problem[] };
}

/** Starts Mermarch. It loads `mermarch.wasm` from beside the module, or from
 * where you say. After this, every call answers straight away. */
export function load(from?: string | URL | Response | Promise<Response> | BufferSource | WebAssembly.Module): Promise<Mermarch>;
