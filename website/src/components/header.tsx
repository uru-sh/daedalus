import { Logo } from "~/components/logo";
import { REPO_URL } from "~/names";

/** The same row as on the front page (landing/index.html), which is a page of its own: plain links. */
export function Header() {
  return (
    <header className="wrap flex items-center justify-between py-5 min-[701px]:py-7">
      <a href="/">
        <Logo />
      </a>
      <nav aria-label="Main" className="flex gap-5 text-[15px] leading-[25px] min-[701px]:gap-8">
        <a href="/#apps" className="bar-link hidden min-[701px]:block">
          Apps
        </a>
        <a href="/#how" className="bar-link">
          How it works
        </a>
        <a href="/docs" className="bar-link">
          Docs
        </a>
        <a href={REPO_URL} className="bar-link">
          Source
        </a>
      </nav>
    </header>
  );
}
