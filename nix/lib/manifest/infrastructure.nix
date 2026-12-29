# Settings › Infrastructure and Settings › Accounts, as facts (wave 6.6.4).
#
# An offer is what an app does for others, with a fixed interface (`offers` in
# module.json); its provider is the module that is on and makes it. A module's dependents are
# the modules whose `needs` name it, directly or through what it offers:
# what a switch takes with it, said before the switch is added to the draft.
# `required` is true while a dependent that is on blocks without it; such a
# offer has no switch on the screen. The impact is the provider's own runs and
# units, which stop with it: a prediction, shown apart from what an Apply
# actually restarted.
#
# Only offers to the whole server are listed. One that apps make each
# other (`films`), or the platform itself (`given`), has nothing to choose.
#
# An account is a credential in the vault with the modules that use it
# (`fleet.accounts`); never its value, which no export carries.
{ lib }:
{
  definitions,
  enabled,
  inventory ? { },
  accounts ? { },
  given ? [ ],
}:
let
  ids = lib.sort lib.lessThan (lib.attrNames definitions);
  needsOf = id: definitions.${id}.needs or { };
  offersOf = id: definitions.${id}.offers or { };
  between =
    r:
    let
      able = lib.filter (id: (offersOf id) ? ${r}) ids;
    in
    able != [ ] && lib.all (id: (definitions.${id}.kind or null) == "app") able;
  offerNames = lib.filter (r: !builtins.elem r given && !between r) (
    lib.unique (
      lib.sort lib.lessThan (
        lib.concatMap (id: lib.attrNames (offersOf id)) ids
        ++ lib.concatMap (
          id: lib.concatMap (n: lib.optional (n ? offer) n.offer) (lib.attrValues (needsOf id))
        ) ids
      )
    )
  );
  # Every need, flattened, with the module that has it.
  needs = lib.concatMap (
    id:
    lib.mapAttrsToList (key: n: {
      module = id;
      need = key;
      enabled = enabled id;
      missing = n.missing or "block";
      reason = n.reason or "";
      target =
        if n ? offer then
          { inherit (n) offer; }
        else if n ? module then
          { inherit (n) module; }
        else
          { };
    }) (needsOf id)
  ) ids;
  shown =
    n:
    {
      inherit (n)
        module
        need
        enabled
        missing
        reason
        ;
    }
    // lib.optionalAttrs (n.target ? offer) { via = n.target.offer; };
  blocking = list: lib.any (n: n.enabled && n.missing == "block") list;
  consumersOf = offer: lib.filter (n: (n.target.offer or null) == offer) needs;
  dependentsOf =
    id:
    lib.filter (
      n: n.module != id && ((n.target.module or null) == id || (offersOf id) ? ${n.target.offer or ""})
    ) needs;
  impact =
    id:
    let
      inv = inventory.${id} or { };
    in
    {
      runs = lib.sort lib.lessThan (lib.attrNames (inv.runs or { }));
      units = lib.sort lib.lessThan (
        lib.filter (u: !lib.hasPrefix "podman-" u) (inv.unitContributions or [ ])
      );
    };
  offer =
    r:
    let
      candidates = lib.filter (id: (offersOf id) ? ${r}) ids;
      on = lib.filter enabled candidates;
      consumers = consumersOf r;
    in
    {
      inherit candidates;
      provider = if on == [ ] then null else lib.head on;
      required = blocking consumers;
      consumers = map shown consumers;
    };
  providers = lib.filter (id: offersOf id != { } || dependentsOf id != [ ]) ids;
in
{
  data = {
    offers = lib.genAttrs offerNames offer;
    modules = lib.genAttrs providers (
      id:
      let
        d = dependentsOf id;
      in
      {
        name = definitions.${id}.name or id;
        enabled = enabled id;
        offers = lib.sort lib.lessThan (lib.attrNames (offersOf id));
        required = blocking d;
        dependents = map shown d;
        impact = impact id;
      }
    );
    accounts = lib.mapAttrs (_: a: {
      inherit (a) label settings;
      users = lib.sort lib.lessThan (lib.unique a.users);
    }) accounts;
  };
}
