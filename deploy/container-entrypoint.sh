#!/usr/bin/env bash
set -euo pipefail
# 白名单仅替换可信代理地址，保留 Nginx 自己的 $host / $uri 等变量。
[[ "$AIVEXIS_TRUSTED_PROXY" =~ ^[0-9.]+$ ]]
envsubst '${AIVEXIS_TRUSTED_PROXY}' </etc/aivexis/nginx.conf.template >/tmp/aivexis-nginx.conf
nginx -t -c /tmp/aivexis-nginx.conf

# 任一进程退出就关闭另一进程，不留下只返回静态 HTML 的半失效容器。
/usr/local/bin/aivexis &
backend=$!
nginx -c /tmp/aivexis-nginx.conf -g 'daemon off;' &
frontend=$!
stop() {
    kill -TERM "$backend" 2>/dev/null || true
    kill -QUIT "$frontend" 2>/dev/null || true
    wait "$backend" "$frontend" 2>/dev/null || true
}
trap 'stop; exit 0' TERM INT
result=0
wait -n "$backend" "$frontend" || result=$?
stop
exit "$result"
