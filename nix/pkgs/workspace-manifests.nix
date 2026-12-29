# The manifest of every member of the agent's workspace. Cargo refuses to build
# one member while another's manifest is missing, so a package that builds
# inside the workspace takes them all from here and lists none itself. The code
# of the others is not there, and then Cargo reads a manifest only if it says
# itself where its code is: `[lib]` or `[[bin]]`.
let
  agent = ../../agent;
  read = file: builtins.fromTOML (builtins.readFile file);
  inherit ((read (agent + "/Cargo.toml")).workspace) members;
  manifest =
    member:
    let
      file = agent + "/${member}/Cargo.toml";
      said = read file;
    in
    if said ? lib.path || said ? bin then
      file
    else
      throw "agent/${member}/Cargo.toml names no code. Add [lib] with path = \"src/lib.rs\": without it no package of the workspace builds.";
in
[
  (agent + "/Cargo.toml")
  (agent + "/Cargo.lock")
]
++ map manifest (builtins.filter (member: member != ".") members)
