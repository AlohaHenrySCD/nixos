{
  config,
  lib,
  pkgs,
  ...
}:
let
  dataDirectory =
    if pkgs.stdenv.hostPlatform.isDarwin then
      "${config.home.homeDirectory}/Library/Application Support"
    else
      config.xdg.dataHome;
  clashVergeDir = "${dataDirectory}/io.github.clash-verge-rev.clash-verge-rev";
  profileDirectory = "${clashVergeDir}/profiles";
  target = "${profileDirectory}/mqb9QlfTenXO.yaml";
  cnProxyDir = "${config.home.homeDirectory}/.config/cn-proxy";
  # Mihomo SAFE_PATHS 仅允许读取 Clash Verge 数据目录内的 file provider。
  providerPath = "${clashVergeDir}/proxy_providers/beijing-home.yaml";
  clashHkmoRendered = pkgs.writeText "clash-hkmo.yaml" (
    builtins.replaceStrings [ "@cnProxyProvider@" ] [ providerPath ] (
      builtins.readFile ../../clash-hkmo.yaml
    )
  );
  p = config.sops.placeholder;
in
{
  home.activation.clashHkmoRules = lib.hm.dag.entryAfter [ "linkGeneration" ] ''
    if [ -f ${lib.escapeShellArg target} ]; then
      if [ ! -e ${lib.escapeShellArg "${target}.before-hkmo"} ]; then
        run ${pkgs.coreutils}/bin/cp -p ${lib.escapeShellArg target} ${lib.escapeShellArg "${target}.before-hkmo"}
      fi
      run ${pkgs.coreutils}/bin/install -m 644 ${clashHkmoRendered} ${lib.escapeShellArg target}
    fi
  '';

  sops.secrets = lib.genAttrs [
    "cn_proxy/host"
    "cn_proxy/port"
    "cn_proxy/sni"
    "cn_proxy/uuid"
    "cn_proxy/reality_public_key"
    "cn_proxy/reality_short_id"
    "cn_proxy/hy2_password"
    "cn_proxy/hy2_cert_sha256"
  ] (_: { });

  # 通过 sops.templates 渲染，避免在 activation 阶段依赖解密顺序；
  # 桌面端复用同一份 clash-hkmo.yaml（经 file provider 引入回家节点），Hysteria2 绑定证书 SHA256 指纹防 MITM。
  sops.templates."cn-proxy-provider.yaml" = {
    path = providerPath;
    mode = "0600";
    content = ''
      proxies:
        - name: "北京家宽-Hysteria2"
          type: hysteria2
          server: ${p."cn_proxy/host"}
          port: ${p."cn_proxy/port"}
          password: "${p."cn_proxy/hy2_password"}"
          sni: ${p."cn_proxy/host"}
          skip-cert-verify: false
          fingerprint: "${p."cn_proxy/hy2_cert_sha256"}"
          alpn:
            - h3
          up: "50 Mbps"
          down: "100 Mbps"

        - name: "北京家宽-Reality"
          type: vless
          server: ${p."cn_proxy/host"}
          port: ${p."cn_proxy/port"}
          uuid: ${p."cn_proxy/uuid"}
          network: tcp
          tls: true
          udp: true
          flow: xtls-rprx-vision
          servername: ${p."cn_proxy/sni"}
          reality-opts:
            public-key: ${p."cn_proxy/reality_public_key"}
            short-id: ${p."cn_proxy/reality_short_id"}
          client-fingerprint: chrome
    '';
  };

  sops.templates."shadowrocket.uris" = {
    path = "${cnProxyDir}/shadowrocket.uris";
    mode = "0600";
    content = ''
      vless://${p."cn_proxy/uuid"}@${p."cn_proxy/host"}:${p."cn_proxy/port"}?encryption=none&flow=xtls-rprx-vision&security=reality&sni=${p."cn_proxy/sni"}&fp=chrome&pbk=${p."cn_proxy/reality_public_key"}&sid=${p."cn_proxy/reality_short_id"}&type=tcp#%E5%8C%97%E4%BA%AC%E5%AE%B6%E5%AE%BD-Reality
      hysteria2://${p."cn_proxy/hy2_password"}@${p."cn_proxy/host"}:${p."cn_proxy/port"}?sni=${p."cn_proxy/host"}&insecure=1&pinSHA256=${p."cn_proxy/hy2_cert_sha256"}#%E5%8C%97%E4%BA%AC%E5%AE%B6%E5%AE%BD-Hysteria2
    '';
  };

  # Shadowrocket 不原生支持 GEOSITE，改用等效的在线 RULE-SET + 内置 GEOIP；不含任何凭据。
  # 先导入订阅节点和同目录 shadowrocket.uris 中的两个北京家宽节点，再启用本配置。
  home.file.".config/cn-proxy/shadowrocket.conf".text = ''
    # Shadowrocket 总分流配置（等效桌面 clash-hkmo.yaml，含国内组可选 DIRECT / 北京家宽 / 港澳台）

    [General]
    ipv6 = false
    bypass-system = true
    skip-proxy = 192.168.0.0/16, 10.0.0.0/8, 172.16.0.0/12, 100.64.0.0/10, localhost, *.local, *.lan, *.ts.net, *.umac.mo, *.um.edu.mo
    bypass-tun = 10.0.0.0/8, 100.64.0.0/10, 127.0.0.0/8, 169.254.0.0/16, 172.16.0.0/12, 192.168.0.0/16, fd7a:115c:a1e0::/48, 198.41.192.0/24, 198.41.200.0/24
    dns-server = https://223.5.5.5/dns-query, https://doh.pub/dns-query
    fallback-dns-server = https://1.1.1.1/dns-query, https://8.8.8.8/dns-query

    [Host]
    *.ts.net = server:100.100.100.100

    [Proxy Group]
    代理 = select, AI, 自动选择, DIRECT, 常规节点
    常规节点 = select, policy-regex-filter=^(?!.*(北京家宽|IPV6|剩余|到期|重置|官网|教程|⚠️)).+$
    自动选择 = url-test, url=https://www.gstatic.com/generate_204, interval=300, tolerance=50, timeout=5, policy-regex-filter=^(?!.*(北京家宽|IPV6|剩余|到期|重置|官网|教程|⚠️|日本|Japan|🇯🇵|\bJP\b)).+$
    AI = select, AI 自动选择, AI 节点
    AI 节点 = select, policy-regex-filter=(?i)^(?!.*(北京家宽|IPV6|剩余|到期|重置|官网|教程|⚠️)).*(新加坡|日本|美国|台湾|韓国|韩国|英国|Singapore|Japan|United States|Taiwan|Korea|United Kingdom|🇸🇬|🇯🇵|🇺🇸|🇹🇼|🇰🇷|🇬🇧)
    AI 自动选择 = url-test, url=https://www.gstatic.com/generate_204, interval=300, tolerance=50, timeout=5, policy-regex-filter=(?i)^(?!.*(北京家宽|IPV6|剩余|到期|重置|官网|教程|⚠️|日本|Japan|🇯🇵|\bJP\b)).*(新加坡|美国|台湾|韓国|韩国|英国|Singapore|United States|Taiwan|Korea|United Kingdom|🇸🇬|🇺🇸|🇹🇼|🇰🇷|🇬🇧)
    Claude = select, policy-regex-filter=(?i)^(?!.*(北京家宽|IPV6|剩余|到期|重置|官网|教程|⚠️)).*(美国|United States|🇺🇸)
    Google = select, 代理, DIRECT, Google 节点
    Google 节点 = select, policy-regex-filter=^(?!.*(北京家宽|IPV6|⚠️)).*(MT1|M2)$
    日本限定 = select, policy-regex-filter=(?i)^(?!.*(北京家宽|IPV6|剩余|到期|重置|官网|教程|⚠️)).*(日本|Japan|🇯🇵|\bJP\b)
    国内 = select, DIRECT, 回国自动, 国内候选
    国内候选 = select, policy-regex-filter=(?i)^(?!.*(IPV6|剩余|到期|重置|官网|教程|⚠️)).*(北京家宽|香港|澳门|澳門|台湾|台灣|Hong Kong|Macau|Macao|Taiwan|🇭🇰|🇲🇴|🇹🇼|\b(HK|MO|TW)\b)
    回国自动 = url-test, url=https://www.gstatic.com/generate_204, interval=300, tolerance=50, timeout=5, policy-regex-filter=北京家宽
    兜底 = select, 代理, DIRECT

    [Rule]
    # 本地与内网直连
    RULE-SET,https://raw.githubusercontent.com/Loyalsoldier/surge-rules/release/ruleset/private.txt,DIRECT
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/Lan/Lan.list,DIRECT
    DOMAIN-SUFFIX,ts.net,DIRECT

    # 专用分流
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/Google/Google.list,Google
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/Claude/Claude.list,Claude
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/OpenAI/OpenAI.list,AI
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/Gemini/Gemini.list,AI
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/DMM/DMM.list,日本限定
    DOMAIN-SUFFIX,akabeesoft2.com,日本限定
    DOMAIN-SUFFIX,akabeesoft3.com,日本限定
    DOMAIN-SUFFIX,akatsukiworks.com,日本限定
    DOMAIN-SUFFIX,alicesoft.com,日本限定
    DOMAIN-SUFFIX,cosmiccute.com,日本限定
    DOMAIN-SUFFIX,hibiki-site.com,日本限定
    DOMAIN-SUFFIX,tenco.cc,日本限定
    DOMAIN-SUFFIX,wheel-soft.com,日本限定
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/Niconico/Niconico.list,日本限定
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/AbemaTV/AbemaTV.list,日本限定
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/TVer/TVer.list,日本限定
    DOMAIN-SUFFIX,animestore.docomo.ne.jp,日本限定
    DOMAIN-SUFFIX,b-ch.com,日本限定
    DOMAIN-SUFFIX,tailscale.com,代理
    DOMAIN-SUFFIX,tailscale.io,代理

    # 被墙站点与 Telegram
    RULE-SET,https://raw.githubusercontent.com/Loyalsoldier/surge-rules/release/ruleset/gfw.txt,代理
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/Telegram/Telegram.list,代理

    # 大流量国区更新保持直连
    RULE-SET,https://raw.githubusercontent.com/Loyalsoldier/surge-rules/release/ruleset/apple.txt,DIRECT

    # 国内流量统一走「国内」组（默认 DIRECT，海外可切北京家宽或港澳台）
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/ChinaMax/ChinaMax_Domain.list,国内
    GEOIP,CN,国内

    # 其余已知海外站点走代理
    RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/Global/Global.list,代理

    FINAL,兜底
  '';
}
