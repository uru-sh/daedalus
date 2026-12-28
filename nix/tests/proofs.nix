# proofs.json and what is there: a test in a virtual computer without a row would be forgotten, and
# a row without a test never runs. The README names every check as well.
{
  pkgs,
  vmTests,
  checks,
}:
let
  inherit (pkgs) lib;
  rows = lib.importJSON ./proofs.json;
  names = map (row: row.name) rows;
  built = map (row: row.name) (lib.filter (row: !(row ? run || row ? byHand)) rows);
  readme = builtins.readFile ./README.md;
  none = what: list: lib.assertMsg (list == [ ]) "${what}: ${toString list}";
in
assert none "in flake.nix, and no row in nix/tests/proofs.json" (lib.subtractLists names vmTests);
assert none "in nix/tests/proofs.json, and no test in flake.nix" (lib.subtractLists vmTests built);
assert none "twice in nix/tests/proofs.json" (lib.subtractLists (lib.unique names) names);
assert none "a check that nix/tests/README.md does not name" (
  lib.filter (name: !(lib.hasInfix "`checks.${name}`" readme)) checks
);
pkgs.runCommand "proofs" { } "touch $out"
