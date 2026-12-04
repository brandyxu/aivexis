#!/usr/bin/env bash
set -euo pipefail
umask 077
# 安装至 /opt/aivexis/release.sh。来源只允许已推送到 origin/main 的确切提交。
root=/opt/aivexis
repo=https://github.com/brandyxu/aivexis.git
sha=${1:?用法: release.sh <完整 Git SHA>}
[[ "$sha" =~ ^[a-f0-9]{40}$ ]]
exec 9>"$root/deploy.lock"
flock -n 9 || { echo '已有部署在运行'; exit 1; }
if [[ ! -d "$root/git/.git" ]]; then git clone --no-checkout "$repo" "$root/git"; fi
git -C "$root/git" fetch --prune origin '+refs/heads/main:refs/remotes/origin/main'
git -C "$root/git" merge-base --is-ancestor "$sha" origin/main
stage=$(mktemp -d "$root/build.XXXXXX")
trap '[[ -d "$stage" ]] && rm -r -- "$stage"' EXIT
git -C "$root/git" archive "$sha" | tar -x -C "$stage"
bash "$stage/deploy/cx-rollout.sh" "$sha"
