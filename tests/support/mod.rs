// Representative upstream rules, including the shared-CDN conflicts. All other
// remote sources are replaced with empty local fixtures to keep this test offline.
pub fn source_fixture(source: &str) -> &'static str {
    match source.rsplit('/').next().unwrap() {
        "rule-set-direct.list" => {
            "DOMAIN-SUFFIX,akamaized.net\nDOMAIN-SUFFIX,bilivideo.com\n\
             DOMAIN,dotsocr.xiaohongshu.com"
        }
        "GameDownload.list" => {
            "DOMAIN,steampipe.akamaized.net\nDOMAIN,epicgames-download1.akamaized.net\n\
             DOMAIN,gog-cdn-lumen.secure2.footprint.net"
        }
        "GameDownloadCN.list" => {
            "DOMAIN,cdn-ali.content.steamchina.com\n\
             DOMAIN,epicgames-download1-1251447533.file.myqcloud.com\n\
             DOMAIN,dl.delivery.mp.microsoft.com\nDOMAIN,tlu.dl.delivery.mp.microsoft.com"
        }
        "Spotify.list" => {
            "DOMAIN,audio4-ak-spotify-com.akamaized.net\nDOMAIN,spotify.com.edgesuite.net\n\
             DOMAIN-SUFFIX,audio-ak-spotify-com.akamaized.net\nDOMAIN-SUFFIX,spotify.com"
        }
        "YouTube.list" => "DOMAIN-SUFFIX,youtube.com\nDOMAIN-SUFFIX,googlevideo.com",
        "BiliBili.list" => "DOMAIN-SUFFIX,bilibili.com\nDOMAIN-SUFFIX,bilivideo.com",
        "Microsoft.list" => {
            "DOMAIN-SUFFIX,edgesuite.net\nDOMAIN-SUFFIX,microsoft.com\n\
             DOMAIN-SUFFIX,officecdn-microsoft-com.akamaized.net\n\
             DOMAIN-SUFFIX,img-prod-cms-rt-microsoft-com.akamaized.net\n\
             DOMAIN-SUFFIX,spoprod-a.akamaihd.net"
        }
        "OneDrive.list" => "DOMAIN-SUFFIX,spoprod-a.akamaihd.net\nDOMAIN-SUFFIX,onedrive.com",
        "iCloudPrivateRelay.list" => "DOMAIN,mask.icloud.com",
        "Apple.list" => {
            "DOMAIN-SUFFIX,apple.com\nDOMAIN-SUFFIX,cdn-apple.com\n\
             DOMAIN,apple-events.akamaized.net"
        }
        "Gog.list" => "DOMAIN-SUFFIX,gog.com",
        "Google.list" => "DOMAIN-SUFFIX,google.com\nDOMAIN-KEYWORD,google",
        "ProxyGFWlist.list" => {
            "DOMAIN-SUFFIX,akamaihd.net\nDOMAIN-SUFFIX,akamaized.net\nDOMAIN-SUFFIX,reddit.com"
        }
        "Nvidia.list" => "DOMAIN-SUFFIX,nvidia.cn",
        "China.list" => {
            "DOMAIN,download.microsoft.com\nDOMAIN,download.jetbrains.com\n\
             DOMAIN-SUFFIX,cn\nDOMAIN-SUFFIX,larksuite.com\n\
             DOMAIN-SUFFIX,ip138.com\nDOMAIN-SUFFIX,bilibili.tv\n\
             DOMAIN-SUFFIX,steamcommunity-a.akamaihd.net"
        }
        "LanZouYun.list" => "DOMAIN-SUFFIX,ilanzou.com",
        "Telegram.list" => {
            "DOMAIN-SUFFIX,t.me\nIP-CIDR,91.108.0.0/16,no-resolve\n\
             IP-CIDR6,2001:67c:4e8::/48,no-resolve"
        }
        "Telegram.yaml" => "payload:\n  - DOMAIN-SUFFIX,t.me\n  - IP-CIDR,91.108.56.0/22\n",
        _ => "# No sample rules from this source\n",
    }
}
