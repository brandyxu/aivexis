#!/usr/bin/env bash
set -euo pipefail
umask 077
cd "$(dirname "$0")/.."
root=/opt/aivexis
host=aivexis.muyangxinghe.com
vhost=/etc/nginx/conf.d/aivexis.conf
sha=${1:?缺少版本 SHA}
[[ "$sha" =~ ^[a-f0-9]{40}$ && -r "$root/app.env" ]]
image="aivexis:$sha"

# 发布前构建新镜像，旧实例继续服务；只清理本项目标记的容器，不动 PostgreSQL/Redis。
docker build --label "org.opencontainers.image.revision=$sha" -t "$image" .
install -d -m 700 -o 10001 -g 10001 "$root/data"
if ! docker network inspect aivexis-edge >/dev/null 2>&1; then docker network create aivexis-edge >/dev/null; fi
proxy=$(docker network inspect aivexis-edge --format '{{(index .IPAM.Config 0).Gateway}}')
previous=$(sed -nE 's#^proxy_pass http://127\.0\.0\.1:(54053|54054);$#\1#p' "$root/upstream.conf" 2>/dev/null || true)
port=54053
[[ "$previous" != "$port" ]] || port=54054
name="aivexis-$port"
if docker container inspect "$name" >/dev/null 2>&1; then
    [[ $(docker inspect -f '{{index .Config.Labels "com.aivexis.managed"}}' "$name") == true ]]
    docker rm -f "$name" >/dev/null
fi
args=()
if docker network inspect aivexis-storage >/dev/null 2>&1; then args+=(--network aivexis-storage); fi
if [[ -f "$root/bootstrap-password" ]]; then args+=(--mount "type=bind,src=$root/bootstrap-password,dst=/run/aivexis-bootstrap,readonly"); fi

backup=$(mktemp -d "$root/rollback.XXXXXX")
[[ ! -f "$vhost" ]] || cp -p "$vhost" "$backup/vhost"
[[ ! -f "$root/upstream.conf" ]] || cp -p "$root/upstream.conf" "$backup/upstream"
switched=0
candidate=0
done_ok=0
cleanup() {
    local code=$?
    trap - EXIT
    if (( ! done_ok )); then
        if (( switched )); then
            if [[ -f "$backup/vhost" ]]; then cp -p "$backup/vhost" "$vhost"; elif [[ -f "$vhost" ]]; then unlink "$vhost"; fi
            if [[ -f "$backup/upstream" ]]; then cp -p "$backup/upstream" "$root/upstream.conf"; elif [[ -f "$root/upstream.conf" ]]; then unlink "$root/upstream.conf"; fi
            nginx -t && systemctl reload nginx || echo '警告：代理回滚失败，请检查 Nginx' >&2
        fi
        if (( candidate )); then docker logs --tail 24 "$name" >&2 || true; docker rm -f "$name" >/dev/null || true; fi
    fi
    rm -r -- "$backup"
    exit "$code"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
candidate=1
docker run -d --name "$name" --label com.aivexis.managed=true --restart unless-stopped --network aivexis-edge "${args[@]}" \
    --publish "127.0.0.1:$port:8080" --env-file "$root/app.env" -e "AIVEXIS_TRUSTED_PROXY=$proxy" \
    --mount "type=bind,src=$root/data,dst=/data" --read-only --tmpfs /tmp:rw,nosuid,nodev,noexec,size=16m,mode=1777 \
    --tmpfs /var/cache/aivexis:rw,nosuid,nodev,noexec,size=64m,uid=10001,gid=10001,mode=0750 \
    --cap-drop ALL --security-opt no-new-privileges --log-opt max-size=10m --log-opt max-file=3 "$image" >/dev/null
healthy=0
for _ in {1..36}; do
    if curl -fsS --max-time 4 "http://127.0.0.1:$port/api/health" >/dev/null \
        && curl -fsS --max-time 4 "http://127.0.0.1:$port/" | grep -q 'id="app"'; then healthy=1; break; fi
    sleep 2
done
(( healthy )) || { echo '候选版本健康检查失败' >&2; exit 1; }

# 候选通过检查再切换域名；配置校验或 HTTPS 回归失败则恢复旧 Nginx 路由。
switched=1
printf 'proxy_pass http://127.0.0.1:%s;\n' "$port" >"$root/upstream.next"
mv "$root/upstream.next" "$root/upstream.conf"
install -m 644 deploy/nginx.cx.conf "$vhost"
nginx -t
systemctl reload nginx
for _ in {1..10}; do
    if curl -fsS --max-time 5 --resolve "$host:443:127.0.0.1" "https://$host/api/health" >/dev/null; then done_ok=1; break; fi
    sleep 1
done
(( done_ok )) || { echo '域名 HTTPS 检查失败' >&2; exit 1; }
# 先给旧 Nginx worker 留一点时间完成在途请求，保留旧镜像以便人工回滚。
if [[ -n "$previous" ]]; then
    sleep 5
    docker stop -t 15 "aivexis-$previous" >/dev/null || true
fi
printf '%s\n' "$sha" >"$root/current-revision"
printf '已发布 %s，HTTPS 健康检查通过：%s\n' "$sha" "$host"
