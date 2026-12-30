// What Daedalus is called, from the one place (agent/names/names.json).
import names from "../../agent/names/names.json" with { type: "json" };

export const REPO_URL = `https://github.com/${names.repo}`;
export const SITE_URL = `https://${names.site}`;
/** Where Nix gets the engine from. */
export const FLAKE = `github:${names.repo}`;
/** The Homebrew tap, as `brew` names it. */
export const TAP = names.tap;
/** The name people read. Repository, commands and files keep the one of names.json until they move. */
export const NAME = "Uru";
export const OG_ALT = "Uru. A lighthouse, a small house with lit windows and a large tree at the mouth of a river, drawn in gold and black dots.";
/** The iPhone app in the App Store. Empty until Apple has approved it: the front page then says that it is
 * coming, and nothing can be pressed. With an address the same place is a link. */
export const APP_STORE: string = "";
