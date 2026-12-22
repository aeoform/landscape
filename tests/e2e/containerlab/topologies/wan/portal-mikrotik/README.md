# MikroTik HotSpot 拓扑

```text
client:eth1 ── lan0 [Landscape] wan0 ── ether2 [RouterOS CHR] ether3 ── eth1:wan
                                              ether1
                                                │
                                     本轮独立的 Docker 管理网
```

| 节点 | 接口和用途 |
| --- | --- |
| client | `192.0.2.10/24`，通过 Landscape 的 LAN 网关 `192.0.2.1` 访问测试站点 |
| router | 运行当前代码构建的 Landscape。wan0 通过 DHCPv4 获取地址、网关和 DNS，LAN 流量经 NAT 共享 WAN 地址 |
| portal | ether2 为 `198.51.100.1/24`，提供 DHCP、DNS 和 HotSpot。ether3 为 `203.0.113.1/24`，连接测试站点 |
| wan | `203.0.113.2/24`，提供独立的 HTTP 测试页面，默认路由指向 CHR |

[拓扑文件](topology.clab.yml)使用 Containerlab 的 [mikrotik_chr](https://containerlab.dev/manual/kinds/mikrotik_chr/) 节点。三个 Linux 节点只连接数据面。CHR 的 ether1 管理接口供 Containerlab 导入[启动配置](hotspot.rsc)，测试进程也通过此接口只读查询 HotSpot 在线会话。测试站点位于 CHR 另一侧，认证前后的访问控制由 RouterOS 执行。

通过 [wan/portal-mikrotik](../../../cases/wan/portal-mikrotik/README.md) 启动。脚本将启动配置的绝对路径传给临时拓扑，等待 CHR 健康后再启动 Landscape。
