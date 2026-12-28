<p align="center">
  <img src="apps/control-plane/public/brand-icon.svg" alt="MySub" width="72" height="72" />
</p>

# MySub

[English](#english) · [简体中文](#简体中文)

## English

MySub is a self-hosted subscription conversion and delivery system based on
`subconverter-rs`. It combines subscription sources and generates node lists or
complete client configurations. Run the converter locally, or deploy the
Cloudflare control plane for managed subscription URLs, response caching, and
pull logs.

### Capabilities

- Aggregate subscription sources and filter, rename, or select nodes.
- Generate node-only output or full client configurations with routing rules,
  policy groups, and client base settings.
- Select an output target explicitly or use `auto` to detect supported clients.
- Use custom external Configs or optional built-in routing profiles.
- Keep conversion stateless in the Rust core while the control plane manages
  profiles, aliases, caching, and delivery logs.

Output support depends on source protocols, target exporters, the selected
Config, and client capabilities. See [client targets](docs/client-targets.md).

### Built-in configurations

The included profiles work with your own subscription sources. Lite provides a
single manual node selector; other profiles cover general routing, office use,
and media-device scenarios. Depending on profile and target, output can include
DNS settings, automatic node selection and health checks, or native client
resources refreshed by the device.

Profiles cover Mihomo/Clash (including Shadowrocket's Clash-compatible importer),
Surge, Loon, Surfboard, and Quantumult X with target-specific differences. See the
[configuration catalog](docs/profiles/README.md) for current entries and
compatibility notes.

### Deploy

Use the [Deploy Cloudflare workflow](.github/workflows/deploy-cloudflare.yml).
For V2, follow the [two-Worker maintenance and migration runbook](docs/release-v2.md):

1. Fork the repository and provision the Cloudflare resources referenced by the
   [control-plane settings](apps/control-plane/wrangler.jsonc) and
   [converter settings](workers/converter/wrangler.toml). Update bindings for
   your account.
2. Protect the admin UI and `/api/admin/*` with Cloudflare Access while keeping
   public subscription URLs available to clients.
3. Add the workflow secrets to the GitHub `production` environment. During
   release, gate ingress and admin writes, back up production KV, deploy the
   converter phase, perform the offline migration, then deploy the control-plane
   phase and verify real Alias deliveries before reopening access.

The workflow prepares and checks both builds once, then deploys the recorded
artifact in separate phases. The native converter can also run as a local HTTP
service or perform a one-off conversion; see
[standalone converter](docs/conversion.md#standalone-converter).

### Quick use

In the control plane, create a **Source** for each upstream subscription. Add a
**Config** with an embedded or HTTP(S) reference, combine the sources and Config
in a **Profile**, then bind an **Alias** to that Profile. Import the Alias URL
into the client. Choose `auto` for User-Agent detection or set a fixed target;
unknown Auto clients receive HTTP 400.

For example, set a Config's Ref to `embedded://base/config/lite.ini`, select it
and a source in a Profile, and choose the `clash` target. Import the Alias URL in
Mihomo to receive a complete configuration with a manual node selector. A node
subscription contains nodes only; a full configuration also applies routing
and client settings. With `auto`, a Shadowrocket User-Agent receives the same
Clash YAML for configuration import and its node-only Subscribe operation.

Pull Logs show downloads, delivered formats, and errors. For Quantumult X full
configurations, an Alias can preserve an existing MITM certificate; see
[delivery details](docs/delivery.md#quantumult-x-mitm-settings).

### Technical references

- [Converter design and examples](docs/conversion.md)
- [Configuration format and resources](docs/configs.md)
- [Configuration catalog](docs/profiles/README.md)
- [Client targets](docs/client-targets.md)
- [Subscription delivery](docs/delivery.md)
- [Routing](docs/routing.md) and [DNS](docs/dns.md)

## 简体中文

MySub 是基于 `subconverter-rs` 的自托管订阅转换与交付系统。它可以汇总多个订阅来源，按客户端生成节点列表或完整配置。你可以在本地运行转换器；也可以部署 Cloudflare 管理端，使用统一订阅地址、响应缓存和拉取日志。

### 系统能力

- 汇总多个订阅来源，并按需筛选、重命名或选择节点。
- 输出纯节点订阅，或包含分流规则、策略组和客户端底板的完整配置。
- 手动指定输出客户端，也可通过 `auto` 根据客户端请求识别目标。
- 使用自己的外部 Config；内置路由配置是可选项，不是转换系统的前提。
- Rust 转换核心保持无状态；管理端负责 Profile、Alias、缓存与交付记录。

实际输出取决于订阅协议、目标转换器、所选 Config 和客户端自身能力，详见[客户端目标说明](docs/client-targets.md)。

### 内置配置

内置配置配合你自己的节点订阅使用。Lite 提供单一手动选节点分组；其他配置覆盖日常分流、办公和媒体设备等场景。根据配置与客户端的不同，生成结果还可以包含 DNS 设置、自动选点与健康检查，或交由客户端自行更新的原生资源。

目前配置覆盖 Mihomo/Clash、Shadowrocket、Surge、Loon、Surfboard 和 Quantumult X 等客户端，但各配置支持的目标和功能并不完全相同。当前配置入口及适配说明见[配置目录](docs/profiles/README.md)。

### 部署

使用 [Deploy Cloudflare 工作流](.github/workflows/deploy-cloudflare.yml)，按 [V2 双 Worker 维护与迁移手册](docs/release-v2.md)发布。

1. Fork 仓库，并创建[管理端设置](apps/control-plane/wrangler.jsonc)和[转换器设置](workers/converter/wrangler.toml)中引用的 Cloudflare 资源，将绑定改为自己的账户。
2. 使用 Cloudflare Access 保护管理界面和 `/api/admin/*`；客户端使用的公开订阅地址保持可访问。
3. 在 GitHub `production` 环境中配置工作流所需密钥。先手动运行 `prepare`，构建两端并记录产物运行 ID。进入维护窗口后暂停订阅入口与管理写入，备份 KV，然后用该产物运行 `converter`。完成 KV 离线迁移和核验后，用同一产物运行 `control-plane`。验证 Alias 交付后恢复服务。

也可以在本地运行原生转换器 HTTP 服务或执行单次转换，参见[独立转换器说明](docs/conversion.md#standalone-converter)。

### 快速使用

在管理端为上游订阅创建 **Source**；添加 **Config** 并填写内置或 HTTP(S) 配置引用；在 **Profile** 中组合来源与配置；最后创建指向该 Profile 的 **Alias**，把 Alias 地址导入客户端。可以选择固定目标，也可以选择 `auto` 按 User-Agent 识别；无法识别的 Auto 客户端会收到 HTTP 400。

例如，将 Config 的 Ref 设为 `embedded://base/config/lite.ini`，在 Profile 中选它和一个订阅来源，再将目标设为 `clash`。把 Alias 地址导入 Mihomo，即可获得带手动选点分组的完整配置。纯节点订阅只包含节点；完整配置还会应用分流和客户端设置。目标为 `auto` 时，Shadowrocket User-Agent 会收到标准 Clash YAML，同一个 Alias 可用于 Shadowrocket 导入完整配置和单独订阅节点。

**Pull Logs** 可查看客户端拉取、实际交付格式和错误。Quantumult X 完整配置可通过 Alias 保留已有 MITM 证书，详见[交付说明](docs/delivery.md#quantumult-x-mitm-settings)。

### 技术文档

- [转换器设计与示例](docs/conversion.md)
- [配置格式与资源](docs/configs.md)
- [配置目录](docs/profiles/README.md)
- [客户端目标](docs/client-targets.md)
- [订阅交付](docs/delivery.md)
- [分流规则](docs/routing.md)与 [DNS](docs/dns.md)

## License

[GPL-3.0-or-later](LICENSE).
