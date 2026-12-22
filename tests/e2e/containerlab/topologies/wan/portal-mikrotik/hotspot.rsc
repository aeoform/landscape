/ip address add address=198.51.100.1/24 interface=ether2
/ip address add address=203.0.113.1/24 interface=ether3
/ip pool add name=clients ranges=198.51.100.50-198.51.100.60
/ip dhcp-server network add address=198.51.100.0/24 gateway=198.51.100.1 dns-server=198.51.100.1
/ip dhcp-server add name=dhcp interface=ether2 address-pool=clients lease-time=5m disabled=no
/ip dns set allow-remote-requests=yes
/ip dns static add name=probe.test address=203.0.113.2
/ip hotspot profile add name=portal hotspot-address=198.51.100.1 dns-name=portal.test login-by=http-pap
/ip hotspot add name=hotspot interface=ether2 profile=portal disabled=no
/ip hotspot user profile add name=short session-timeout=20s add-mac-cookie=no
/ip hotspot user add name=landscape password=lab-only profile=short
