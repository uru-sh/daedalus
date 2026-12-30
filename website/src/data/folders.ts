import { SERVICES, type Service } from "./services";

/** The apps that are a folder with an app.json: name and picture come from the folder, and no file here names them. A group's are one folder deeper. */
const names = import.meta.glob(["../../../nix/modules/*/app.json", "../../../nix/modules/*/*/app.json"], { eager: true, import: "name" }) as Record<string, string>;
const icons = import.meta.glob(["../../../nix/modules/*/icon.*", "../../../nix/modules/*/*/icon.*"], { eager: true, query: "?url", import: "default" }) as Record<string, string>;
/** Those whose code reads something on a computer are a part of the agent, and no service. */
const readers = import.meta.glob("../../../nix/modules/*/code/code.json", { eager: true, import: "reader" }) as Record<string, unknown>;

const dir = (path: string) => path.slice(0, path.lastIndexOf("/"));
const isReader = (at: string) => `${at}/code/code.json` in readers;
const pictures = new Map(Object.entries(icons).map(([path, url]) => [dir(path), url]));

export const FOLDERS: { id: string; name: string; icon: string }[] = Object.entries(names).flatMap(([path, name]) => {
  const icon = pictures.get(dir(path));
  return icon && !isReader(dir(path)) ? [{ id: dir(path).split("/").pop() ?? "", name, icon }] : [];
});

const listed = SERVICES.filter((x) => !x.hidden);
const hidden = new Set(SERVICES.filter((x) => x.hidden).map((x) => x.id));
const ours = (x: Service) => x.group === "catalog";

/** What the field shows. */
export const SHOWN: Service[] = [
  ...listed.filter(ours),
  ...FOLDERS.filter(({ id }) => !hidden.has(id)).map(({ id, name }): Service => ({ id, name, src: "app", group: "catalog" })),
  ...listed.filter((x) => !ours(x)),
];
