#!/usr/bin/env bash
# Check out the Reflective-Lab sibling repos that arena-tests consumes via
# relative path dependencies (see Cargo.toml [workspace.dependencies] and
# [patch.crates-io], plus the transitive closure through helms,
# atelier-showcase, and runtime-runway).
#
# Local layout (arena-tests lives at reflective/arena-tests):
#   ../bedrock-platform/<repo>       -> platform repos
#   ../mosaic-extensions/<repo>      -> extension repos
#   ../<repo>                        -> reflective-root siblings
#
# In CI, GITHUB_WORKSPACE (/home/runner/work/arena-tests/arena-tests) plays
# the role of reflective/arena-tests, so its parent acts as the reflective
# root and the topology below mirrors the local tree exactly. Adapted from
# mosaic-extensions/arbiter-policy/scripts/ci/checkout-reflective-siblings.sh.
set -euo pipefail

workspace="${GITHUB_WORKSPACE:-$(git rev-parse --show-toplevel)}"

checkout_reflective_repo() {
  local repo="$1"
  local relative_path="$2"
  local dest="${workspace}/${relative_path}"

  if [[ -d "$dest/.git" ]]; then
    echo "ok: ${relative_path} already checked out"
    return
  fi

  if [[ -e "$dest" ]]; then
    echo "error: ${dest} exists but is not a git checkout" >&2
    exit 1
  fi

  mkdir -p "$(dirname "$dest")"
  echo "==> checkout Reflective-Lab/${repo} -> ${relative_path}"
  GIT_TERMINAL_PROMPT=0 git clone --depth=1 --quiet "https://github.com/Reflective-Lab/${repo}.git" "$dest"
}

# Platform repos.
checkout_reflective_repo axiom ../bedrock-platform/axiom
checkout_reflective_repo converge ../bedrock-platform/converge
checkout_reflective_repo helms ../bedrock-platform/helms
checkout_reflective_repo organism ../bedrock-platform/organism

# Extension repos.
checkout_reflective_repo arbiter-policy ../mosaic-extensions/arbiter-policy
checkout_reflective_repo embassy-ports ../mosaic-extensions/embassy-ports
checkout_reflective_repo ferrox-solvers ../mosaic-extensions/ferrox-solvers
checkout_reflective_repo manifold-adapters ../mosaic-extensions/manifold-adapters
checkout_reflective_repo mnemos-knowledge ../mosaic-extensions/mnemos-knowledge
checkout_reflective_repo prism-analytics ../mosaic-extensions/prism-analytics

# Root coordination repo: cross-extension-smoke fixtures include applet
# intent JSON from the root repo's KB via ../KB relative to this repo's
# parent (include_str! follows the symlink).
checkout_reflective_repo reflective ../_reflective-root
kb_link="${workspace}/../KB"
if [[ ! -e "$kb_link" ]]; then
  echo "==> symlink KB -> _reflective-root/KB"
  ln -s "_reflective-root/KB" "$kb_link"
fi

# Reflective-root siblings.
checkout_reflective_repo atelier-showcase ../atelier-showcase
checkout_reflective_repo runtime-runway ../runtime-runway
# commerce-rails backs runtime-runway's workspace.dependencies entry.
checkout_reflective_repo commerce-rails ../commerce-rails
