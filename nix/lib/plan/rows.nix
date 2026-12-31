# The home in rows (agent/plan/src/rows.rs), made from what this machine has
# and from the home's table of what lives where, site/homes.json. This machine
# keeps the settings, so it is that table's `first`. Nothing in this file may
# come from what a plan becomes.
{ lib }:
config:
let
  inherit (config) fleet;
  machine = config.networking.hostName;
  # The controller writes it (agent/src/controller/homes.rs), and refuses what is
  # refused here; a home where nothing moved has none. By app, whichever part
  # its row is named by.
  file = "${fleet.site.source}/homes.json";
  table =
    if !builtins.pathExists file then
      { }
    else
      let
        read = builtins.fromJSON (builtins.readFile file);
        wrong = why: throw "site/homes.json cannot be read: ${why}";
        isRow =
          row:
          lib.attrNames row == [
            "computer"
            "number"
          ]
          && lib.isString row.computer
          && row.computer != ""
          && lib.isInt row.number
          && row.number > 0;
        rows = lib.mapAttrsToList (
          thing: row:
          let
            app = builtins.match "app/([^#]*)#.*" thing;
          in
          if app == null then
            wrong "${thing} is not a part of an app"
          else if !isRow row then
            wrong "the row of ${thing} is not one"
          else
            { ${lib.head app} = row; }
        ) (read.rows or (wrong "it has no rows"));
        byApp = lib.zipAttrsWith (
          app: its: if lib.length its == 1 then lib.head its else wrong "${app} has two rows"
        ) rows;
      in
      if read.version or null != 1 then
        throw "site/homes.json is version ${
          toString (read.version or "unknown")
        }, and this Daedalus reads 1. Update Daedalus first"
      else if
        removeAttrs read [
          "version"
          "rows"
        ] != { }
      then
        wrong "it says more than rows"
      else
        lib.deepSeq byApp byApp;
  rowOf =
    id:
    table.${id} or {
      computer = "first";
      number = 1;
    };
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

  # Why it is not built here. Its row changes when Daedalus turns it on, and
  # at nothing that is done in the settings by hand.
  away =
    id:
    "${id} lives on ${elsewhere id}, so ${machine} does not run it. To have it here, delete it there and turn it on in Daedalus; else switch it off here";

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
      throw (away id);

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
