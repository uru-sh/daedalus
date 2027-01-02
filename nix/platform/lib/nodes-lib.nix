# site/nodes.json read the way platform/site.nix reads it (and
# nix/tests/node-bindings.nix tests it): a decoded document, or null for no
# file, into what the platform declares — `fleet.nodes`, `fleet.nodeBindings` —
# and the reasons the document is refused, for site.nix's assertions.
#
# It holds the machines and `bindings`, by model alias → the machine that serves
# it (an enrolled node's id, "box" for this box's own provider, or null:
# withdrawn, or its machine left), the provider kind, the model, the revision a
# reassignment names, and maybe the other computers that may answer and two
# switches. The controller is the only writer (agent controller-core
# `render::nodes`, whose checks these mirror).
#
# Fields are picked by name, so a key the control plane adds later cannot
# fail the submodule's type check before this reader learns it.
{ lib }:
doc:
let
  known = 2;
  version = if doc == null then known else doc.schemaVersion or null;
  nodes = map (n: {
    inherit (n)
      id
      name
      os
      ;
    providers = lib.mapAttrs (_: p: { inherit (p) port; }) (n.providers or { });
  }) (if doc == null then [ ] else doc.nodes);
  raw = if doc == null then { } else doc.bindings or { };
  ids = map (n: n.id) nodes;

  # The gateway's alias rule (controller `decisions::model_policies`).
  isAlias = s: builtins.match "[a-z0-9][a-z0-9._-]{0,62}" s != null;
  isLabel = s: builtins.match "[a-z0-9]([a-z0-9-]{0,30}[a-z0-9])?" s != null;
  isModel =
    s:
    builtins.isString s
    && s != ""
    && builtins.stringLength s <= 800
    && builtins.match ".*[[:cntrl:]].*" s == null;
  isMachine = m: builtins.isString m && (m == "box" || lib.elem m ids);
  # One of the other computers that may answer.
  isComputer =
    c:
    builtins.isAttrs c
    &&
      lib.attrNames c == [
        "kind"
        "machine"
        "model"
      ]
    && isMachine c.machine
    && builtins.isString c.kind
    && isLabel c.kind
    && isModel c.model;
  # Left out of the file while they are not used.
  unused = {
    also = [ ];
    wake = false;
    outside = null;
  };
  extras = b: unused // lib.filterAttrs (n: _: unused ? ${n}) b;
  wellFormed =
    b:
    builtins.isAttrs b
    &&
      lib.attrNames (removeAttrs b (lib.attrNames unused)) == [
        "kind"
        "machine"
        "model"
        "revision"
      ]
    && (b.machine == null || isMachine b.machine)
    && (
      let
        e = extras b;
        keys = map (c: "${c.machine}/${c.kind}") ([ b ] ++ e.also);
      in
      builtins.isList e.also
      && lib.all isComputer e.also
      && builtins.isBool e.wake
      && (e.outside == null || isModel e.outside)
      && (if b.machine == null then e == unused else lib.unique keys == keys)
    )
    && builtins.isString b.kind
    && isLabel b.kind
    && isModel b.model
    && builtins.isInt b.revision
    && b.revision >= 1;
  bad = lib.filter (a: !(isAlias a && wellFormed raw.${a})) (lib.attrNames raw);
in
{
  inherit nodes;
  bindings = lib.mapAttrs (
    _: b:
    extras b
    // {
      inherit (b)
        machine
        kind
        model
        revision
        ;
    }
  ) (lib.filterAttrs (a: _: !(lib.elem a bad)) raw);
  errors =
    lib.optional (version != known)
      "site/nodes.json declares schemaVersion ${builtins.toJSON version}, but this engine understands ${toString known}."
    ++ lib.optional (
      doc != null && version == known && !(doc ? bindings)
    ) "site/nodes.json: it carries `bindings` (empty when no alias is bound)."
    ++ map (
      a:
      "site/nodes.json: bindings.${builtins.toJSON a} is not a binding: an alias of the gateway's form, with machine (an enrolled node's id, \"box\" or null), kind (a label), model, a positive revision, and maybe also (other computers, each once), wake and outside."
    ) bad;
}
