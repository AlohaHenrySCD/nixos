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
  profileDirectory = "${dataDirectory}/io.github.clash-verge-rev.clash-verge-rev/profiles";
  target = "${profileDirectory}/mqb9QlfTenXO.yaml";
  cnProxyDir = "${config.home.homeDirectory}/.config/cn-proxy";
  # 国内（clash-hkmo.yaml）与国外回国两套 DNS/兜底策略相反，保持两份 YAML 各自独立。
  cnMediaDomains = [
    # Bilibili 番剧与主站
    "bilibili.com"
    "bilivideo.com"
    "bilivideo.cn"
    "biliapi.com"
    "biliapi.net"
    "hdslb.com"
    "acgvideo.com"
    # 爱奇艺
    "iqiyi.com"
    "iqiyipic.com"
    "qy.net"
    "71.am"
    # 腾讯视频
    "v.qq.com"
    "video.qq.com"
    "qqvideo.tc.qq.com"
    "gtimg.com"
    # 优酷 / 芒果 TV / 央视
    "youku.com"
    "ykimg.com"
    "mgtv.com"
    "hitv.com"
    "cctv.com"
    "cntv.cn"
    # 网易云音乐 / QQ 音乐 / 酷狗 / 酷我
    "music.163.com"
    "music.126.net"
    "y.qq.com"
    "qqmusic.qq.com"
    "kugou.com"
    "kuwo.cn"
    # 豆瓣 / 微博
    "douban.com"
    "weibo.com"
  ];
  clashCnRules = lib.concatMapStringsSep "\n" (d: "  - DOMAIN-SUFFIX,${d},回国影音") cnMediaDomains;
  shadowrocketCnRules = lib.concatMapStringsSep "\n" (
    d: "DOMAIN-SUFFIX,${d},回国影音"
  ) cnMediaDomains;
  p = config.sops.placeholder;
in
{
  home.activation.clashHkmoRules = lib.hm.dag.entryAfter [ "linkGeneration" ] ''
    if [ -f ${lib.escapeShellArg target} ]; then
      if [ ! -e ${lib.escapeShellArg "${target}.before-hkmo"} ]; then
        run ${pkgs.coreutils}/bin/cp -p ${lib.escapeShellArg target} ${lib.escapeShellArg "${target}.before-hkmo"}
      fi
      run ${pkgs.coreutils}/bin/install -m 644 ${../../clash-hkmo.yaml} ${lib.escapeShellArg target}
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
  ] (_: { });

  # 通过 sops.templates 渲染到 ~/.config/cn-proxy/，避免在 activation 阶段依赖解密顺序；
  # 节点参数与域名均走密文，Shadowrocket 的纯规则 .conf 不含任何凭据，配合 URIs 导入使用。
  sops.templates."clash-cn-home.yaml" = {
    path = "${cnProxyDir}/clash-cn-home.yaml";
    mode = "0600";
    content = ''
      mixed-port: 7897
      allow-lan: false
      mode: rule
      log-level: info
      ipv6: false

      dns:
        enable: true
        enhanced-mode: fake-ip
        nameserver:
          - https://1.1.1.1/dns-query
          - https://8.8.8.8/dns-query

      proxies:
        - name: "北京家宽-Hysteria2"
          type: hysteria2
          server: ${p."cn_proxy/host"}
          port: ${p."cn_proxy/port"}
          password: "${p."cn_proxy/hy2_password"}"
          sni: ${p."cn_proxy/host"}
          skip-cert-verify: true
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

      proxy-groups:
        - name: "回国影音"
          type: select
          proxies:
            - "北京家宽-Hysteria2"
            - "北京家宽-Reality"
            - "自动选择-回国"
            - DIRECT

        - name: "自动选择-回国"
          type: url-test
          url: http://www.gstatic.com/generate_204
          interval: 300
          proxies:
            - "北京家宽-Hysteria2"
            - "北京家宽-Reality"

      rules:
      ${clashCnRules}
        # 如需验证回国 IP，可临时取消下面注释
        # - DOMAIN,myip.ipip.net,回国影音
        - MATCH,DIRECT
    '';
  };

  sops.templates."shadowrocket-cn-home.uris" = {
    path = "${cnProxyDir}/shadowrocket-cn-home.uris";
    mode = "0600";
    content = ''
      vless://${p."cn_proxy/uuid"}@${p."cn_proxy/host"}:${p."cn_proxy/port"}?encryption=none&flow=xtls-rprx-vision&security=reality&sni=${p."cn_proxy/sni"}&fp=chrome&pbk=${p."cn_proxy/reality_public_key"}&sid=${p."cn_proxy/reality_short_id"}&type=tcp#%E5%8C%97%E4%BA%AC%E5%AE%B6%E5%AE%BD-Reality
      hysteria2://${p."cn_proxy/hy2_password"}@${p."cn_proxy/host"}:${p."cn_proxy/port"}?sni=${p."cn_proxy/host"}&insecure=1#%E5%8C%97%E4%BA%AC%E5%AE%B6%E5%AE%BD-Hysteria2
    '';
  };

  home.file.".config/cn-proxy/shadowrocket-cn-home.conf".text = ''
    # Shadowrocket 海外回国分流配置（等效桌面 clash-cn-home.yaml，不含凭据）
    # 先导入同目录 shadowrocket-cn-home.uris 中的两个节点，再启用本配置。

    [General]
    ipv6 = false
    bypass-system = true
    skip-proxy = 192.168.0.0/16, 10.0.0.0/8, 172.16.0.0/12, 100.64.0.0/10, localhost, *.local, *.lan, *.ts.net
    bypass-tun = 10.0.0.0/8, 100.64.0.0/10, 127.0.0.0/8, 169.254.0.0/16, 172.16.0.0/12, 192.168.0.0/16
    dns-server = https://1.1.1.1/dns-query, https://8.8.8.8/dns-query

    [Proxy Group]
    回国影音 = select, 北京家宽节点, 自动选择-回国, DIRECT
    北京家宽节点 = select, policy-regex-filter=北京家宽
    自动选择-回国 = url-test, url=http://www.gstatic.com/generate_204, interval=300, tolerance=50, timeout=5, policy-regex-filter=北京家宽

    [Rule]
    ${shadowrocketCnRules}
    # 如需验证回国 IP，可临时取消下面注释
    # DOMAIN,myip.ipip.net,回国影音
    FINAL,DIRECT
  '';
}
