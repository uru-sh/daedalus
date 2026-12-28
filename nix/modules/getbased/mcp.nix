# getbased-mcp on the LiteLLM MCP gateway (github.com/elkimek/getbased-agents
# packages/mcp, AGPL-3.0, from the commit agents-source.nix pins). A stdio
# server, so supergateway fronts it in a local image, and litellm dials
# http://mcp-getbased:8080/mcp over the private getbased-mcp bridge.
# Who may call it: AGENTS.md.
#
# It reads the record and searches the Knowledge Base; it writes nothing. Its
# data is only what the browser publishes through Agent Access (getbased
# Settings › Agent Access; Manage → Context chooses the sections): the app
# encrypts it with the Agent Context key and posts it to the context gateway
# (relay.nix); this server fetches it with the agent token over the relay's
# isolated bridge, never through traefik, and decrypts it here.
#
# GETBASED_TOKEN (the agent token) and GETBASED_AGENT_CONTEXT_KEY are minted
# by the APP, so they are operator secrets: mcp-env.sops. Until that file
# exists and is git-added, nothing here is declared — no container, no gateway
# registration. Create or rotate it, after pressing Regenerate in the app,
# without the values touching a terminal's scrollback:
#
#   cd <config repo> && read -rsp 'token: ' T && echo && read -rsp 'context key: ' K && echo \
#     && printf 'GETBASED_TOKEN=%s\nGETBASED_AGENT_CONTEXT_KEY=%s\n' "$T" "$K" \
#      | nix shell nixpkgs#sops -c sops -e --input-type dotenv --output-type dotenv \
#          --filename-override site/vault/modules/getbased/mcp-env.sops /dev/stdin > site/vault/modules/getbased/mcp-env.sops \
#     && unset T K && git add site/vault/modules/getbased/mcp-env.sops
#
# then rebuild and `systemctl restart podman-mcp-getbased`.

{
  config,
  appRun,
  lib,
  pkgs,
  mkDotenvSecret,
  mkLocalImage,
  mkRootlessContainer,
  ...
}:

let
  hasCredentials = builtins.pathExists (config.fleet.site.moduleVault + "/getbased/mcp-env.sops");

  agentsSrc = (import ./agents-source.nix pkgs config.fleet.modules.getbased.release.agents).src;
  supergatewayVersion = "4.2.1";

  # On the stack's node base: supergateway is node, the server is python.
  # It runs as container root (= the operator) to read getbased-rag's key
  # file, which that server writes 0600 as the same user.
  imageContext = pkgs.runCommand "mcp-getbased-image-context" { } ''
    mkdir -p $out
    cp -r ${agentsSrc}/packages/mcp $out/mcp
    chmod -R u+w $out/mcp
    cat > $out/Containerfile <<EOF
    ARG BASE
    FROM \''${BASE}
    RUN apk add --no-cache python3 py3-pip
    COPY mcp /src/mcp
    RUN pip install --no-cache-dir --break-system-packages /src/mcp && rm -rf /src \
     && npm install -g --no-audit --no-fund --omit=dev supergateway@${supergatewayVersion}
    ENV GETBASED_NO_ENV_FILE=1 PYTHONUNBUFFERED=1
    EXPOSE 8080
    ENTRYPOINT ["supergateway", \
      "--stdio", "getbased-mcp", \
      "--outputTransport", "streamableHttp", \
      "--port", "8080", \
      "--streamableHttpPath", "/mcp", \
      "--stateful", \
      "--sessionTimeout", "60000", \
      "--healthEndpoint", "/healthz", \
      "--logLevel", "info"]
    EOF
  '';

  image = mkLocalImage {
    name = "mcp-getbased";
    tagPrefix = "agents-${builtins.substring 0 7 agentsSrc.rev}-sg${supergatewayVersion}";
    bases.BASE = config.fleet.images.getbased;
    contextDir = imageContext;
    gates = [ "podman-mcp-getbased.service" ];
  };
in
{
  config = lib.mkIf (config.fleet.modules.getbased.enable && hasCredentials) {
    fleet.manualPins = lib.mkMerge [
      image.pins
      {
        mcp-getbased = {
          upstream = "nodejs/node";
        };
      }
    ];

    # Private bridge to litellm (the usual stdio-wrapped shape), and the two isolated
    # bridges it reads from: the context gateway's and getbased-rag's
    # (getbased.nix header).
    fleet.networkRuns = {
      mcp-getbased.attachments = [
        "getbased-mcp"
        "iso-getbased-relay"
        "iso-getbased-rag"
      ];
      litellm.attachments = [ "getbased-mcp" ];
    };

    fleet.logStacks.getbased = [ "mcp-getbased" ];

    fleet.services.connectors.Getbased = {
      url = "http://mcp-getbased:8080/mcp";
      description = "getbased health record: labs, profile sections, wearables, and the health Knowledge Base";
      logoUrl = "https://${config.fleet.webApps.getbased.hostname}/icon-192.png";
      inherit (config.fleet.modules.getbased) exposeRemotely;
    };
    # The read tools, and nothing else, for both keys that reach
    # it. Withheld at the gateway: `getbased_lens_config` answers with the
    # Knowledge Base's key in plain text, and `knowledge_activate_library`
    # changes which library the app searches — both reachable by text in a
    # document a search returns, since tool output goes to the model raw.
    fleet.services.gatewayClients =
      let
        readTools = [
          "getbased_lab_context"
          "getbased_section"
          "getbased_wearables_series"
          "getbased_list_profiles"
          "knowledge_search"
          "knowledge_list_libraries"
          "knowledge_stats"
        ];
      in
      {
        open-webui = {
          mcpServers = [ "Getbased" ];
          mcpToolPermissions.Getbased = readTools;
        };
        claude.mcpToolPermissions.Getbased = readTools;
      };

    sops.secrets."getbased-mcp-env" = mkDotenvSecret (
      config.fleet.site.moduleVault + "/getbased/mcp-env.sops"
    );

    systemd.services.mcp-getbased-image-build = image.service;

    systemd.services.podman-mcp-getbased = {
      after = [
        "podman-getbased-context.service"
        "podman-getbased-rag.service"
      ];
      wants = [
        "podman-getbased-context.service"
        "podman-getbased-rag.service"
      ];
    };

    virtualisation.oci-containers.containers.mcp-getbased = mkRootlessContainer {
      inherit (image) image;
      environmentFiles = [ config.sops.secrets."getbased-mcp-env".path ];
      environment = (appRun "getbased" "mcp-getbased").environment // {
        LENS_URL = "http://getbased-rag:8322";
        LENS_API_KEY_FILE = "/kb/api_key";
      };
      inherit ((appRun "getbased" "mcp-getbased")) volumes;
      # Same reason as mcp-yazio: supergateway spawns a child per session,
      # and something has to reap them.
      extraOptions = [ "--init" ];
    };
  };
}
