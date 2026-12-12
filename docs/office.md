# 轻量办公配置

`base/config/office-clash.ini` 从 beginner 派生，采用代理白名单：
只有 `base/rules/clash/office_proxy.list` 中明确列出的域名进入 `节点选择`，
最后一条规则为 `MATCH,DIRECT`。未列出的服务统一直连，直连失败也不自动改走代理。

## 服务范围

| 服务 | 代理范围 |
| --- | --- |
| TikTok / TikTok Shop | 运营页面、接口、必要图片和视频资源、已列出的店铺依赖 |
| Google | 搜索、Gmail、翻译，以及必要登录、验证码和静态资源 |
| ChatGPT | 网页/应用服务，以及必要认证、静态资源和附件资源 |
| 其他连接 | 直连，包括 OneDrive、SharePoint、Google Drive/Docs/Sheets、YouTube、其他 AI 服务、下载和系统更新 |

Google 搜索入口列出 `google.com`、`www.google.com` 及日本、香港、台湾的根域名和
`www` 域名；其他地区入口没有自动纳入。搜索结果指向的外部网站按自己的域名匹配，
不会因为从 Google 点击就自动进入代理。

没有整体代理 `google.com`、`googleapis.com`、`googleusercontent.com`、`gstatic.com`、
`openai.com`、`byteoversea.com`、`ibytedtos.com` 或公共 CDN 根域名。
Google Analytics、Ads、YouTube、Drive 和 Microsoft 等通用规则集均未导入。
Gmail 的外部图片、头像或其他未列出的资源仍然直连。

这是按域名分流的配置，不能识别同一域名上的具体用途或流量大小。
例如 `www.google.com` 上不同路径的请求会使用同一出口，允许的共享登录/静态资源主机
也可能被其他服务复用。TikTok 视频、Gmail 附件和 ChatGPT 附件仍会消耗代理流量。
它不提供流量配额、视频限速或“只允许办公操作”的内容识别。

## 节点与 DNS

只有一个手动 `节点选择` 组，直接列出订阅中的节点，不配置自动测速、负载均衡或故障转移组。
没有定时健康检查配置；客户端手动测速仍由客户端控制。

复用 `base/base/beginner-clash.yaml`：Fake-IP、加密 DNS、代理节点/直连域名使用直连
DoH，默认 DNS 上游绑定 `节点选择`，不添加明文或系统 DNS 回退。
显式 `target=shadowrocket` 输出使用 `base/base/beginner-shadowrocket.conf`，保留同一份代理白名单、
单一手动分组和最终直连规则；DNS 使用该客户端模板的加密上游与接管设置。
DNS 的基础保护、客户端 VPN/TUN 接管和限制见 [dns.md](dns.md)。
域名规则的 `DIRECT` 兜底不表示所有 DNS 查询都直连。

## 面板使用

1. 重新构建并部署 converter，使新增配置与规则列表成为内嵌资源。
2. 在 **Configs** 新增并启用一项配置，名称可填“轻量办公”，Ref 填：
   `embedded://base/config/office-clash.ini`。
3. 在 **Profiles** 选择该配置和需要的订阅源，从转换核心提供的列表选择 **Target**。
   `auto` 按上游 UA 规则选择输出，未知 UA 返回 400，具体 Target 则固定输出。
   Auto 下命中 Clash 前缀的请求收到 YAML，Shadowrocket 收到 mixed 节点订阅，
   后者不包含办公分流和 DNS。需要 Shadowrocket 的完整办公配置时选择显式
   `shadowrocket` 并在客户端配置入口导入。规则和错误行为见 [client-targets.md](client-targets.md)。
4. 使用兼容模板 DNS 字段的 Mihomo 客户端或 Shadowrocket，以规则模式运行并选择实际可用的节点。
   全局代理模式会绕过这份配置的分流原则。

配置与白名单均来自内嵌资源，转换时不依赖远程规则列表。
修改白名单后也需要重新构建并部署 converter，客户端再更新订阅。

## 维护与验证

遇到必要功能不可用时，在客户端连接记录中核对实际请求的主机和命中规则。
确认属于上述服务的必要依赖后，优先添加 `DOMAIN,完整主机名`；
只有服务专属域名才考虑 `DOMAIN-SUFFIX`。不因为单个资源失败就放开整个云厂商、
Google、字节跳动或公共 CDN 的域名。

`cargo test --test office_routing` 从实际内嵌配置生成完整 Clash YAML，检查白名单服务、
共享域名边界、下载域名直连、伪装域名、默认直连、单一手动分组及 DNS 出口。
DNS 回归测试同时覆盖该配置。这些检查验证规则和导出结果，
不代表已用真实节点验证服务可用性，也不能保证上游新增的依赖已被包含。

`cargo test --test client_targets` 通过实际 API 验证 Auto Shadowrocket 节点订阅、
原生 Shadowrocket 完整导出、Clash 字段与 Surge 版本优先级、全局模板继承与外部覆盖，
以及仅节点列表模式不加载完整模板或规则。
