import { existsSync, globSync, readFileSync } from "node:fs";
import { SERVICES } from "./services.ts";

/** How many apps the front page shows. */
const FRONT = 16;
const root = new URL("../../../", import.meta.url).pathname;

/** The picture in dots: `icon.dots.txt` in the app's folder, or `<app>.dots.txt` where a folder still
 * holds several. */
const dotsOf = (id: string) => {
  const [file] = globSync([`nix/modules/**/${id}/icon.dots.txt`, `nix/modules/**/${id}.dots.txt`], { cwd: root });
  if (file === undefined) throw new Error(`the front page shows ${id}, which has no picture`);
  return readFileSync(root + file, "utf8");
};

/** The apps on the front page. The ones chosen say `front` in services.ts and always stand, so a new
 * picture changes nothing here. An app that is a folder with an app.json is named by no file outside it:
 * those fill the places left, by id, as folders.ts shows them (none that is `hidden`, no reader). What
 * people use comes first and what the engine runs last; the shelf shows the first six. */
export function frontApps() {
  const chosen = SERVICES.filter((s) => s.front);
  const hidden = new Set(SERVICES.filter((s) => s.hidden).map((s) => s.id));
  const folders = globSync(["nix/modules/*/app.json", "nix/modules/*/*/app.json"], { cwd: root })
    .map((file) => ({ at: root + file.slice(0, file.lastIndexOf("/")), name: String(JSON.parse(readFileSync(root + file, "utf8")).name) }))
    .map(({ at, name }) => ({ at, name, id: at.slice(at.lastIndexOf("/") + 1) }))
    .filter(({ at, id }) => existsSync(`${at}/icon.dots.txt`) && !hidden.has(id) && !existsSync(`${at}/code/code.json`))
    .sort((a, b) => a.id.localeCompare(b.id))
    .slice(0, Math.max(0, FRONT - chosen.length));
  const engine = chosen.filter((s) => s.group === "catalog");
  return [...chosen.filter((s) => s.group !== "catalog"), ...folders, ...engine].map(({ id, name }) => ({ id, name, dots: dotsOf(id) }));
}
