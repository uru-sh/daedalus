# Resolve selection separately from registrations and boot ordering.
{ lib }:
{
  definitions,
  selected,
  # Offer -> the instance that makes it.
  offers ? { },
  # Offers the platform itself makes, with no module to choose.
  given ? [ ],
  revision,
  available ? { },
}:
let
  unique =
    label: records:
    lib.foldl' (
      out: m: if out ? ${m.id} then throw "duplicate ${label}: ${m.id}" else out // { ${m.id} = m; }
    ) { } records;
  catalog = unique "definition" definitions;
  instances = unique "instance" selected;
  enabled = lib.filterAttrs (_: i: i.enabled) instances;
  get =
    i:
    catalog.${i.module}
      or (throw "${i.id}: install missing module ${i.module} or disable this instance");
  groups = lib.groupBy (i: i.module) (lib.attrValues enabled);
  demand =
    source: name: n:
    let
      target = if n ? offer then offers.${n.offer} or null else n.module;
      byPlatform = n ? offer && builtins.elem n.offer given;
      provider = if target == null || !(enabled ? ${target}) then null else get enabled.${target};
      why =
        if n.version != 1 then
          "unsupported contract version"
        else if byPlatform then
          null
        else if provider == null then
          "enable or select ${n.offer or n.module}"
        else if n ? module && provider.id != n.module then
          "instance ${target} implements ${provider.id}, expected ${n.module}"
        else if n ? offer && !(provider.offers ? ${n.offer}) then
          "choose a provider for ${n.offer}"
        else if n ? service && !(provider.services ? ${n.service}) then
          "missing service ${n.service}"
        else
          null;
      message = "${source}.${name}: ${n.reason} (${why})";
    in
    if why == null then
      {
        inherit target;
        status = "selected";
      }
    else if n.missing == "degrade" then
      {
        inherit message;
        status = "unavailable";
        target = null;
      }
    else
      throw message;
  resolve =
    id: instance:
    let
      m = get instance;
      unmet = lib.filter (g: !(builtins.elem g (available.${instance.node} or [ ]))) (
        instance.requires or [ ]
      );
      deps = lib.mapAttrs (demand id) m.needs;
    in
    if !m.multiple && lib.length groups.${m.id} > 1 then
      throw "${m.id}: multiple instances unsupported"
    else if unmet != [ ] then
      throw "${id} on ${instance.node}: missing ${lib.concatStringsSep ", " unmet}"
    else
      {
        inherit (instance) node module;
        inherit deps;
        source = instance.source or "site";
        required = lib.concatLists (
          lib.mapAttrsToList (
            k: d: lib.optional (m.needs.${k}.missing == "block" && d.target != null) d.target
          ) deps
        );
      };
  facts = lib.mapAttrs resolve enabled;
  visit =
    stack: seen: id:
    if builtins.elem id stack then
      throw "hard dependency cycle: ${lib.concatStringsSep " -> " (stack ++ [ id ])}"
    else if seen ? ${id} then
      seen
    else
      (lib.foldl' (visit (stack ++ [ id ])) seen facts.${id}.required) // { ${id} = true; };
  checked = lib.foldl' (visit [ ]) { } (builtins.attrNames facts);
in
builtins.deepSeq catalog (
  builtins.deepSeq checked (
    builtins.deepSeq facts {
      inherit revision facts;
      inactive = lib.attrNames (lib.filterAttrs (_: i: !i.enabled && !(catalog ? ${i.module})) instances);
    }
  )
)
