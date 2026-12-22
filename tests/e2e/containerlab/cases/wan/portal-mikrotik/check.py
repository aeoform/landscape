"""Check both sides of a real RouterOS HotSpot session and LAN forwarding."""

import ipaddress
import json
import subprocess
import sys
import time

router, client, chr_address, api_script = sys.argv[1:]
chr_ip = ipaddress.IPv4Address(chr_address)
probe_url = "http://probe.test/ok"
login_url = "http://portal.test/login"


def command(*args, body=None):
    return subprocess.run(
        args, input=body, text=True, stdout=subprocess.PIPE, timeout=12, check=True
    ).stdout


def api(path, update=None, method="PUT"):
    args = ["bash", api_script, router, "services/" + path]
    if update is not None:
        args.extend(["-X", method, "--json", "@-"])
    elif method == "DELETE":
        args.extend(["-X", "DELETE"])
    result = command(*args, body=None if update is None else json.dumps(update))
    return json.loads(result)["data"]


def wait_for(label, check, timeout=20):
    deadline = time.monotonic() + timeout
    while True:
        result = check()
        if result:
            print(f"PASS {label}", flush=True)
            return result
        if time.monotonic() >= deadline:
            raise RuntimeError(f"Timed out waiting for {label}. WAN runtime: {runtime()}")
        time.sleep(0.5)


def runtime():
    return api(path + "/runtime-status")


def lease():
    data = command("docker", "exec", router, "ip", "-4", "-j", "addr", "show", "dev", "wan0")
    pool = {f"198.51.100.{n}" for n in range(50, 61)}
    for interface in json.loads(data):
        for address in interface["addr_info"]:
            if address["local"] in pool:
                return address["local"]
    return None


def active_session():
    # Containerlab's CHR management interface is separate from the HotSpot data path.
    clients = json.loads(command(
        "curl", "--noproxy", "*", "-fsS", "--max-time", "5", "-u", "admin:admin",
        f"http://{chr_ip}/rest/ip/hotspot/active",
    ))
    if not clients:
        return None
    session, = clients
    assert session["user"] == "landscape" and session["login-by"] == "http-pap", session
    assert session["address"] == wan_ip, session
    return session


def lan_access():
    # Resolve only on the LAN peer. Landscape must resolve both names using DHCP DNS.
    result = command(
        "docker", "exec", client, "curl", "--noproxy", "*", "-sS", "--max-time", "4",
        "--resolve", "probe.test:80:203.0.113.2", "-w", "\n%{http_code} %{redirect_url}", probe_url,
    )
    body, status = result.rsplit("\n", 1)
    if status.startswith("302 " + login_url + "?"):
        return False
    if status.strip() == "200" and body.strip() == "landscape-wan-ok":
        return True
    raise RuntimeError(f"Unexpected LAN response: {status}, {body[:100]}")


def intercepted():
    return not active_session() and not lan_access()


def online():
    session = active_session()
    if session and runtime()["portal"] == "online" and lan_access():
        print(f"HotSpot active row {session['.id']}, uptime {session['uptime']}", flush=True)
        return True
    return False


link, = api("wan-links")
path = "wan-links/" + link["id"]
wan_ip = wait_for("DHCPv4 lease from RouterOS", lease)
wait_for("RouterOS DNS published on the WAN", lambda: runtime()["upstream_dns"]["ipv4"] == ["198.51.100.1"])
assert intercepted(), "expected HotSpot interception before login"
print(f"PASS initial redirect to {login_url} for WAN {wan_ip}", flush=True)

profile = api("portal-profiles", {
    "name": "RouterOS lab",
    "probe": {
        "request": {"method": "GET", "url": probe_url},
        "online": {"t": "body_contains", "text": "landscape-wan-ok"},
        "login_required": {"t": "status", "code": 302},
        "extract": {"dst": {"t": "location_query", "key": "dst"}},
    },
    "login": [{
        "name": "login",
        "request": {
            "method": "POST",
            "url": login_url,
            "body": {
                "t": "form",
                "fields": {
                    "username": "${username}",
                    "password": "${password}",
                    "dst": "${probe.dst}",
                },
            },
        },
        "expect": {"t": "status", "code": 200},
    }],
    "logout": {"name": "logout", "request": {"method": "GET", "url": "http://portal.test/logout"}},
}, "POST")
profile_path = "portal-profiles/" + profile["id"]
assert "credentials" not in api(profile_path)
config = api(path)
config["portal"] = {
    "enable": True,
    # With a 20s session this leaves a window between expiry and the next probe at 26s.
    "interval_secs": 13,
    "retry_interval_secs": 2,
    "credentials": {"username": "landscape", "password": "lab-only"},
    "profile_id": profile["id"],
}
saved = api(path, config)
assert "login" not in saved["portal"]
assert "password" not in saved["portal"]["credentials"]
wait_for("Landscape online, authenticated WAN address and LAN forwarding", online)
wait_for("RouterOS session expiry restores interception", intercepted, 30)
# RouterOS can reuse the active table row ID for the same host. The observed
# empty table and intervening redirect above establish the session boundary.
wait_for("automatic login restores the HotSpot session and LAN forwarding", online)

# A workflow change must log out via the old profile and reload without a WAN edit.
profile["probe"]["login_required"]["code"] = 307
profile = api(profile_path, profile)
wait_for("profile update logs out and applies the new probe", lambda: runtime()["portal"] == "retry" and intercepted(), 8)
profile["probe"]["login_required"]["code"] = 302
api(profile_path, profile)
wait_for("restoring the shared profile reauthenticates the same WAN", online, 8)
config = api(path)
assert config["update_at"] == saved["update_at"]
config["portal"]["enable"] = False
api(path, config)
wait_for(
    "disabling Portal logs out before expiry",
    lambda: runtime()["portal"] == "stopped" and intercepted(),
    timeout=8,
)

config = api(path)
config["portal"] = {}
api(path, config)
api(profile_path, method="DELETE")
assert not api("portal-profiles")
print("PASS detached profile removed", flush=True)
