<p align="center">
  <img src="apps/control-plane/public/brand-icon.svg" alt="MySub" width="72" height="72" />
</p>

# MySub

[English](README.md) · 简体中文

MySub 是一个自托管的代理订阅管理平台。你可以集中管理远程订阅和单节点，为不同设备设置分流策略，通过固定地址下发节点列表或完整配置。

比如，手机和平板可以使用两份订阅和一个私有节点，家人只使用其中的两份订阅。以后服务商更换订阅地址，在 MySub 里更新一次就行，所有设备都能沿用原来的链接。

[部署到 Cloudflare](docs/deployment.md) · [创建第一份订阅](#创建第一份订阅) · [独立运行转换器](docs/conversion.md#standalone-converter)

![演示后台中个人、家庭、电视和办公设备使用的 Profile 及各自的订阅链接](docs/images/profiles.zh-CN.png)

## 管理订阅

- **按需共享节点**。每个 Profile 单独选择来源、配置和输出选项，分别设置节点筛选、重命名和排序规则。`primary`、`backup` 等标签可选，用于给已选节点分组。
- **保留设备上的订阅地址**。为每台设备创建一个 Alias，多个 Alias 可以共用同一个 Profile。想单独调整某台设备时，把它的 Alias 指向另一个 Profile 即可。
- **适配不同客户端**。可以指定输出格式，也可以用 `auto` 根据 User-Agent 识别客户端。上游提供用量和到期信息时，还能指定汇总哪些订阅的数据。
- **核对下发结果**。用最近拉取记录中的 User-Agent 或自定义值预览 Profile，检查目标格式、筛选后的节点数和策略组成员。在 Pull Logs 中查看每次请求的实际结果、缓存命中情况和错误原因。
- **应对上游短暂故障**。来源数据和生成结果分别缓存。你可以单独刷新某个订阅。上游暂时不可用时，MySub 可以复用仍有效的快照，或在其余来源满足转换条件时下发部分结果。

### 查看「日常使用」在 Mihomo 下的预览示例

示例使用两份订阅和一个私有节点。在预览中展开策略组，就能看到具体的节点名单。

![预览识别出 Mihomo，显示各来源的节点数以及 Main Auto 和 Backup Auto 的成员](docs/images/preview.zh-CN.png)

### 在 Pull Logs 中查看一次订阅更新

示例中，浏览器访问 `demo-phone` 时，自动模式无法识别它的 User-Agent，返回 HTTP 400。Mihomo 请求同一地址则返回 HTTP 200。展开 **Details** 可以看到，这次请求复用了两份订阅的缓存，加上私有节点，重新生成了完整配置。

![Pull Logs 展示两款客户端和浏览器的请求，展开的 Mihomo 记录列出来源状态与缓存命中情况](docs/images/pull-logs.zh-CN.png)

## 配置与客户端

只想手动选节点，可以从 **Lite** 开始。**Personal** 提供按服务和地区分流的策略，**Shared** 则精简了分组。[内置配置目录](docs/profiles/README.md)还提供办公和媒体设备等场景的配置。你也可以使用自己的[外部 Config](docs/configs.md)。

完整配置可以包含分流规则、DNS 设置和健康检查。以 Shadowrocket 为例，同一个 Auto 地址可用于导入配置（Configuration）和订阅节点（Subscribe）。Quantumult X 原生配置支持单独更新节点和规则资源，还可以按 Alias 保留已有的 MITM 证书。各格式的差异见[客户端适配说明](docs/client-targets.md)。

## 部署

- **订阅管理平台**。按 [Cloudflare 部署手册](docs/deployment.md)配置后台、存储和订阅入口。推送到 `main` 后，GitHub Actions 会自动测试、构建并部署两个 Worker。
- **独立转换器**。在本地运行 [Rust 转换器](docs/conversion.md#standalone-converter)，可以启动 HTTP 服务，也可以执行单次转换并将结果写入文件。

## 创建第一份订阅

部署管理端后，可以先为 Mihomo 生成一份完整配置。

1. 在 **Sources** 添加一个订阅地址或单节点。
2. 在 **Configs** 新建名为 `Lite` 的配置，将 **Ref** 设为 `embedded://base/config/lite.ini`。
3. 在 **Profiles** 选择刚才的来源和 `Lite`，将 **Target** 设为 `clash`。需要用量和到期信息时，在 **Sub Info Sources** 中勾选对应的订阅。
4. 在 **Aliases** 创建指向该 Profile 的 Alias。把地址复制到 Mihomo 并刷新订阅。请像保管密码一样保管这个地址。
5. 在 **Pull Logs** 点击 **Search**，展开这次请求的 **Details**，核对实际下发的格式。

想试用自动识别，可以先打开 Profile 的 **Preview**，选择 `auto`，填入 `mihomo/1.19.34` 或选择最近使用过的 User-Agent。点击 **Run preview** 核对结果后，再编辑 Profile，将目标保存为 `auto`。自动模式下，无法识别的 User-Agent 会收到 HTTP 400。

## 延伸阅读

- [转换器](docs/conversion.md) · [配置格式与资源](docs/configs.md)
- [分流与健康检查](docs/routing.md) · [DNS 行为](docs/dns.md)
- [缓存、拉取日志与 Quantumult X 证书](docs/delivery.md)

## 致谢与许可

MySub 源自 Subconverter 的 Rust 实现 `subconverter-rs`，现已独立维护。感谢两个项目的贡献者。

[GPL-3.0-or-later](LICENSE)
