source_role_tags=primary,backup
node_drop_pool=excluded
node_pool=excluded`!!ORIGINAL=(?i).*(到期时间|剩余流量|重要提示|官网|资源服).*
node_pool=individual`!!SOURCE_KIND=^node$
node_pool=media`!!ORIGINAL=(?i).*(仅限.*emby|emby.*仅限|only.*emby|emby.*only).*
node_pool=backup`!!SOURCE_TAG=^backup$
node_pool=backup`!!SOURCE_TAG=^primary$`!!NUMBER_GT=2:.*?(\d+(?:\.\d+)?)x.*
node_pool=primary`!!SOURCE_TAG=^primary$

; Prefer every explicit region name over all flag-only matches.
node_region=hk`!!ORIGINAL=(?i).*(香港|hong kong).*
node_region=tw`!!ORIGINAL=(?i).*(台湾|台灣|taiwan).*
node_region=jp`!!ORIGINAL=(?i).*(日本|japan).*
node_region=sg`!!ORIGINAL=(?i).*(新加坡|singapore).*
node_region=id`!!ORIGINAL=(?i).*(印度尼西亚|印度尼西亞|印尼|indonesia).*
node_region=in`!!ORIGINAL=(?i).*(印度|india).*
node_region=ph`!!ORIGINAL=(?i).*(菲律宾|菲律賓|philippines).*
node_region=my`!!ORIGINAL=(?i).*(马来西亚|馬來西亞|马来|malaysia).*
node_region=th`!!ORIGINAL=(?i).*(泰国|泰國|thailand).*
node_region=vn`!!ORIGINAL=(?i).*(越南|vietnam).*
node_region=kr`!!ORIGINAL=(?i).*(韩国|韓國|korea).*
node_region=us`!!ORIGINAL=(?i).*(美国|美國|united states|usa).*
node_region=hk`!!ORIGINAL=.*🇭🇰.*
node_region=tw`!!ORIGINAL=.*🇹🇼.*
node_region=jp`!!ORIGINAL=.*🇯🇵.*
node_region=sg`!!ORIGINAL=.*🇸🇬.*
node_region=id`!!ORIGINAL=.*🇮🇩.*
node_region=in`!!ORIGINAL=.*🇮🇳.*
node_region=ph`!!ORIGINAL=.*🇵🇭.*
node_region=my`!!ORIGINAL=.*🇲🇾.*
node_region=th`!!ORIGINAL=.*🇹🇭.*
node_region=vn`!!ORIGINAL=.*🇻🇳.*
node_region=kr`!!ORIGINAL=.*🇰🇷.*
node_region=us`!!ORIGINAL=.*(🇺🇸|🇺🇲).*
