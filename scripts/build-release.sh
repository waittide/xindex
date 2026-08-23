#!/usr/bin/env bash
# 构建 release 二进制并复制到仓库根的 bin/ 目录。
#
# 用法：
#   scripts/build-release.sh            # 默认：构建 + 复制
#   scripts/build-release.sh --no-copy  # 仅构建，不复制
#
# 退出码：
#   0 成功
#   非 0 失败

set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/.." && pwd)"
backend_dir="${repo_root}/app/backend"
bin_dir="${repo_root}/bin"
binary_name="source-library"

copy=1
for arg in "$@"; do
    case "${arg}" in
        --no-copy) copy=0 ;;
        *) printf '未知参数：%s\n' "${arg}" >&2; exit 2 ;;
    esac
done

cd "${backend_dir}"
cargo build --release

if [[ "${copy}" -eq 0 ]]; then
    printf '跳过复制，产物保留在 %s/target/release/%s\n' "${backend_dir}" "${binary_name}"
    exit 0
fi

mkdir -p "${bin_dir}"
cp -f "target/release/${binary_name}" "${bin_dir}/${binary_name}"
chmod 0755 "${bin_dir}/${binary_name}"

printf '已复制到 %s/%s\n' "${bin_dir}" "${binary_name}"
