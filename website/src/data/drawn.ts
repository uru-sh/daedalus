import { globSync, readFileSync } from "node:fs";
import { SERVICES } from "./services.ts";

/** The apps that have a picture in dots, for the front page. The picture is `<app>.dots.txt` in the app's
 * folder; its name is in services.ts, or in the app.json beside it. One that is `hidden` there is left out.
 * They come in the order of services.ts, what a home runs before what the engine needs. */
export function drawnApps() {
  const root = new URL("../../../", import.meta.url).pathname;
  const order = ["beside", "catalog", "outside"];
  return globSync("nix/modules/**/*.dots.txt", { cwd: root })
    .map((file) => {
      const id = file.slice(file.lastIndexOf("/") + 1, -".dots.txt".length);
      const at = SERVICES.findIndex((s) => s.id === id);
      const listed = SERVICES[at];
      const name = listed?.name ?? JSON.parse(readFileSync(`${root}${file.slice(0, file.lastIndexOf("/"))}/app.json`, "utf8")).name;
      return { id, name: String(name), dots: readFileSync(root + file, "utf8"), hidden: listed?.hidden, place: order.indexOf(listed?.group ?? "catalog") * 100 + at };
    })
    .filter((a) => !a.hidden)
    .sort((a, b) => a.place - b.place || a.id.localeCompare(b.id));
}
