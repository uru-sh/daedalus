import { REPO_URL } from "~/names";

/** The links of the front page's footer (landing/index.html). */
export function Footer() {
  return (
    <footer className="wrap pb-9 pt-7">
      <nav aria-label="More" className="t-small flex flex-wrap gap-x-6 gap-y-3">
        <a href="/docs" className="bar-link">
          Docs
        </a>
        <a href="/integrations" className="bar-link">
          Integrations
        </a>
        <a href={REPO_URL} className="bar-link">
          GitHub
        </a>
        <a href={`${REPO_URL}/blob/main/LICENSE`} className="bar-link">
          MIT license
        </a>
      </nav>
    </footer>
  );
}
