# The ONE mapper from a registry entry to a `fleet.apps.<name>` value.
#
# modules/apps/declarations.nix reads every app in site/apps.json through it
# (fleet.registry.file); checks.example-host in flake.nix maps every entry of the
# example host's site/apps.json through it too. What the file may hold is checked first, by registry-document-lib.nix.
#
# A `*-lib.nix` file: never listed in a module import list (same
# convention as its neighbour gluetun-lib.nix), imported by path. It is pure
# JSON→attrset: no config reads.
#
# NOT in here: `environmentFiles`. Operator secrets are keyed by the presence
# of a tracked `site/vault/apps/<name>-env.sops` and resolve through
# `config.sops.secrets` — a config read. declarations.nix layers that on.

{ lib }:

{
  # JSON → the `fleet.apps.<name>` submodule. Every field is emitted
  # unconditionally where the option's default matches the exported value, so
  # the mapping stays uniform; only genuinely optional shapes (image override,
  # egress, auth paths) are conditional, because setting them to null is not
  # the same as leaving them unset.
  mkApp =
    a:
    {
      inherit (a) stage;

      inherit (a) deploy;
      postgres.enable = a.postgres;
      objectStorage.enable = a.objectStorage;
      litellm.enable = a.litellm;
      prometheus.enable = a.prometheus;
      mail.enable = a.mail;

      auth = {
        inherit (a.auth) mode;
      }
      // lib.optionalAttrs (a.auth.healthPath or null != null) {
        inherit (a.auth) healthPath;
      }
      // lib.optionalAttrs (a.auth.allowedGroups or null != null) {
        inherit (a.auth) allowedGroups;
      }
      // lib.optionalAttrs (a.auth.bypassRule or null != null) {
        authBypassRule = a.auth.bypassRule;
      }
      // lib.optionalAttrs (a.auth.isolated or false) {
        inherit (a.auth) isolated;
      };

      presentation = {
        inherit (a.presentation) description;
      };

      # cgroup caps.
      inherit (a) resources;

      # Scheduled tasks. The per-field shapes (id charset, unique ids, non-empty
      # command, positive timeout) are asserted in apps.nix, where the message
      # can name the app.
      inherit (a) tasks;

      # `env` is a LIST of {key, value, note} rather than an attrset: the note is
      # the reason a flag is set the way it is, and would otherwise be lost in
      # the round-trip through the store. daedalus renders it next to the
      # value; nix only needs the pair.
      env = lib.listToAttrs (map (e: lib.nameValuePair e.key e.value) a.env);
    }
    // lib.optionalAttrs (a.hostname != null) {
      inherit (a) hostname;
    }
    // lib.optionalAttrs (a.image != null) {
      inherit (a) image;
    }
    // lib.optionalAttrs (a.egress != null) {
      egress = {
        inherit (a.egress) container;
      };
    };
}
