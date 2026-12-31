import { existsSync, globSync, readFileSync } from "node:fs";
import { SERVICES } from "./services.ts";

/** The apps that have a picture in dots, for the front page. The picture is `icon.dots.txt` in the app's
 * folder, or `<app>.dots.txt` where a folder still holds several; its name is in services.ts, or in the app.json beside it. One that is `hidden` there, or that neither names, is left out.
 * They come in the order of services.ts, what a home runs before what the engine needs. */
export function drawnApps() {
  const root = new URL("../../../", import.meta.url).pathname;
  const order = ["beside", "catalog", "outside"];
  return globSync("nix/modules/**/*.dots.txt", { cwd: root })
    .map((file) => {
      const [folder, picture] = file.slice(0, -".dots.txt".length).split("/").slice(-2) as [string, string];
      const id = picture === "icon" ? folder : picture;
      const at = SERVICES.findIndex((s) => s.id === id);
      const listed = SERVICES[at];
      const own = `${root}${file.slice(0, file.lastIndexOf("/"))}/app.json`;
      const name = listed?.name ?? (existsSync(own) ? JSON.parse(readFileSync(own, "utf8")).name : undefined);
      return { id, name: String(name), dots: readFileSync(root + file, "utf8"), hidden: listed?.hidden ?? name === undefined, place: order.indexOf(listed?.group ?? "catalog") * 100 + at };
    })
    .filter((a) => !a.hidden)
    .sort((a, b) => a.place - b.place || a.id.localeCompare(b.id));
}
