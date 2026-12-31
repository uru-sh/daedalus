import { createFileRoute, notFound } from "@tanstack/react-router";
import { fill, pieces, type Step, TWO_COMPUTERS as PAGE, type Way } from "~/data/two-computers";
import { pageHead } from "~/site-head";

/** /docs/two-computers: for somebody who never heard of us, top to bottom. Every word is in
 * src/data/two-computers.json, which is also what its test walks. Not a page until it is `ready`. */
export const Route = createFileRoute("/docs_/two-computers")({
  beforeLoad: () => {
    if (!PAGE.ready && !import.meta.env.DEV) throw notFound();
  },
  component: Page,
  head: () => pageHead({ path: "/docs/two-computers", title: PAGE.title, description: PAGE.lead }),
});

const ORDER = PAGE.parts.flatMap((p) => p.steps.map((s) => s.id));

/** Words that are on a screen stand out, as they do there. */
const Text = ({ children }: { children: string }) =>
  pieces(children).map((p) =>
    p.screen ? (
      <strong key={p.text} className="font-medium text-ink">
        {p.text}
      </strong>
    ) : (
      p.text
    ),
  );

const Action = ({ line }: { line: string }) => (
  <p className="t-body mt-1 text-ink">
    <Text>{line}</Text>
  </p>
);

function WayTo({ way }: { way: Way }) {
  // What a command or a link is for comes right before it.
  const [first = "", ...rest] = way.do;
  return (
    <>
      {way.on === undefined ? null : <p className="t-small mb-2 font-medium text-muted">{way.on}</p>}
      {way.before === undefined ? null : (
        <p className="t-body mb-3 text-muted">
          <Text>{way.before}</Text>
        </p>
      )}
      <Action line={first} />
      {way.code === undefined ? null : (
        <pre className="t-mono my-3 overflow-x-auto rounded-control bg-pick px-4 py-3">
          <code>{fill(way.code)}</code>
        </pre>
      )}
      {way.link === undefined ? null : (
        <p className="t-body my-3">
          <a className="link" href={fill(way.link.to)}>
            {way.link.text}
          </a>
        </p>
      )}
      {rest.map((line) => (
        <Action key={line} line={line} />
      ))}
    </>
  );
}

function One({ step, n }: { step: Step; n: number }) {
  const ways = step.ways ?? [{ ...step, do: step.do ?? [] }];
  return (
    <li id={step.id} className="grid grid-cols-[32px_1fr] gap-x-3 border-t border-line py-6 sm:grid-cols-[48px_1fr]">
      <span className="t-body tabular-nums text-muted">{n}</span>
      <div className="min-w-0">
        <div className="flex flex-col gap-8">
          {ways.map((way) => (
            <div key={way.on ?? step.id}>
              <WayTo way={way} />
            </div>
          ))}
        </div>
        <p className="t-body mt-4 border-l border-edge pl-4 text-ink">
          <span className="text-muted">You see: </span>
          <Text>{step.see}</Text>
        </p>
      </div>
    </li>
  );
}

const Rows = ({ rows }: { rows: typeof PAGE.before }) => (
  <dl className="mt-6">
    {rows.map((row) => (
      <div key={row.name} className="grid gap-1 border-t border-line py-4 sm:grid-cols-[200px_1fr] sm:gap-8">
        <dt className="t-body font-medium text-ink">{row.name}</dt>
        <dd className="t-body text-ink">
          <Text>{row.body}</Text>
        </dd>
      </div>
    ))}
  </dl>
);

function Page() {
  return (
    <main id="main" className="wrap pb-32 pt-14 min-[701px]:pt-24">
      <div className="max-w-[720px]">
        <h1 className="t-display">{PAGE.title}</h1>
        <p className="t-lead mt-6">{PAGE.lead}</p>
        <section className="mt-16">
          <h2 className="t-title">Before you start</h2>
          <Rows rows={PAGE.before} />
        </section>
        {PAGE.parts.map((part) => (
          <section key={part.title} className="mt-20">
            <h2 className="t-title">{part.title}</h2>
            <ol className="mt-6">
              {part.steps.map((step) => (
                <One key={step.id} step={step} n={ORDER.indexOf(step.id) + 1} />
              ))}
            </ol>
          </section>
        ))}
        <section className="mt-20">
          <h2 className="t-title">Now you have it</h2>
          <Rows rows={PAGE.after} />
          <p className="t-small mt-8 text-muted">
            For a server that runs NixOS,{" "}
            <a className="link" href="/docs#box">
              the setup is another one
            </a>
            .
          </p>
        </section>
      </div>
    </main>
  );
}
