// Every example, as it is and in every view, for the tests to draw.
import { readdirSync, readFileSync } from "node:fs";

const dir = new URL("../../../../examples/", import.meta.url);

/** Every file under the examples, by path. */
export const files = Object.fromEntries(readdirSync(dir, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => {
  const path = `${f.parentPath}/${f.name}`;
  return [path.slice(dir.pathname.length).replace(/^\//, ""), readFileSync(path)];
}));

export const sources = Object.entries(files).filter(([n]) => /^[^/.]+\.mermarch$/.test(n)).flatMap(([name, data]) => {
  const source = data.toString();
  return [undefined, "flow", "layers", "map", "board", "concepts", "entities", "matrix", "transit", "meaning"].map((view) => {
    const columns = view === "board" && !/^columns /m.test(source) ? '\ncolumns "Now", "Next"\n' : "";
    return { name, view, source: source + columns };
  });
});
