{
  lib,
  directory ? ./skills,
}:
let
  entries = builtins.readDir directory;
  # 单文件技能省略 .md 后缀；多文件技能保留目录，连同 scripts/、references/ 一起部署。
  skills = lib.filterAttrs (
    file: type:
    type == "directory"
    || (type == "regular" && lib.hasSuffix ".md" file && lib.toLower file != "readme.md")
  ) entries;
in
lib.mapAttrs' (
  file: type:
  let
    name = if type == "directory" then file else lib.removeSuffix ".md" file;
  in
  if type == "regular" && (entries.${name} or null) == "directory" then
    throw "Duplicate skill '${name}': both '${file}' and '${name}/' exist in ${toString directory}"
  else
    lib.nameValuePair name (directory + "/${file}")
) skills
