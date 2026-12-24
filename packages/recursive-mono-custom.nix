{
  lib,
  stdenvNoCC,
  recursive,
  python3,
}:

let
  pyEnv = python3.withPackages (ps: [ ps.fonttools ]);
  # 从 Recursive 可变字体固化终端专用字重：CASL=0.3、Regular wght=350、正体微斜 slnt=-3、CRSV=1（斜体启用花体）。
  # 同时补齐 name/OS2/head 标记，确保 Kitty 与 fontconfig 正确识别四款字形。
  instantiateScript = builtins.toFile "instantiate-recursive-mono.py" ''
    import os
    import sys
    from fontTools.ttLib import TTFont
    from fontTools.varLib import instancer

    src = sys.argv[1]
    out_dir = sys.argv[2]
    os.makedirs(out_dir, exist_ok=True)

    family = "Recursive Mono Custom"
    variants = [
        ("Regular", 350, -3, 0.0, False, False, 400),
        ("Bold", 650, -3, 0.0, True, False, 700),
        ("Italic", 350, -15, 1.0, False, True, 400),
        ("Bold Italic", 650, -15, 1.0, True, True, 700),
    ]

    for style, wght, slnt, crsv, is_bold, is_italic, weight_class in variants:
        base = TTFont(src)
        static = instancer.instantiateVariableFont(
            base,
            {"MONO": 1.0, "CASL": 0.3, "wght": wght, "slnt": slnt, "CRSV": crsv},
            inplace=False,
        )
        # Drop remaining VF-only tables if present.
        for tag in ("fvar", "avar", "gvar", "STAT", "HVAR", "VVAR", "MVAR"):
            if tag in static:
                del static[tag]

        # 固化简约字形（对齐预构建 RecMono 的 f/l/L/Z/6/9/@）与单层手写体 a.italic / g.italic（CRSV=1）。
        glyph_order = set(static.getGlyphOrder())
        cmap_overrides = {
            0x36: "six.ss01",
            0x39: "nine.ss01",
            0x40: "at.alt",
            0x4C: "L.sans",
            0x5A: "Z.sans",
            0x61: "a.italic",
            0x66: "f.simple",
            0x67: "g.italic",
            0x6C: "l.simple",
        }
        for table in static["cmap"].tables:
            if table.isUnicode():
                for cp, glyph in cmap_overrides.items():
                    if cp in table.cmap and glyph in glyph_order:
                        table.cmap[cp] = glyph

        ps_style = style.replace(" ", "")
        ps_name = f"RecursiveMonoCustom-{ps_style}"
        full_name = f"{family} {style}" if style != "Regular" else family

        name_table = static["name"]
        for name_id, value in (
            (1, family),
            (2, style),
            (3, f"1.085;{ps_name}"),
            (4, full_name),
            (6, ps_name),
            (16, family),
            (17, style),
        ):
            name_table.setName(value, name_id, 3, 1, 0x409)
            name_table.setName(value, name_id, 1, 0, 0)

        os2 = static["OS/2"]
        os2.usWeightClass = weight_class
        os2.panose.bProportion = 9
        # Clear ITALIC(0), BOLD(5), REGULAR(6), USE_TYPO_METRICS(7 stays untouched).
        os2.fsSelection &= ~((1 << 0) | (1 << 5) | (1 << 6))
        if is_italic:
            os2.fsSelection |= 1 << 0
        if is_bold:
            os2.fsSelection |= 1 << 5
        if not is_bold and not is_italic:
            os2.fsSelection |= 1 << 6

        static["post"].isFixedPitch = 1

        head = static["head"]
        head.macStyle &= ~((1 << 0) | (1 << 1))
        if is_bold:
            head.macStyle |= 1 << 0
        if is_italic:
            head.macStyle |= 1 << 1

        static.save(os.path.join(out_dir, f"{ps_name}.ttf"))
  '';
in
stdenvNoCC.mkDerivation {
  pname = "recursive-mono-custom";
  version = recursive.version;

  dontUnpack = true;
  nativeBuildInputs = [ pyEnv ];

  buildPhase = ''
    runHook preBuild
    python3 ${instantiateScript} \
      ${recursive}/share/fonts/truetype/Recursive_VF_${recursive.version}.ttf \
      "$out/share/fonts/truetype"
    runHook postBuild
  '';

  dontInstall = true;

  meta = {
    description = "Recursive Mono instantiated at MONO=1, CASL=0.3, wght=350, CRSV=1";
    homepage = "https://www.recursive.design/";
    license = lib.licenses.ofl;
    platforms = lib.platforms.all;
  };
}
