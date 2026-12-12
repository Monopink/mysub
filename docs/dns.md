# DNS 配置与客户端接管

这些设置保护的是经过客户端代理内核的 DNS。订阅转换器运行在服务器上，
不能修改设备的系统 DNS、浏览器设置或防火墙；使用系统代理也不等同于接管整台设备的 DNS。

## 配置覆盖范围

| 配置 | 基础模板 | 默认 DNS 出口 |
| --- | --- | --- |
| `beginner-clash`、`beginner-shadowrocket`、`office-clash` 的 Clash 输出 | `beginner-clash.yaml` | `节点选择` |
| `universal`、`main`、`apple-tv` 的 Clash 输出 | `clash.yaml` | `🌐 墙外` |
| `main-backup` 的 Clash 输出 | `clash.yaml` | `🌐 国际` |
| `beginner-clash`、`beginner-shadowrocket`、`office-clash`、`universal`、`main`、`main-backup`、`apple-tv` 的 Shadowrocket 输出 | `beginner-shadowrocket.conf` | 按 Shadowrocket 的代理规则处理 |
| `nobase` | 继承全局同格式模板；全局未设置时为空 | 取决于实际基础模板及客户端设置 |

Cloudflare Worker 使用 `embedded://base/...` 加载仓库内嵌资源，
不支持 `base/xxx.yaml` 这类本地文件路径。外部配置未声明对应模板、路径无效，
或外部配置本身加载失败时，沿用全局同格式设置。已选中的基础模板加载失败、
内容为空或渲染失败时，转换器返回错误。

这里只对表中对应的输出格式提供 DNS 基础模板。转换成节点列表或其他格式时，
不能假定这些 DNS 设置会随节点一起导入。旧 Clash 内核不支持所有 Mihomo DNS 字段，
Clash 格式的完整配置应使用兼容这些字段的 Mihomo 客户端。

Profile 的 **Target** 选择 `auto` 时由 Rust 按上游 UA 规则选择格式，未知 UA 返回 400；
选择具体格式时固定输出。Auto 的 Shadowrocket UA 得到 `mixed` 节点订阅，
不包含这里的 DNS 与分流设置。需要原生完整配置时显式选择 `shadowrocket`。
模板继承、下载错误、缓存和日志行为见 [客户端格式适配](client-targets.md)。
`nobase` 不声明基础模板，也不会清空全局模板；实际是否包含 DNS 取决于最终生成结果。

## Clash / Mihomo

两份基础模板使用 Fake-IP，关闭内核 IPv6 解析，并按以下用途区分 DNS：

- `default-nameserver`：使用 IP 地址形式的阿里 DoH，避免先进行明文引导解析。
- `proxy-server-nameserver`：使用加密直连解析代理节点，避免依赖尚未建立的代理。
- `direct-nameserver`：使用加密直连解析主动选择 `DIRECT` 的流量。
- `nameserver`：使用 Cloudflare / Google DoH，明确绑定主代理组。
- `fallback`：保持为空，不添加系统 DNS 或明文 DNS 回退。

引导、代理节点和直连域名的解析允许通过加密连接直接发送给 DNS 服务商。
这不是“所有 DNS 都经代理”的模式；DNS 服务商仍能看到它收到的查询。
用户主动把主代理组切换为 `DIRECT`，也会改变该组承载的 DNS 出口。

共享模板通过现有的模板变量指定主代理组：

```ini
[template]
dns_proxy_group=🌐 国际
```

未设置时默认为 `🌐 墙外`。`main-backup` 已显式设置为自己的主组。

模板中的转换器扩展：

```yaml
x-subconverter:
  dns-guard: true
```

只在订阅生成过程中使用，最终配置中会删除。开启后：

- DNS 上游必须加密，并显式提供 IP 形式的引导解析服务器。
- 默认和后备 DNS 必须绑定存在的代理节点或策略组。
- 检查嵌套策略组、循环引用、缺失的节点和 provider 引用。
- DNS 出口至少要有一个实际代理节点或已声明的 provider。
- 没有匹配节点的策略组使用 `REJECT`，避免自动补上 `DIRECT`。

如果客户端默认选中的地区组没有节点，需要切换到有节点的组；该组不会自动改为直连。
显式配置的 `DIRECT` 选项仍表示用户允许直连。客户端运行时节点连接失败，
不会由转换器动态切换 DNS；切换和重试由客户端执行。
不带该扩展的自定义模板保留原有行为，包括使用网络接口名称指定 DNS 出口的能力。

### 桌面设备

在客户端开启 TUN，并通过客户端支持的覆写/合并机制使用
`base/snippets/mihomo-tun.yaml`。它包含：

```yaml
tun:
  enable: true
  stack: mixed
  auto-route: true
  auto-detect-interface: true
  strict-route: true
  dns-hijack:
    - any:53
    - tcp://any:53
```

不将这段配置强制加入所有订阅，因为 iOS/tvOS 客户端、路由器和桌面客户端
管理 VPN/TUN 的方式不同。客户端的全局 DNS 覆写也可能覆盖订阅设置。
Windows/macOS 发往局域网 DNS 的请求、Android 私人 DNS，以及浏览器或应用自带的
DoH/DoT 需要另行核对；仅劫持 53 端口不能覆盖加密 DNS。

## Shadowrocket

该模板用于独立的 `target=shadowrocket` 原生配置，通过 `shadowrocket_rule_base` 关联。
Surge 使用独立的 `target=surge` 和 `surge_rule_base`，不复用 Shadowrocket 扩展字段。
模板配置了 IP 形式的 DoH、加密备用 DNS，关闭直连流量使用系统 DNS，
并允许直连解析失败后经代理重试。常见硬编码公共 DNS 的 53 端口请求列入劫持列表，
不支持的 UDP 策略设置为 `REJECT`。

需要实际启用 Shadowrocket VPN，并核对客户端中的 DNS 及代理设置。
这份配置不能保证覆盖所有硬编码 DNS、独立 DoH 或其他 VPN 的流量。

## 验证

每次改动基础模板或主代理组名称后，检查实际生成的完整订阅：

1. 存在 `dns` 或 `[General]` 中对应的 DNS 设置，且出口策略组名称正确。
2. Clash 输出没有 `x-subconverter`，没有明文或系统 DNS 回退。
3. 错误的模板引用、缺失的 DNS 组和完全无代理节点的 DNS 组会导致转换失败。
4. 空的地区组使用 `REJECT`，用户显式配置的 `DIRECT` 选项仍可识别。

设备验收还需要清理 DNS 缓存，确认最终生效配置，然后分别在正常连接、
代理不可用、DoH 不可用和启用 IPv6 的网络中抓包检查。
检查物理网络接口上的 UDP/TCP 53、853 和意外的直连 DoH；
按预期允许的加密引导/节点解析需要与访问域名解析区分。
DNS 泄露检测网站只能提供部分证据，不能替代这些故障场景检查。
