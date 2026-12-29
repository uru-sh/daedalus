# Per-app declarations — READ FROM the committed registry, not written by hand.
#
# The control plane's store is where an app is edited. Its Apply exports the apps to
# site/apps.json, commits that file and rebuilds; this module turns the JSON back into
# `fleet.apps` entries, which apps.nix materializes.
#
# Why a file and not a query: nix eval is pure and a flake sees only git-tracked files. A
# committed export keeps "the repo IS the system" true: a fresh checkout rebuilds this
# box with no store in the loop.
#
# NOT in here: the control plane itself, which stacks/daedalus declares, so a bad edit
# here cannot take down the interface you'd use to fix it.
#
# A NEW app, all of it from Apps -> Add an app:
#   1. Install the GitHub App on github.com/<owner>/<name>, so its pushes reach the
#      webhook and the box may fetch it. No workflow and no repo secret.
#   2. Create the entry. It is committed with `awaitingImage: true` (the `register` root
#      verb, no rebuild) and its first build is queued. An awaiting entry materializes
#      NOTHING (filtered out below, before any reader): an entry whose image does not
#      exist would fail `podman run`, and the Apply would revert its own commit. The build
#      agent authorizes an app by reading the committed registry at run time.
#   3. Once the image is in the registry the marker is cleared and ONE Apply makes the
#      database, the secrets, the client, the container, the route, the DNS record and the
#      probe, and starts the container on that image.
#
# Operator secrets have no flag: a tracked site/vault/apps/<name>-env.sops IS the switch
# (platform/lib/operator-secrets-lib.nix). VPN egress is the one setting the app's page
# does not make: its exit has to exist before an app can join it.

{
  config,
  enginePath,
  lib,
  mkDotenvSecret,
  ...
}:

let
  registry = import (enginePath + "/platform/lib/registry-document-lib.nix") {
    inherit lib;
    inherit (config.fleet.registry) publicClientSettings;
  } (builtins.readFile config.fleet.registry.file);

  # Every entry but the ones still waiting for their first image (see the
  # header). Compared with `== true` so a malformed marker counts as none.
  apps = lib.filterAttrs (_: a: (a.awaitingImage or false) != true) registry.apps;

  secretName = name: "app-${name}-env";

  # Operator-managed secrets: a tracked `site/vault/apps/<name>-env.sops` IS
  # the switch — see platform/lib/operator-secrets-lib.nix for why it is derived from the
  # directory rather than declared in the registry, and why the site directory
  # is handed to it instead of being derived from its own location.
  # Intersected with the declared apps, so a leftover file for a deleted app is
  # inert.
  operatorSecretFiles = lib.filterAttrs (name: _: apps ? ${name}) (
    import (enginePath + "/platform/lib/operator-secrets-lib.nix") {
      inherit lib;
      site = config.fleet.site.source;
    }
  );

  # The JSON→submodule mapping lives in platform/lib/registry-lib.nix — shared with
  # daedalus.nix's self entry, so the two readers cannot drift. What layers on
  # HERE is the one config-dependent field: operator secrets, keyed by the
  # presence of a tracked `<name>-env.sops` in the site vault.
  registryLib = import (enginePath + "/platform/lib/registry-lib.nix") { inherit lib; };

  mkApp =
    name: a:
    registryLib.mkApp a
    // {
      environmentFiles = lib.optional (
        operatorSecretFiles ? ${name}
      ) config.sops.secrets.${secretName name}.path;
    };
in
{
  config = lib.mkIf config.fleet.modules.apps.enable {
    # One sops secret per app that HAS an operator-secrets file. Same
    # mkDotenvSecret shape as every other stack; the app's own machine-generated
    # <machineState>/apps/<name>/env (AUTH_SECRET) is separate and never carries
    # operator values.
    #
    # `restartUnits` is the half that makes a ROTATION reach the app, and it is
    # not decoration. sops-nix re-decrypts every `sops.secrets.<n>` at every
    # activation, so after a rebuild /run/secrets/app-<name>-env already holds
    # the new value — but the container read that file once, at `podman run`, and
    # nothing about the unit's text changed, so systemd has no reason to restart
    # it. Without this line a rebuild that "applied" a new secret would leave the
    # app serving the old one, with every unit green: mkSecretRender's
    # false-success trap, arriving by a different road. sops-nix restarts the unit only when the decrypted bytes
    # actually changed, so an unrelated rebuild still bounces nothing.
    #
    # This is what the app-secrets editor (stacks/daedalus, host/secret-set.sh)
    # depends on: it commits a new ciphertext and says "the container reads it on
    # the next Apply", which is true because of this list.
    sops.secrets = lib.mapAttrs' (
      name: file:
      lib.nameValuePair (secretName name) (
        mkDotenvSecret file // { restartUnits = [ "podman-app-${name}.service" ]; }
      )
    ) operatorSecretFiles;

    fleet.apps = lib.mapAttrs mkApp apps;

    assertions = [
      {
        assertion = lib.elem registry.schemaVersion registryLib.acceptedSchemaVersions;
        message = "${toString config.fleet.registry.file} declares schemaVersion ${toString registry.schemaVersion}, but registry-lib.nix understands ${
          lib.concatMapStringsSep "/" toString registryLib.acceptedSchemaVersions
        }. Regenerate the export from daedalus, or update the reader.";
      }
    ];
  };
}
