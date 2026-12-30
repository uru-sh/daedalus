# The home in rows (agent/plan/src/rows.rs), made from what this machine has
# and from the home's table of what lives where, site/homes.json. This machine
# keeps the settings, so it is that table's `first`. Nothing in this file may
# come from what a plan becomes.
{ lib }:
config:
let
  inherit (config) fleet;
  machine = config.networking.hostName;
  # The controller writes it (agent/src/controller/homes.rs), and a home where
  # nothing moved has none.
  file = "${fleet.site.source}/homes.json";
  table =
    if !builtins.pathExists file then
      { }
    else
      let
        read = builtins.fromJSON (builtins.readFile file);
      in
      if read.version or null == 1 then
        read.rows
      else
        throw "site/homes.json is version ${
          toString (read.version or "unknown")
        }, and this Daedalus reads 1. Update Daedalus first";
  # An app's row, whichever part it is named by.
  rowOf =
    id:
    lib.foldl' (a: b: if b.number > a.number then b else a) {
      computer = "first";
      number = 1;
    } (lib.attrValues (lib.filterAttrs (thing: _: lib.hasPrefix "app/${id}#" thing) table));
  # What the machine itself has never moves.
  own = {
    home = machine;
    number = 1;
  };
  offers = name: (fleet.offers.${name}.run or null) != null;
in
rec {
  inherit machine;
  hasDoor = offers "door";

  # A domain and the account that answers for it.
  domains.${fleet.baseDomain} = if fleet.cloudflare.tokenEnvFile != null then "cloudflare" else null;

  # What this machine has beside its apps: the duties of the home, and a
  # database and a door of its own.
  has = lib.genAttrs (
    lib.optional fleet.modules.daedalus.enable "settings"
    ++ lib.optional (fleet.sso.issuerUrl != "") "sign-in"
    ++ lib.optional (offers "database") "database/${machine}"
    ++ lib.optional hasDoor "door/${machine}"
  ) (_: own);

  # The name of the computer an app lives on, when that is not this one.
  elsewhere =
    id:
    let
      inherit (rowOf id) computer;
      node = lib.findFirst (n: n.id == computer) { name = "another computer"; } fleet.nodes;
    in
    if computer == "first" then null else node.name;

  # An app of this machine, with the number of its home.
  app =
    id: part:
    if elsewhere id == null then
      {
        "app/${id}#${part}" = own // {
          inherit (rowOf id) number;
        };
      }
    else
      throw "${id} lives on ${elsewhere id}, so ${machine} does not run it. Take it off there first, or switch it off here";

  # Where the home's sign-in answers.
  signIn = lib.optional (fleet.sso.issuerUrl != "" && hasDoor) {
    name = lib.removePrefix "https://" fleet.sso.issuerUrl;
    app = "sign-in";
  };

  # Names to rows. Two things at one name are refused here, where both are
  # still known.
  addresses = lib.zipAttrsWith (
    name: rows:
    if lib.length rows > 1 then
      throw "${(lib.elemAt rows 1).app}: its address ${name} is taken by ${(lib.head rows).app}. Choose another name for one of them"
    else
      lib.head rows
  );
  toAddress = a: {
    ${a.name} = removeAttrs a [ "name" ] // {
      door = machine;
    };
  };
}
