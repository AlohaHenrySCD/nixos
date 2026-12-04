{ lib, pkgs, ... }:
let
  bind = desktop: mimes: lib.genAttrs mimes (_: desktop);
  mergeDisjoint = lib.foldl' (
    acc: group:
    let
      duplicates = builtins.attrNames (builtins.intersectAttrs acc group);
    in
    if duplicates == [ ] then
      acc // group
    else
      builtins.throw "Duplicate MIME keys: ${lib.concatStringsSep ", " duplicates}"
  ) { };
in
{
  # Niri 下 xdg-open 的 generic 后端通过 xdg-mime 按名称查找默认程序，
  # 不解析别名或继承父类型，因此同时列出旧名称和具体的代码类型。
  xdg.mimeApps = {
    enable = true;
    defaultApplications = mergeDisjoint [
      # ── 目录 ──
      (bind "org.kde.dolphin.desktop" [
        "inode/directory"
      ])

      # ── 网页与常见协议 ──
      (bind "org.chromium.Chromium.desktop" [
        "text/html"
        "application/xhtml+xml"
        "application/x-mimearchive"
        "x-scheme-handler/http"
        "x-scheme-handler/https"
        "x-scheme-handler/about"
        "x-scheme-handler/mailto"
        "x-scheme-handler/unknown"
      ])

      # ── 文本与代码 ──
      (bind "dev.zed.Zed.desktop" [
        "text/plain"
        "application/x-zerosize"
        "text/x-log"
        "text/x-readme"
        "text/x-rst"
        "text/org"
        "text/x-patch"
        "text/x-diff"
        "text/x-dbus-service"
        "application/x-desktop"
        "application/json"
        "application/json5"
        "application/yaml"
        "text/yaml"
        "text/x-yaml"
        "application/x-yaml"
        "application/toml"
        "text/x-toml"
        "application/xml"
        "text/xml"
        "application/xslt+xml"
        "text/x-shellscript"
        "application/x-shellscript"
        "application/x-sh"
        "application/x-fishscript"
        "application/x-nuscript"
        "text/x-nix"
        "text/rust"
        "text/x-python"
        "text/x-python3"
        "text/x-go"
        "text/x-csrc"
        "text/x-chdr"
        "text/x-c++src"
        "text/x-c++hdr"
        "text/x-java"
        "text/x-kotlin"
        "text/javascript"
        "application/javascript"
        "text/typescript"
        "application/typescript"
        "text/vnd.trolltech.linguist"
        "text/css"
        "text/x-scss"
        "text/x-lua"
        "application/x-ruby"
        "application/x-php"
        "application/x-perl"
        "application/sql"
        "text/x-tex"
        "text/x-bibtex"
        "text/vnd.typst"
        "text/x-cmake"
        "text/x-makefile"
      ])

      # ── Markdown 与 Obsidian ──
      (bind "md.obsidian.Obsidian.desktop" [
        "text/markdown"
        "text/x-markdown"
        "application/x-obsidian-canvas"
        "application/x-obsidian-base"
        "x-scheme-handler/obsidian"
      ])

      # ── 文档、电子书与漫画 ──
      (bind "okularApplication_pdf.desktop" [
        "application/pdf"
        "application/x-pdf"
        "application/x-gzpdf"
        "application/x-bzpdf"
        "application/x-xzpdf"
        "application/x-ext-pdf"
      ])
      (bind "okularApplication_epub.desktop" [
        "application/epub+zip"
      ])
      (bind "okularApplication_djvu.desktop" [
        "image/vnd.djvu"
        "image/vnd.djvu+multipage"
        "application/x-ext-djv"
        "application/x-ext-djvu"
      ])
      (bind "okularApplication_comicbook.desktop" [
        "application/vnd.comicbook+zip"
        "application/vnd.comicbook-rar"
        "application/x-cbz"
        "application/x-cbr"
        "application/x-cbt"
        "application/x-cb7"
      ])
      (bind "okularApplication_ghostview.desktop" [
        "application/postscript"
        "image/x-eps"
        "application/eps"
        "application/x-eps"
        "image/eps"
      ])
      (bind "okularApplication_xps.desktop" [
        "application/vnd.ms-xpsdocument"
        "application/oxps"
      ])
      (bind "okularApplication_fb.desktop" [
        "application/x-fictionbook+xml"
        "application/x-fictionbook"
      ])
      (bind "okularApplication_mobi.desktop" [
        "application/x-mobipocket-ebook"
      ])
      (bind "okularApplication_dvi.desktop" [
        "application/x-dvi"
        "application/x-gzdvi"
        "application/x-bzdvi"
      ])
      (bind "org.kde.okular.desktop" [
        "application/vnd.kde.okular-archive"
      ])

      # ── 办公文档 ──
      (bind "org.libreoffice.LibreOffice.writer.desktop" [
        "application/msword"
        "application/vnd.ms-word"
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        "application/vnd.openxmlformats-officedocument.wordprocessingml.template"
        "application/vnd.ms-word.document.macroEnabled.12"
        "application/vnd.ms-word.template.macroEnabled.12"
        "application/vnd.oasis.opendocument.text"
        "application/vnd.oasis.opendocument.text-template"
        "application/vnd.oasis.opendocument.text-flat-xml"
        "application/rtf"
        "text/rtf"
        "application/vnd.apple.pages"
      ])
      (bind "org.libreoffice.LibreOffice.calc.desktop" [
        "application/vnd.ms-excel"
        "application/msexcel"
        "application/x-msexcel"
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        "application/vnd.openxmlformats-officedocument.spreadsheetml.template"
        "application/vnd.ms-excel.sheet.macroEnabled.12"
        "application/vnd.ms-excel.sheet.binary.macroEnabled.12"
        "application/vnd.ms-excel.template.macroEnabled.12"
        "application/vnd.oasis.opendocument.spreadsheet"
        "application/vnd.oasis.opendocument.spreadsheet-template"
        "application/vnd.oasis.opendocument.spreadsheet-flat-xml"
        "text/csv"
        "text/x-csv"
        "application/csv"
        "text/tab-separated-values"
        "application/vnd.apple.numbers"
      ])
      (bind "org.libreoffice.LibreOffice.impress.desktop" [
        "application/vnd.ms-powerpoint"
        "application/mspowerpoint"
        "application/vnd.openxmlformats-officedocument.presentationml.presentation"
        "application/vnd.openxmlformats-officedocument.presentationml.template"
        "application/vnd.openxmlformats-officedocument.presentationml.slideshow"
        "application/vnd.openxmlformats-officedocument.presentationml.slide"
        "application/vnd.ms-powerpoint.presentation.macroEnabled.12"
        "application/vnd.ms-powerpoint.slideshow.macroEnabled.12"
        "application/vnd.ms-powerpoint.template.macroEnabled.12"
        "application/vnd.oasis.opendocument.presentation"
        "application/vnd.oasis.opendocument.presentation-template"
        "application/vnd.oasis.opendocument.presentation-flat-xml"
        "application/vnd.apple.keynote"
      ])
      (bind "org.libreoffice.LibreOffice.draw.desktop" [
        "application/vnd.oasis.opendocument.graphics"
        "application/vnd.oasis.opendocument.graphics-template"
        "application/vnd.oasis.opendocument.graphics-flat-xml"
        "application/vnd.visio"
        "application/vnd.ms-visio.drawing.main+xml"
      ])
      (bind "org.libreoffice.LibreOffice.base.desktop" [
        "application/vnd.oasis.opendocument.base"
      ])
      (bind "org.libreoffice.LibreOffice.math.desktop" [
        "application/vnd.oasis.opendocument.formula"
        "application/vnd.oasis.opendocument.formula-template"
        "application/mathml+xml"
        "text/mathml"
      ])

      # ── 图片 ──
      (bind "org.kde.gwenview.desktop" [
        "image/png"
        "image/jpeg"
        "image/webp"
        "image/x-webp"
        "image/gif"
        "image/bmp"
        "image/x-bmp"
        "image/tiff"
        "image/avif"
        "image/heif"
        "image/heic"
        "image/jxl"
        "image/svg+xml"
        "image/svg+xml-compressed"
        "image/vnd.microsoft.icon"
        "image/x-icon"
        "image/x-ico"
        "image/x-icns"
        "image/jp2"
        "image/x-tga"
        "image/x-portable-pixmap"
        "image/x-portable-graymap"
        "image/x-portable-bitmap"
        "image/x-exr"
        "image/vnd.radiance"
        "image/x-hdr"
        "image/vnd.adobe.photoshop"
        "image/x-psd"
        "image/x-xcf"
      ])

      # ── 视频与音频 ──
      (bind "org.kde.haruna.desktop" [
        "video/mp4"
        "video/x-m4v"
        "video/matroska"
        "video/x-matroska"
        "video/webm"
        "video/quicktime"
        "video/vnd.avi"
        "video/x-msvideo"
        "video/avi"
        "video/x-flv"
        "video/x-ms-wmv"
        "application/vnd.ms-asf"
        "video/x-ms-asf"
        "video/mpeg"
        "video/mp2t"
        "video/ogg"
        "video/x-ogm"
        "video/x-ogm+ogg"
        "video/3gpp"
        "video/3gpp2"
        "application/vnd.rn-realmedia"
        "application/vnd.rn-realmedia-vbr"
        "audio/mpeg"
        "audio/mp3"
        "audio/x-mp3"
        "audio/flac"
        "audio/x-flac"
        "audio/ogg"
        "audio/vorbis"
        "audio/x-vorbis+ogg"
        "audio/opus"
        "audio/x-opus+ogg"
        "audio/vnd.wave"
        "audio/wav"
        "audio/x-wav"
        "audio/mp4"
        "audio/m4a"
        "audio/x-m4a"
        "audio/aac"
        "audio/x-aac"
        "audio/x-ms-wma"
        "audio/x-aiff"
        "audio/x-ape"
        "audio/x-wavpack"
        "audio/ac3"
        "audio/vnd.dts"
        "audio/webm"
        "audio/matroska"
        "audio/x-matroska"
        "audio/midi"
        "audio/x-mpegurl"
        "audio/mpegurl"
        "audio/x-scpls"
        "application/ogg"
      ])

      # ── 压缩包 ──
      (bind "org.kde.ark.desktop" [
        "application/zip"
        "application/x-tar"
        "application/x-compressed-tar"
        "application/x-xz-compressed-tar"
        "application/x-zstd-compressed-tar"
        "application/x-bzip2-compressed-tar"
        "application/x-bzip-compressed-tar"
        "application/x-lzip-compressed-tar"
        "application/x-lzma-compressed-tar"
        "application/x-lz4-compressed-tar"
        "application/gzip"
        "application/x-gzip"
        "application/x-xz"
        "application/zstd"
        "application/x-bzip2"
        "application/x-bzip"
        "application/x-lz4"
        "application/x-lzma"
        "application/x-lzip"
        "application/x-7z-compressed"
        "application/vnd.rar"
        "application/x-rar"
        "application/vnd.efi.iso"
        "application/x-cd-image"
        "application/vnd.debian.binary-package"
        "application/x-deb"
        "application/x-rpm"
        "application/vnd.ms-cab-compressed"
        "application/java-archive"
        "application/x-java-archive"
        "application/x-cpio"
        "application/x-archive"
      ])

      # ── 下载、日历、字体与应用协议 ──
      (bind "org.qbittorrent.qBittorrent.desktop" [
        "application/x-bittorrent"
        "x-scheme-handler/magnet"
      ])
      (bind "org.kde.kfontview.desktop" [
        "font/ttf"
        "font/otf"
        "font/collection"
        "application/x-font-ttf"
        "application/x-font-otf"
      ])
      (bind "org.kde.merkuro.calendar.desktop" [
        "text/calendar"
      ])
      (bind "clash-verge.desktop" [
        "x-scheme-handler/clash"
        "x-scheme-handler/clash-verge"
      ])
      (bind "chatgpt.desktop" [
        "x-scheme-handler/codex"
      ])
      (bind "dev.vencord.Vesktop.desktop" [
        "x-scheme-handler/discord"
      ])
      (bind "deepseek-harness-uncensored.desktop" [
        "x-scheme-handler/dshu"
      ])
      (bind "com.t3tools.T3Code.desktop" [
        "x-scheme-handler/t3code"
      ])
      (bind "dev.zed.Zed.desktop" [
        "x-scheme-handler/zed"
      ])
      (bind "org.squidowl.halloy.desktop" [
        "x-scheme-handler/irc"
        "x-scheme-handler/ircs"
        "x-scheme-handler/halloy"
      ])
      (bind "io.github.Predidit.Kazumi.desktop" [
        "x-scheme-handler/kazumi"
      ])
      (bind "io.github.xiaoyifang.goldendict_ng.desktop" [
        "x-scheme-handler/goldendict"
        "x-scheme-handler/dict"
      ])
      (bind "org.prismlauncher.PrismLauncher.desktop" [
        "x-scheme-handler/curseforge"
        "x-scheme-handler/prismlauncher"
      ])
    ];

    # ── 移除不适用的候选程序 ──
    associations.removed = mergeDisjoint [
      (bind
        [ "org.prismlauncher.PrismLauncher.desktop" "org.pwmt.zathura-cb.desktop" ]
        [
          "application/zip"
        ]
      )
      (bind
        [ "org.pwmt.zathura-cb.desktop" ]
        [
          "application/x-tar"
          "application/x-7z-compressed"
          "application/x-rar"
        ]
      )
      (bind
        [ "org.pwmt.zathura-cb.desktop" "kitty-open.desktop" ]
        [
          "inode/directory"
        ]
      )
      (bind
        [ "md.obsidian.Obsidian.desktop" ]
        [
          "application/pdf"
        ]
      )
      (bind
        [ "tectonic.desktop" "org.pwmt.zathura-pdf-mupdf.desktop" ]
        [
          "image/svg+xml"
        ]
      )
      (bind
        [ "org.pwmt.zathura-pdf-mupdf.desktop" ]
        [
          "image/jpeg"
          "image/png"
          "image/bmp"
          "image/x-bmp"
          "image/tiff"
          "image/tiff-fx"
        ]
      )
      (bind
        [ "chatgpt.desktop" ]
        [
          "x-scheme-handler/http"
          "x-scheme-handler/https"
          "text/csv"
          "text/tab-separated-values"
          "application/vnd.ms-excel"
          "application/vnd.ms-excel.sheet.macroEnabled.12"
          "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
          "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
          "application/vnd.openxmlformats-officedocument.presentationml.presentation"
        ]
      )
      (bind
        [ "kitty-open.desktop" ]
        [
          "application/x-sh"
          "application/x-shellscript"
        ]
      )
    ];
  };

  # ── 桌面集成 ──
  # GUI 程序可能重写任一路径，激活时恢复声明的关联表。
  xdg.configFile."mimeapps.list".force = true;
  xdg.dataFile."applications/mimeapps.list".force = true;

  # 应用也可通过 FileManager1 打开目录或定位文件，两种入口均交给 Dolphin。
  xdg.dataFile."dbus-1/services/org.freedesktop.FileManager1.service".source =
    "${pkgs.kdePackages.dolphin}/share/dbus-1/services/org.kde.dolphin.FileManager1.service";
}
