# Shared with the deploy tests.
{ lib }:
let
  read = import ../../platform/lib/registry-document-lib.nix { inherit lib; };
  text = builtins.readFile ../../../agent/deploy/fixtures/desired.json;
  pin = builtins.hashString "sha256" "blue";
  clientText = builtins.replaceStrings [ "COLOR" ] [ "CLIENT_TOKEN" ] text;
  clientAllowed =
    publicClientSettings: input:
    let
      checked = import ../../platform/lib/registry-document-lib.nix { inherit lib publicClientSettings; };
    in
    (builtins.tryEval (checked input)).success;
  policy.demo.CLIENT_TOKEN = pin;
  refuses =
    old: new: !(builtins.tryEval (read (builtins.replaceStrings [ old ] [ new ] text))).success;
in
assert (read (builtins.readFile ../../../example-host/site/apps.json)).schemaVersion == 2;
assert refuses "\"managedBy\":\"daedalus\",\"version\":1," "";
assert refuses "buildPublish" "unknownField";
assert refuses "demo-env.sops" "other-env.sops";
assert refuses "\"version\":1" "\"version\":2";
assert refuses "candidate" "bad";
assert refuses "\"version\":1" "\"version\":1,\"version\":1";
assert refuses "COLOR" "API_TOKEN";
assert refuses "clean" "rotate";
assert clientAllowed policy clientText;
assert !clientAllowed { } clientText;
assert !clientAllowed { other.CLIENT_TOKEN = pin; } clientText;
assert !clientAllowed { demo.OTHER_TOKEN = pin; } clientText;
assert !clientAllowed policy (builtins.replaceStrings [ "blue" ] [ "blue " ] clientText);
true
