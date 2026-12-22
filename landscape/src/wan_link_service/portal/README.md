# WAN Portal 认证

在「Portal 认证模板」中导入[多步示例](example.json)，按实际 Portal 修改名称、请求地址、字段和判断条件。示例域名和返回值仅用于说明格式。保存后进入拓扑页，选中 WAN 链路，打开「Portal 认证」，选择模板并填写账号、密码、IPv4 DNS 和探测周期。也可以从链路编辑框新建或编辑模板。

多个 WAN 可以引用同一模板。修改请求流程后，各链路独立结束旧认证会话并重新探测，WAN 无需重新拨号。只改模板名称或备注不会中断会话。停用 Portal 会保留绑定，删除模板前请在所有引用它的 WAN 上清空模板选择并保存。

## API 配置

将示例文件作为请求体提交到 `POST /api/v1/services/portal-profiles`，从响应的 `data.id` 取得模板 ID。将以下字段合入 WAN Link 原配置，替换示例 UUID 和凭据，通过 `PUT /api/v1/services/wan-links/{id}` 保存。更新时需保留读到的 `update_at`。

```json
{
  "portal": {
    "enable": true,
    "profile_id": "aa2e40eb-d3cd-41cf-b63b-40b3df783ca1",
    "credentials": { "username": "demo", "password": "example-only" },
    "dns_servers": [],
    "interval_secs": 60,
    "retry_interval_secs": 15
  }
}
```

认证默认关闭，获得 IPv4 地址后启动。地址变化、重新拨号或修改链路认证配置都会重建客户端。

## 使用方式

1. 将 `probe.request` 设为联网后有确定响应的 GET 请求。例如正常返回 204，未认证时返回 302。只有匹配 `login_required` 才会登录。DNS 超时、网络异常和未识别的响应只触发重新探测。
2. 按顺序配置 `login` 中的 1 到 16 个步骤。简单表单只需一个 POST。每个步骤的 `name` 必须唯一，使用字母、数字和下划线。保留名称为 `probe` 和 `wan`。
3. 通过 `extract` 给响应字段命名。示例中的 `probe.ssid` 来自 302 的 Location 查询参数，`init.realm` 来自初始化请求的 JSON 响应。提取失败时不会执行后续登录步骤。
4. 登录步骤默认接受 2xx 响应。可用 `expect` 指定成功条件，用 `rejected` 指定明确的凭据错误。登录收到 401、403 或匹配 `rejected` 时暂停，修改配置或重新连接可恢复。完成所有步骤后仍需再次探测通过才算在线。
5. 联网后每隔 `interval_secs` 秒探测一次，默认 60 秒。失败后按 `retry_interval_secs` 重试，默认 15 秒。`keepalive` 和 `logout` 均可省略。仅对本次客户端完成的认证执行保活和注销。停止服务时若原 WAN 会话仍可用，最多等待注销请求 2 秒。

## 请求和响应

| 字段 | 格式 |
| --- | --- |
| `method`、`url` | GET 或 POST，固定 HTTP(S) 地址，不自动跟随重定向 |
| `headers`、`query` | 键值均为字符串。查询参数由客户端编码 |
| `body` | 省略或使用 `{"t":"form","fields":{}}`、`{"t":"json","value":{}}`、`{"t":"raw","content_type":"text/plain","content":""}` |
| `extract` 的值 | `{"t":"location_query","key":"ssid"}`、`{"t":"header","name":"x-region"}`、`{"t":"json","path":"/data/realm"}` |
| `online`、`login_required`、`expect`、`rejected` | `{"t":"status","code":204}`、`{"t":"body_contains","text":"online"}`、`{"t":"json_eq","path":"/code","value":0}` |

请求头、查询参数和请求体的字符串值支持单次变量替换。可用变量为 `${wan.ipv4}`、`${wan.mac}`（接口有 MAC 时）、`${timestamp}`（Unix 秒），登录阶段还可使用 `${username}`、`${password}` 和 `${步骤名.字段名}`。JSON 路径使用 JSON Pointer。表单和 JSON 自动编码，raw 直接填入原文。

指定 DNS 优先于链路下发的 DNS，两者都为空时才走系统解析。系统解析使用主机的 DNS 路径。Cookie 只保存在内存中，仅在相同协议、主机和端口之间使用。需要浏览器脚本、交互式验证码或跨子域 Cookie 的 Portal 暂不支持。

模板导出不包含链路账号密码。导入或修改模板前，请核对所有请求地址，分享前请检查请求常量中是否含敏感值。请用 HTTPS 提交凭据，避免把密码写进 URL、查询参数或模板常量。WAN Link 接口会隐藏 `credentials.password`，更新时省略该字段可保留原值。数据库和配置备份仍包含原始配置，应限制其访问权限。
