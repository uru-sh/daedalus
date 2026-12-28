# The check of what is written about each app (agent/guards, knowledge.rs), as
# a program: a home's own repository runs it on itself in `nix flake check`.
{ lib, rustPlatform }:
let
  crate = ../../agent/guards;
  lockFile = import ./crate-lock.nix { inherit lib; } "daedalus-guards";
in
rustPlatform.buildRustPackage {
  pname = "knowledge";
  inherit ((builtins.fromTOML (builtins.readFile (crate + "/Cargo.toml"))).package) version;
  src = lib.fileset.toSource {
    root = crate;
    fileset = lib.fileset.unions [
      (crate + "/Cargo.toml")
      (crate + "/src")
    ];
  };
  # Writable: cargo rewrites it in its own layout.
  postPatch = "install -m 644 ${lockFile} Cargo.lock";
  cargoLock = { inherit lockFile; };
  # Its tests run in the crate's gate and in CI.
  doCheck = false;
  meta.mainProgram = "knowledge";
}
