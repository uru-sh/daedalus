import { createFileRoute } from "@tanstack/react-router";
import { SHOWN } from "~/data/folders";
import { iconUrl } from "~/data/icons";
import type { Group } from "~/data/services";
import { NAME } from "~/names";
import { pageHead } from "~/site-head";

/** /integrations: everything the engine runs or talks to, by what kind of thing each is. */
export const Route = createFileRoute("/integrations")({
  component: IntegrationsPage,
  head: () =>
    pageHead({
      path: "/integrations",
      title: `Apps and services: what ${NAME} runs and talks to`,
      description: `The apps ${NAME} installs, what our own server runs beside them, and the outside services it talks to.`,
    }),
});

const GROUPS: Array<{ id: Group; title: string; note: string }> = [
  { id: "catalog", title: "In the catalog", note: `${NAME} installs these and keeps them up to date.` },
  { id: "beside", title: "On our own server", note: "These run beside it there. They move into the catalog one by one." },
  { id: "outside", title: "Outside services", note: "Where the code is kept, where the names are, and what the apps ask." },
];

function IntegrationsPage() {
  return (
    <main id="main" className="wrap pb-24 pt-14 min-[701px]:pt-24">
      <h1 className="t-display">Apps and services</h1>
      <p className="t-lead mt-5 max-w-[640px]">Everything {NAME} runs, and what it connects to.</p>

      {GROUPS.map((g) => (
        <section
          key={g.id}
          aria-labelledby={g.id}
          className="grid gap-x-24 gap-y-6 pt-16 min-[701px]:pt-20 min-[1001px]:grid-cols-[300px_minmax(0,1fr)] min-[1241px]:grid-cols-[400px_minmax(0,1fr)]"
        >
          <div>
            <h2 id={g.id} className="t-title">
              {g.title}
            </h2>
            <p className="t-body mt-3 text-muted">{g.note}</p>
          </div>
          <ul className="grid gap-x-10 border-b border-line sm:grid-cols-2 min-[1241px]:grid-cols-3">
            {SHOWN.filter((s) => s.group === g.id).map((s) => (
              <li key={s.id} className="t-body flex min-h-[52px] items-center gap-3 border-t border-line">
                {/* the project's own mark, on a light ground because it is drawn for one */}
                <span className="mark">
                  <img src={iconUrl(s.id)} alt="" width={18} height={18} loading="lazy" />
                </span>
                {s.name}
              </li>
            ))}
          </ul>
        </section>
      ))}
      <p className="t-small pt-10 text-muted">
        The marks belong to their owners. They are here only to say which service is meant.
      </p>
    </main>
  );
}
