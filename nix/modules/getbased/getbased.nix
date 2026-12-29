# getbased — personal health record (github.com/elkimek/get-based, AGPL-3.0).
# What it is, its traps and who may reach what: AGENTS.md beside this file.
#
# A static page: every profile sits in the browser, and this container holds
# no state. The image builds the pinned rev with upstream's own production
# build and serves dist/ with assets/serve.mjs, unmodified. relay.nix is the
# sync relay and the context gateway, knowledge.nix the Knowledge Base, mcp.nix
# the MCP server; all read the one switch declared here.
#
# Home network + WireGuard only (no exposeRemotely), behind Pocket ID forward
# auth. The manifest and icons bypass the gate: the browser fetches a
# manifest without cookies, and iOS fetches touch icons the same way.
#
# Set by hand once, in the first browser; sync carries the keys to the rest:
#   AI      "Local AI", OpenAI-compatible, at the gateway, with the `getbased` key
#   KB      "External server", https://<webApps.getbased-rag.hostname>/query, with its key
#   sync    Settings › Data › Cross-device sync › Relay & device options, in every
#           browser: wss://<webApps.getbased-relay.hostname>
#
#   iso-getbased-net        getbased                         (+ traefik)
#   iso-getbased-relay-net  getbased-relay, getbased-context,
#                           mcp-getbased                     (+ traefik)
#   iso-getbased-rag-net    getbased-rag, getbased-library,
#                           mcp-getbased                     (+ traefik)
#   getbased-mcp-net        mcp-getbased, litellm            (mcp.nix)
#
# Bumping: the host moves release.app's version, rev and hash together (nix flake prefetch
# github:elkimek/get-based/<rev>); the context hash moves the tag, and
# the next rebuild builds and restarts it.
#
# The host brings:
#   fleet.modules.getbased.enable          the switch (default off, as every catalog module)
#   fleet.modules.getbased.release         app, agents and relay: the three upstream commits
#   fleet.modules.getbased.exposeRemotely  optional: its MCP connector off the LAN too
#   fleet.services.gatewayClients.getbased the browser's gateway key (its models)
#   fleet.images.{getbased,getbased-kb}    the node and python bases
#   site/vault/modules/getbased/mcp-env.sops   optional: the MCP server's token and context key

{
  config,
  lib,
  pkgs,
  mkLocalImage,
  mkRootlessContainer,
  ...
}:

let
  inherit (config.fleet.modules.getbased.release.app) version rev;
  src = pkgs.fetchFromGitHub {
    owner = "elkimek";
    repo = "get-based";
    inherit rev;
    inherit (config.fleet.modules.getbased.release.app) hash;
  };

  nodeImage = config.fleet.images.getbased;

  # Two stages on one base: the build keeps the checkout, node_modules and
  # git (it reads git: AGENTS.md); the runtime gets dist/ and serve.mjs,
  # as `node`.
  imageContext = pkgs.runCommand "getbased-image-context" { } ''
    mkdir -p $out
    cp -r ${src} $out/src
    chmod -R u+w $out/src
    cp ${./assets/serve.mjs} $out/serve.mjs
    cat > $out/Containerfile <<EOF
    ARG BASE
    FROM \''${BASE} AS build
    RUN apk add --no-cache git
    WORKDIR /src
    COPY src/ ./
    ENV PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1
    RUN git init -q \
     && git add -A \
     && git -c user.name=getbased -c user.email=getbased@localhost \
          commit -q -m "elkimek/get-based ${rev}" \
     && npm ci --no-audit --no-fund \
     && npm run production:build

    FROM \''${BASE}
    COPY --from=build /src/dist /srv/getbased
    COPY serve.mjs /srv/serve.mjs
    USER node
    EXPOSE 8080
    CMD ["node", "/srv/serve.mjs"]
    EOF
  '';

  image = mkLocalImage {
    name = "getbased";
    tagPrefix = version;
    bases.BASE = nodeImage;
    contextDir = imageContext;
    gates = [ "podman-getbased.service" ];
  };
in
{
  options.fleet.modules.getbased.enable = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = "getbased — personal health record (trial).";
  };
  options.fleet.modules.getbased.exposeRemotely = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = "Offer its MCP connector through the gateway off the LAN as well (fleet.services.connectors).";
  };
  options.fleet.modules.getbased.release =
    let
      str =
        description: example:
        lib.mkOption {
          type = lib.types.str;
          inherit description example;
        };
      sri =
        what:
        str "SRI hash of ${what}'s source tree." "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    in
    {
      app = {
        version = str "The tag prefix of the app's image: a release (`v1.27.0`) or `main-<short rev>`." "v1.27.0";
        rev = str "The elkimek/get-based commit the app is built from." "8341efb…";
        hash = sri "that commit";
      };
      agents = {
        rev = str "The elkimek/getbased-agents commit the knowledge base, its dashboard and the MCP server are built from." "590b531…";
        hash = sri "that commit";
        rag = str "packages/rag's version at that commit." "0.8.1";
        dashboard = str "packages/dashboard's version at that commit." "0.7.1";
        mcp = str "packages/mcp's version at that commit." "0.3.1";
      };
      relay = {
        version = str "The elkimek/getbased-relay release." "2.0.1";
        rev = str "That release's commit." "6788f88…";
        hash = sri "that commit";
      };
    };
  config = lib.mkIf config.fleet.modules.getbased.enable {
    fleet.manualPins = lib.mkMerge [
      image.pins
      {
        getbased = {
          upstream = "nodejs/node";
        };
      }
    ];

    # What the Health › Record tab says each piece is built from: locally
    # built tags are not versions the dashboard can parse.
    fleet.dashboard.getbased.env =
      let
        agents = import ./agents-source.nix pkgs config.fleet.modules.getbased.release.agents;
      in
      {
        GETBASED_REV = rev;
        # The agent tools (knowledge.nix, mcp.nix): one commit, three packages.
        GETBASED_AGENTS_REV = agents.src.rev;
        GETBASED_RAG_VERSION = agents.versions.rag;
        GETBASED_DASHBOARD_VERSION = agents.versions.dashboard;
        GETBASED_MCP_VERSION = agents.versions.mcp;
      };

    # traefik is the only peer of every container here.
    fleet.bridgeSubnets = {
      iso-getbased = config.fleet.allocations.subnet "iso-getbased" "10.89.32.0/24";
      iso-getbased-relay = config.fleet.allocations.subnet "iso-getbased-relay" "10.89.33.0/24";
      iso-getbased-rag = config.fleet.allocations.subnet "iso-getbased-rag" "10.89.34.0/24";
    };

    fleet.webApps.getbased = {
      hostname = lib.mkDefault "health.${config.fleet.baseDomain}";
      serviceName = config.fleet.moduleDefinitions.getbased.native.routes.getbased.run;
      port = config.fleet.moduleDefinitions.getbased.native.routes.getbased.port;
      auth = "oidc";
      isolated = true;
      healthPath = config.fleet.moduleDefinitions.getbased.native.routes.getbased.probe;
      authBypassRule = "Path(`/manifest.json`) || Path(`/icon.svg`) || Path(`/icon-192.png`) || Path(`/icon-512.png`)";
    };
    fleet.ssoClients.getbased = {
      displayName = "Getbased Health Record";
      description = "Personal health record: labs, genome, body";
    };

    fleet.logStacks.getbased = [ "getbased" ];

    systemd.services.getbased-image-build = image.service;

    virtualisation.oci-containers.containers.getbased =
      let
        gateway = "https://${config.fleet.webApps.litellm.hostname}";
        relay = config.fleet.webApps.getbased-relay.hostname;
        kb = "https://${config.fleet.webApps.getbased-rag.hostname}";
      in
      mkRootlessContainer {
        inherit (image) image;
        # Static files only, as the image's `node`, with no secret and no
        # mount: everything the page may connect to besides itself.
        environment.CONNECT_ORIGINS = "${gateway} https://${relay} wss://${relay} ${kb}";
        extraOptions = [
          "--read-only"
          "--cap-drop=ALL"
        ];
      };
  };
}
