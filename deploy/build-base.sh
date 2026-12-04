#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
# 基础镜像版本与业务 Git SHA 分离。调整工具链或内层代理时升级 BASE_VERSION。
registry=${REGISTRY:-registry.muyangxinghe.com/aivexis/base}
version=${BASE_VERSION:-1}
for target in runtime build; do
    tag="$registry:$target-$version"
    docker build --pull --target "$target" -f deploy/Dockerfile.base -t "$tag" .
    docker push "$tag"
done
