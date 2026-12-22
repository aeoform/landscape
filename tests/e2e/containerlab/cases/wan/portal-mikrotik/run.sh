#!/usr/bin/env bash
set -euo pipefail

case_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
source "$case_dir/../../../lib/lab.sh"
case_name=wan/portal-mikrotik
layout="$lab_root/topologies/$case_name"
export LANDSCAPE_CHR_CONFIG="$layout/hotspot.rsc"

prepare_peers() {
    local deadline=$((SECONDS + 360))
    portal="clab-$LANDSCAPE_LAB_NAME-portal"
    docker exec "$lan_peer" ip addr add 192.0.2.10/24 dev eth1
    docker exec "$lan_peer" ip route add default via 192.0.2.1
    docker exec "$wan" sh -ec 'mkdir /tmp/www; echo landscape-wan-ok >/tmp/www/ok'
    docker exec -d "$wan" python3 -u -m http.server 80 --directory /tmp/www

    # The management VRF, both data ports and the .rsc import must all be ready.
    until [[ $(docker inspect --format '{{.State.Health.Status}}' "$portal") == healthy ]]; do
        if (( SECONDS >= deadline )) || docker logs "$portal" 2>&1 | grep -q 'FAILED'; then
            echo "RouterOS did not finish HotSpot bootstrap" >&2
            return 1
        fi
        sleep 2
    done
}

case_diagnostics() {
    docker logs --tail 25 "clab-$LANDSCAPE_LAB_NAME-portal" 2>&1
    docker exec "$router" ip -4 addr show dev wan0
    docker exec "$router" ip -4 route show
    router_api services/wan-links/status
}

run_case() {
    local address
    address=$(docker inspect --format '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$portal")
    python3 -I "$case_dir/check.py" "$router" "$lan_peer" "$address" "$lab_root/lib/router-api.sh"
}

run_lab_with_config "$layout/topology.clab.yml" client generate_init_config \
    --disable firewall,time --wan-iface wan0 --wan-mode dhcp \
    --lan-name Home --lan-vid 10 --lan-member lan0 --lan-ip 192.0.2.1/24 \
    --lan-dhcp-range 192.0.2.100-192.0.2.150 --lan-dhcp-lease 600
