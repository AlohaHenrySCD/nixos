import os
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

from lxml import etree

OOR = "{http://openoffice.org/2001/registry}"


def disable_check(root, setting):
    path, name = setting.rsplit("/", 1)
    items = root.findall(f"item[@{OOR}path='{path}']")
    props = [prop for item in items for prop in item.findall(f"prop[@{OOR}name='{name}']")]
    if not props:
        if items:
            item = items[-1]
        else:
            # XCU 的 item 没有命名空间，即使根元素使用默认命名空间。
            nsmap = {None: ""} if root.nsmap.get(None) else None
            item = etree.SubElement(root, "item", {OOR + "path": path}, nsmap=nsmap)
            item.tail = "\n"
        props = [etree.SubElement(item, "prop", {OOR + "name": name})]

    changed = False
    for prop in props:
        if prop.get(OOR + "op") != "fuse":
            prop.set(OOR + "op", "fuse")
            changed = True
        values = prop.findall("value")
        if len(values) == 1 and not values[0].attrib and not len(values[0]) and values[0].text == "false":
            continue
        for value in values:
            prop.remove(value)
        etree.SubElement(prop, "value").text = "false"
        changed = True
    return changed


def main():
    config_file = Path(sys.argv[1])
    try:
        mode = stat.S_IMODE(config_file.stat().st_mode)
        tree = etree.parse(config_file, etree.XMLParser(strip_cdata=False, huge_tree=True))
    except FileNotFoundError:
        mode = 0o600
        tree = etree.ElementTree(etree.Element(OOR + "items", nsmap={"oor": OOR[1:-1]}))

    root = tree.getroot()
    if root.tag != OOR + "items":
        sys.exit(f"Expected an oor:items root in {config_file}")

    changed = False
    for setting in sys.argv[3:]:
        if disable_check(root, setting):
            changed = True
    if not changed:
        return

    config_file.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=config_file.parent, delete=False) as tmp:
        try:
            tree.write(tmp, encoding="UTF-8", xml_declaration=True)
            tmp.flush()
            os.fchmod(tmp.fileno(), mode)
            # 本地配置的 .lock 可在退出后残留。替换前检查实际的进程。
            probe = subprocess.run(
                [sys.argv[2], "-u", str(os.getuid()), "-x", "soffice.bin"],
                stdout=subprocess.DEVNULL,
            )
            if probe.returncode == 0:
                print("Close LibreOffice and rerun activation to apply its settings.", file=sys.stderr)
                return
            if probe.returncode != 1:
                probe.check_returncode()
            os.replace(tmp.name, config_file)
        finally:
            Path(tmp.name).unlink(missing_ok=True)


if __name__ == "__main__":
    main()
