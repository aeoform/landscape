# 使用 RouterOS HotSpot 验证 WAN Portal 客户端

从仓库根目录运行 `just e2e-wan-portal-mikrotik`，也可随 `just e2e` 执行。使用[四节点拓扑](../../../topologies/wan/portal-mikrotik/README.md)，首次运行需要 Docker 能获取官方镜像 `mikrotik/chr:7.24.5`。建议使用 Containerlab 0.83.0 和 KVM。宿主机需要 curl 和 Python 3。等待 CHR 就绪的上限为 360 秒。

本用例只在隔离的实验链路上使用 HTTP PAP 和虚构账号。不要将真实账号写入用例或对外发布管理端口。

1. 等待 wan0 从 CHR 获取 `198.51.100.50–60` 范围内的地址，核对链路状态中的上游 DNS 为 `198.51.100.1`。
2. 在 Portal 功能关闭时，确认 CHR 没有在线用户，LAN 请求被 302 重定向到 `portal.test/login`。
3. 通过 Landscape API 创建独立的 Portal 模板，WAN 通过 profile_id 绑定模板并设置账号密码。探测 `http://probe.test/ok`，从 Location 提取 `dst`，通过表单提交给固定的登录地址。只有 LAN 探测工具预先指定测试站点 IP，Landscape 需要自行通过链路 DNS 解析两个域名。
4. 同时核对 Landscape 的在线状态、RouterOS 记录的认证方式和 WAN 源地址、LAN 实际得到的站点内容。HotSpot 的登录响应和测试页都可能是 HTTP 200，仅凭状态码不能判断是否放行。
5. CHR 在 20 秒后强制结束会话。客户端每 13 秒探测一次，通常在第 26 秒重新登录。用例要求观察到中间的 302 拦截，确认在线表清空，随后重新出现同一 WAN 地址的已认证记录并恢复访问。
6. 将模板的登录条件临时改为 307，验证旧会话注销、探测进入重试。恢复 302 后核对自动登录成功，WAN 配置版本保持不变。
7. 关闭 Portal，检查服务停止、CHR 会话消失、LAN 再次被拦截。此步骤超时时间短于会话租期，避免把自然超时误判为注销成功。最后解除绑定并删除模板。

若启动失败，先检查 `chr-launch` 日志中的配置导入结果。可用 `E2E_KEEP_LAB=1 just e2e-wan-portal-mikrotik` 保留现场，结束后按脚本提示销毁实验。
