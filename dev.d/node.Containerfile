# What the steps of the pages and the website need. pnpm is the one each package.json names.
FROM docker.io/library/node:24
RUN corepack enable
ENV CI=true COREPACK_HOME=/cache/corepack COREPACK_ENABLE_DOWNLOAD_PROMPT=0 \
    npm_config_store_dir=/cache/pnpm pnpm_config_store_dir=/cache/pnpm
