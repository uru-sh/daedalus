# getbased's Knowledge Base server and its library manager
# (github.com/elkimek/getbased-agents, AGPL-3.0: packages/rag, "lens", and
# packages/dashboard, built from the commit agents-source.nix pins; there are
# no published images). Its traps and its key: AGENTS.md.
#
# getbased-rag is what the app's Knowledge Base talks to: the browser POSTs
# {version, query, top_k} to /query with a Bearer key and no cookies, so there
# is no forward auth (it would 302 every query). The server makes the key on
# its first start into <data>/api_key; the MCP server (mcp.nix) and the
# library read the file. Without the key anyone at home still gets `/`,
# `/health` (a chunk count) and the API docs: lens has no switch for them.
#
# Rotate the key: `sudo rm <data>/api_key`, restart podman-getbased-rag (it
# makes a new one), then podman-getbased-library and podman-mcp-getbased, then
# paste it into one browser (Settings › AI › Knowledge Base).
#
# Embeddings run IN this container: BAAI/bge-m3, ONNX weights under
# <data>/hf-cache (~2.2 GB). The vector store is Qdrant on disk under
# <data>/qdrant.
#
# getbased-library is the way in for documents: the app cannot upload to an
# external Knowledge Base. It reaches getbased-rag over the private bridge,
# with the same key file, behind the Pocket ID gate.
#
# Bumping: agents-source.nix; the image rebuilds on the change.

{
  config,
  appFolder,
  appRun,
  lib,
  pkgs,
  mkLocalImage,
  mkRootlessContainer,
  ...
}:

let
  agents = import ./agents-source.nix pkgs config.fleet.modules.getbased.release.agents;

  # A python pin a host may share with other images. Stay on Python 3.14 until onnxruntime
  # publishes wheels for 3.15.
  pythonImage = config.fleet.images.getbased-kb;

  kbDir = appFolder "getbased" "kb";
  # Written by the MCP server (mcp.nix), read by the dashboard.
  activityDir = appFolder "getbased" "mcp-activity";
  appOrigin = "https://${config.fleet.webApps.getbased.hostname}";

  # CPU torch first, alone (`--no-deps`: that index lacks the locked versions
  # of its dependencies, which then come from PyPI with the rest), from its
  # own index: sentence-transformers is a hard
  # dependency of getbased-rag, and PyPI's default torch wheel drags in
  # gigabytes of CUDA this box would never load (torch is installed but never
  # imported: embeddings run on onnxruntime). The dashboard depends on
  # getbased-mcp, installed from the same tree so nothing comes from PyPI's
  # copy of these packages. Every third-party version is upstream's own
  # lock file (agents-source.nix `constraints`), so a rebuild installs what
  # upstream tested, not whatever PyPI serves that day.
  imageContext = pkgs.runCommand "getbased-kb-image-context" { } ''
    mkdir -p $out
    cp -r ${agents.src}/packages $out/packages
    cp ${agents.constraints} $out/constraints.txt
    cat > $out/Containerfile <<EOF
    ARG BASE
    FROM \''${BASE}
    COPY packages /src
    COPY constraints.txt /constraints.txt
    RUN pip install --no-cache-dir --no-deps -c /constraints.txt --index-url https://download.pytorch.org/whl/cpu torch \
     && pip install --no-cache-dir -c /constraints.txt "/src/rag[full]" /src/mcp /src/dashboard \
     && rm -rf /src /constraints.txt
    ENV GETBASED_NO_ENV_FILE=1 PYTHONUNBUFFERED=1
    EOF
  '';

  image = mkLocalImage {
    name = "getbased-kb";
    tagPrefix = "agents-${builtins.substring 0 7 agents.src.rev}";
    bases.BASE = pythonImage;
    contextDir = imageContext;
    gates = [
      "podman-getbased-rag.service"
      "podman-getbased-library.service"
    ];
  };
in
{
  config = lib.mkIf config.fleet.modules.getbased.enable {
    fleet.manualPins = lib.mkMerge [
      image.pins
      {
        getbased-kb = {
          upstream = "python/cpython";
          note = "Stay on the 3.14 line until onnxruntime ships a wheel for 3.15: the build fails without one. A host may share this literal with another image's pin.";
        };
      }
    ];

    # getbased-rag is isolated (its own iso-getbased-rag-net, traefik the
    # one other peer); the library sits only on that bridge, so the gate in
    # front of it is the only way in too (getbased.nix header).
    fleet.networkRuns.getbased-library.attachments = [ "iso-getbased-rag" ];

    # Container root = the operator, the image's default user. 0700: the
    # chunks under qdrant/ are document text in the clear.
    fleet.statePaths = {
      ${kbDir}.mode = "0700";
      ${activityDir}.mode = "0700";
    };

    fleet.webApps.getbased-rag = {
      hostname = lib.mkDefault "health-kb.${config.fleet.baseDomain}";
      serviceName = config.fleet.moduleDefinitions.getbased.native.routes.getbased-rag.run;
      port = config.fleet.moduleDefinitions.getbased.native.routes.getbased-rag.port;
      isolated = true;
      healthPath = config.fleet.moduleDefinitions.getbased.native.routes.getbased-rag.probe;
    };

    fleet.webApps.getbased-library = {
      hostname = lib.mkDefault "health-library.${config.fleet.baseDomain}";
      serviceName = config.fleet.moduleDefinitions.getbased.native.routes.getbased-library.run;
      port = config.fleet.moduleDefinitions.getbased.native.routes.getbased-library.port;
      auth = "oidc";
      healthPath = config.fleet.moduleDefinitions.getbased.native.routes.getbased-library.probe;
    };
    fleet.ssoClients.getbased-library = {
      displayName = "Getbased Knowledge Base";
      description = "Knowledge Base libraries for the health record";
    };

    fleet.logStacks.getbased = [
      "getbased-rag"
      "getbased-library"
    ];

    systemd.services.getbased-kb-image-build = image.service;

    # The dashboard reads the key the server writes on its first start.
    systemd.services.podman-getbased-library = {
      after = [ "podman-getbased-rag.service" ];
      wants = [ "podman-getbased-rag.service" ];
    };

    virtualisation.oci-containers.containers = {
      getbased-rag = mkRootlessContainer {
        inherit (image) image;
        cmd = [
          "lens"
          "serve"
        ];
        environment = (appRun "getbased" "getbased-rag").environment // {
          LENS_HOST = "0.0.0.0";
          LENS_CORS_ORIGINS = appOrigin;
          # lens fetches into <data>/hf-cache but looks for a cached
          # model under <data>/hf-cache/hub first; naming the real cache
          # here is what lets a restart find it instead of asking HF again.
          # Never call Hugging Face (AGENTS.md): the model is cached.
          # No GPU provider serves it: skip the probe for one.
          # Lab PDFs and notes, not books: 64 MB, against lens's 256 MB.
        };
        inherit ((appRun "getbased" "getbased-rag")) volumes;
        extraOptions = [ "--memory=6g" ];
      };

      getbased-library = mkRootlessContainer {
        inherit (image) image;
        # uvicorn on the app factory, the way upstream's own `serve --reload`
        # runs it: `getbased-dashboard serve` prints a login URL carrying the
        # key on every start, into the journal and Loki. No access log
        # either (a pasted `?key=` URL would land in it).
        cmd = [
          "uvicorn"
          "--factory"
          "getbased_dashboard.server:create_app"
          "--host"
          "0.0.0.0"
          "--port"
          "8323"
          "--no-access-log"
        ];
        environment = (appRun "getbased" "getbased-library").environment // {
          LENS_URL = "http://getbased-rag:8322";
          LENS_API_KEY_FILE = "/kb/api_key";
        };
        inherit ((appRun "getbased" "getbased-library")) volumes;
      };
    };
  };
}
