import type { Mermarch, Problem } from "./mermarch.js";

/** Starts Mermarch the first time, and gives the same one after that. */
export function start(): Promise<Mermarch>;

/** Swaps every `pre.mermarch`, `div.mermarch` and Markdown `mermarch` block
 * under `root` for a drawing. Importing this module does it once for the page. */
export function drawAll(root?: ParentNode): MermarchDiagram[];

/** `<mermarch-diagram src view theme alt interactive>`. It fires
 * `mermarch-drawn` each time it has drawn, or failed to. */
export class MermarchDiagram extends HTMLElement {
  /** What it draws. Setting this draws again. */
  source: string;
}

declare global {
  interface HTMLElementTagNameMap {
    "mermarch-diagram": MermarchDiagram;
  }
  interface HTMLElementEventMap {
    "mermarch-drawn": CustomEvent<{ problems: Problem[] }>;
  }
}
