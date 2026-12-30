# The edge (agent/edge): the container in front of the controller, and the
# readers beside it. A package by itself so that the checks build it: a crate it
# comes to need, and that this list forgets, stops there and not on a home.
{ lib, rustPlatform }:
rustPlatform.buildRustPackage {
  pname = "daedalus-edge";
  version = (builtins.fromTOML (builtins.readFile ../../agent/edge/Cargo.toml)).package.version;
  sourceRoot = "source/agent";
  src = lib.fileset.toSource {
    root = ../..;
    fileset = lib.fileset.unions (
      import ./workspace-manifests.nix
      ++ [
        (lib.fileset.fileFilter (file: file.name == "feeds.json") ../../ui/src)
        # The queries tests check every catalog manifest's declared reads.
        (lib.fileset.fileFilter (file: file.name == "module.json") ../modules)
        ../../agent/edge
        ../../agent/found.rs
        ../../agent/edge-protocol
        ../../agent/folders
        ../../agent/pins/src
        ../../agent/queries
        ../../agent/redact
        ../../agent/tools
        # The webhook tests read the fixtures they share with the deploy crate.
        ../../agent/deploy/fixtures/delivery.json
        ../../agent/deploy/fixtures/exchanges.json
        # The integrations' public datasets, and the recorded ones their tests read.
        (lib.fileset.fileFilter (file: file.name == "datasets.rs") ../modules)
        (lib.fileset.fileFilter (file: file.name == "reads.json") ../modules)
      ]
    );
  };
  cargoBuildFlags = [
    "-p"
    "daedalus-edge"
  ];
  cargoTestFlags = [
    "-p"
    "daedalus-edge"
    "-p"
    "daedalus-edge-protocol"
    "-p"
    "daedalus-queries"
  ];
  cargoLock.lockFile = ../../agent/Cargo.lock;
  meta.mainProgram = "daedalus-edge";
}
