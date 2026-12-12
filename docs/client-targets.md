# Target 选择与客户端输出

同一 alias 使用同一个 Profile、Config 和节点来源。Profile 只保存一个 `target`，
界面统一显示 **Target**；新建默认 `auto`，也可以选择具体输出格式。
自动选择规则对照固定的 C++ 上游实现，原生 Shadowrocket 是本项目保留的独立扩展。

## Target 的来源与校验

转换核心 `src/models/subconverter_target.rs` 定义实际支持的输出格式。
Worker 的 `GET /targets` 返回 `auto` 加上这些格式，管理接口 `/api/admin/targets`
将其提供给面板。Profile 下拉与保存校验都使用这份列表，Config 选择不改变 Target 选项。

Config 只保存名称、启用状态和外部配置引用，不检查、记录或展示支持格式。
Profile 保存时检查 Target 是否属于转换核心的列表、Config 与来源是否存在，
不会要求外部 Config 为该 Target 单独声明模板。转换器不可用时无法加载 Target 列表
或完成 Profile 保存校验；Config 的保存与读取不依赖转换器。

## 上游 Auto 语义

```text
GET /sub?target=auto&url=...
GET /sub?target=clash&url=...&config=...
GET /sub?target=shadowrocket&url=...&config=...
```

`auto` 根据原始客户端下载 UA 选择实际格式；空 UA 或没有自动映射时返回
400 `Invalid target!`。显式 Target 固定使用该格式，不被 UA 覆盖。
每个 Profile 使用所选 Config，根据 Target 设置决定输出格式。

唯一的客户端识别注册表在 `src/utils/useragent.rs`，按上游顺序、区分大小写匹配
字面前缀，没有词边界要求。以下表格保留上游 UA 前缀的原始大小写：

| UA 前缀或条件 | Auto Target / 字段 |
| --- | --- |
| `ClashForAndroid`，版本 ≥ 2.0 | `clash`，`new_name=true` |
| `ClashForAndroid`，版本后带大写 `R` | `clashr`，`new_name=false` |
| 其他 `ClashForAndroid` | `clash`，`new_name=false` |
| `ClashforWindows`，版本 ≥ 0.11 | `clash`，`new_name=true` |
| 其他 `ClashforWindows` | `clash`，`new_name=false` |
| `clash-verge`、`ClashX Pro`、`ClashX` ≥ 0.13、其他 `Clash` 前缀 | `clash`，`new_name=true` |
| `Kitsunebi`、`Qv2ray`、`V2rayU`、`V2RayX` | `v2ray` |
| `Loon`、`Surfboard` | `loon`、`surfboard` |
| `Pharos`、`Potatso`、`Shadowrocket` | `mixed` |
| `Quantumult%20X` | `quanx` |
| 其他 `Quantumult` 前缀 | `quan` |
| `Surge`，含 `x86` 且版本 ≥ 906 / ≥ 368 | `surge`，版本 4 / 3 |
| 其他 `Surge`，版本 ≥ 1419 / ≥ 900 | `surge`，版本 4 / 3 |
| 其余 `Surge` | `surge`，版本 2 |
| `Trojan-Qt5` | `trojan` |

版本以数字分段比较，`2` 小于 `2.0`。匹配顺序有意义，例如版本 ≥ 2.0 的
Android UA 即使带 `R` 也先命中第一条。`ClashForWindows`、`ClashX/0.12`
仍可命中较后的通用 `Clash`。`Quantumult X` 只命中 `Quantumult`，
上游的 X 专用前缀是字面的 `Quantumult%20X`。

Auto 的 UA 决定优先于请求中的 `ver` 与 `new_name`。UA 没定义 `new_name` 时，
该请求选项也被清空，使用全局默认值；不能用它扩展或覆盖 Auto 映射。
显式 `surge` 使用指定 `ver`，未指定默认 3。模板中的 `request.target`
是实际格式，`request.ver` 是有效版本（未指定时默认 3）。

同一注册表可以识别 Mihomo、FlClash、sing-box、Stash、Hiddify、浏览器等日志身份，
但不扩展上游自动映射。这些原始前缀不会自动变为 Clash 或 sing-box；
需要使用具体 Target，或使用已经命中上述规则的客户端 UA。

## Config 与模板继承

完整配置首先使用全局同格式基础模板。外部 Config 声明的对应 `*_rule_base`
是 HTTP(S) 链接、有效的内嵌资源，或 `base_path` 范围内存在的本地文件时，
覆盖该格式的全局模板；未声明、资源不存在或本地路径越界时保留全局值。
本地文件不适用于 Worker，部署配置应使用 `embedded://base/...` 或 HTTP(S)。

外部 Config 加载失败时沿用全局配置，遵循上游处理。已选中的链接下载失败、
模板渲染失败等仍由实际转换报告，不更换 Target。全局也没有基础模板时允许生成
仅含节点、组和规则的结果；这不代表客户端已经获得 DNS 配置。
现有 Clash DNS 保护仍在实际 Clash 导出时执行。

`ss`、`ssd`、`ssr`、`sssub`、`v2ray`、`trojan`、`mixed` 是简单订阅，
不生成策略组、不下载分流规则，也不加载完整配置模板。`sssub` 仍可使用其 JSON
基础字段。外部配置的节点重命名、emoji、include/exclude 等继续有效。
提供外部 Config 时由它或全局提供组和规则，不再叠加请求中的 `groups` / `ruleset`。
`list=true` 为节点列表模式，不加载完整模板或分流规则。

`nobase.ini` 仅表示该外部配置不声明基础模板，仍遵循全局继承。
它不需要额外标志，也不能用来清空全局基础模板。

## 控制面、缓存和日志

控制面每次请求先通过 Service Binding 调用 `GET /target/resolve?target=...`，
传递原始 UA 和可选版本/字段参数。该轻量接口不读取 KV，不下载 Config、节点或规则，
与 `/sub` 使用同一个 Rust 解析函数。控制面使用实际格式和有效参数查询缓存、
调用 `/sub`，保持 Profile 的 Target 设置；客户端识别统一在 Rust 中完成。
节点来源的请求 UA 单独传递，不能影响客户端识别。

缓存键为 `cache:sub:<alias>:<target>`，按 alias 和实际 Target 隔离；签名包含有效 Surge
版本、Clash 字段模式、Profile Target、Config、来源、转换选项和来源请求 UA。
原有仅按 alias 保存的缓存不复用。fresh/stale 生命周期保留，后台刷新失败不写入错误响应。
响应使用 `Vary: User-Agent`、`Cache-Control: private, no-store`。

Pull Logs 记录请求时的 description、Profile 与 Config 名称，并保存：

- `requestedTarget`：Profile 中的设置，可能为 `auto`。
- `target`：实际选中或尝试输出的格式，Auto Shadowrocket 记录 `mixed`。
- `targetSource`：`user-agent` 或 `fixed`。
- `clientName`、`clientVersion`：Rust 提供的身份快照。

未知 Auto 请求记录 400，实际 Target 和来源为空；转换失败仍保留已选 Target。
缓存命中也写本次快照。旧记录缺失字段显示未记录，
不会重算历史 UA 或用当前名称伪造快照。

## 独立 Shadowrocket 输出

Auto `Shadowrocket` → `mixed` 与上游一致，是节点 URI 订阅，不下发 DNS、策略组、
分流规则。需要完整原生配置时显式选择 `shadowrocket`，使用独立的
`shadowrocket_rule_base`；它与 `surge` / `surge_rule_base` 分开。
内嵌全局偏好为原生 Shadowrocket 提供 `beginner-shadowrocket.conf` 默认模板。
`mixed` 映射不能证明客户端不支持完整配置，也不代表上游已经实现原生导出。

原生节点序列化位于 `formats/shadowrocket.rs`，Surge 位于 `formats/surge.rs`。
公共 INI 结构与组处理复用 `ini_common.rs`；规则通过 `IniDialect` 明确区分，
Shadowrocket 使用内联规则，不依赖 Surge 远程规则参数或负数版本标记。

原生导出目前覆盖 SS、VMess TCP/WebSocket、普通 VLESS TCP/WebSocket、Trojan TCP、
HTTP(S)、SOCKS5、Snell、基础 WireGuard、Hysteria2。尚未适配的 Reality/Flow、
SSR、AnyTLS、传输和高级字段返回包含节点身份的错误。原生完整配置应通过
Shadowrocket 的配置导入入口验收，确认设备 VPN、DNS、策略组和规则实际生效，
参见 [DNS 配置与客户端接管](dns.md)。

节点来源 UA 覆盖顺序仍为 `SUB_SOURCE_UA_TARGET_<实际 TARGET>`、
`SUB_SOURCE_UA_DEFAULT`、转换核心默认值。原生 Shadowrocket 和 mixed 的默认来源 UA
都是 `clash.meta`，使用的覆盖键分别是 `..._SHADOWROCKET` 和 `..._MIXED`。

## 部署

已有 Profile 保持原 Target，新建 Profile 默认 `auto`。读取 Profile 和 Config
不会修改持久化数据。历史日志不改写，原有缓存等待自然过期。

先部署 converter，再部署 control-plane；新控制面依赖 `/targets` 和
`/target/resolve`。GitHub Actions 按此顺序部署。

## 固定参考

本次对照的上游版本固定于提交，不将其称为最新版本：

- [C++ UAMatchList、Auto 与外部配置继承](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/src/handler/interfaces.cpp)。
- [C++ 格式导出](https://github.com/tindy2013/subconverter/blob/a0d4eab28cb8b6c782d4ce5c3a918de4829b4a72/src/generator/config/subexport.cpp)。
- [Rust 原入口](https://github.com/lonelam/subconverter-rs/blob/09160e690d96de90556bc9f599b9896f06b99e9c/src/api/sub.rs)。
- [Shadowrocket 原生字段参考](https://github.com/LOWERTOP/Shadowrocket/blob/57ef0b35d008f3560dc288f7766b7c2c3e7a5d2f/lazy.conf)。
- [上游原生 Shadowrocket 导出请求 #486](https://github.com/tindy2013/subconverter/issues/486)。
