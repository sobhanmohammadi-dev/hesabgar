#!/usr/bin/env bash
# Check the version policy for the workspace crates.
#
# Rules:
#   1. Tusi and hesabgar-core versions must be 0.MINOR.PATCH.
#   2. No version at or above 1.0.0 is allowed.
#   3. The workspace Cargo.lock must contain the same version for each crate.
#   4. If a release ref is given (branch name or tag), it must be v0.x.y and
#      must match the Tusi Cargo.toml version.
#
# The script can be run from the repository root or from crates/tusi.
# Usage: bash crates/tusi/scripts/check-version.sh [release-ref]

set -euo pipefail

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
crate_dir=$(cd "${script_dir}/.." && pwd)
repo_root=$(cd "${crate_dir}/../.." && pwd)
manifest="${crate_dir}/Cargo.toml"
core_manifest="${repo_root}/crates/hesabgar-core/Cargo.toml"
lockfile="${repo_root}/Cargo.lock"

read_version() {
    local manifest_path="$1"
    sed -n 's/^version = "\([^"]*\)"/\1/p' "${manifest_path}" | head -n 1
}

validate_version() {
    local name="$1"
    local version="$2"
    if [[ -z "${version}" ]]; then
        echo "error: cannot read ${name} version" >&2
        exit 1
    fi
    if [[ ! "${version}" =~ ^0\.([0-9]+)\.([0-9]+)$ ]]; then
        echo "error: ${name} version '${version}' is not in the 0.MINOR.PATCH series" >&2
        exit 1
    fi
    local major="${version%%.*}"
    if (( major >= 1 )); then
        echo "error: ${name} version '${version}' is >= 1.0.0 and is forbidden" >&2
        exit 1
    fi
}

lock_version_for() {
    local name="$1"
    if [[ ! -f "${lockfile}" ]]; then
        return 0
    fi
    awk -v pkg="${name}" '
        $0 == "name = \"" pkg "\"" { found = 1; next }
        found && /^version = "/ {
            gsub(/^version = "/, "")
            gsub(/"$/, "")
            print
            exit
        }
    ' "${lockfile}"
}

check_crate() {
    local name="$1"
    local manifest_path="$2"
    local version
    version=$(read_version "${manifest_path}")
    validate_version "${name}" "${version}"
    if [[ -f "${lockfile}" ]]; then
        local lock_version
        lock_version=$(lock_version_for "${name}")
        if [[ "${lock_version}" != "${version}" ]]; then
            echo "error: Cargo.lock has ${name} ${lock_version:-<missing>}, ${manifest_path} has ${version}" >&2
            exit 1
        fi
    fi
}

tusi_version=$(read_version "${manifest}")
check_crate "tusi" "${manifest}"
check_crate "hesabgar-core" "${core_manifest}"
core_version=$(read_version "${core_manifest}")

if [[ $# -ge 1 ]]; then
    ref="$1"
    if [[ "${ref}" != "v${tusi_version}" ]]; then
        echo "error: release ref '${ref}' does not match v${tusi_version}" >&2
        exit 1
    fi
fi

echo "version check passed: tusi ${tusi_version}, hesabgar-core ${core_version} (< 1.0.0)"
