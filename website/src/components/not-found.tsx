/** Used as the root's notFoundComponent and as /404.html, which GitHub Pages serves for any address
 * it does not have. */
export function NotFound() {
  return (
    <main id="main" className="wrap min-h-[70svh] pb-24 pt-14 min-[701px]:pt-24">
      <h1 className="t-display">This page does not exist</h1>
      <p className="t-lead mt-5">The address may be old, or have a mistake in it.</p>
      <a href="/" className="btn mt-9">
        Go to the front page
      </a>
    </main>
  );
}
