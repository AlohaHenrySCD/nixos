import os
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

from lxml import etree

REGISTRY = "http://openoffice.org/2001/registry"
OOR = f"{{{REGISTRY}}}"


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
        if (
            len(values) == 1
            and values[0].text == "false"
            and not values[0].attrib
            and len(values[0]) == 0
        ):
            continue
        for value in values:
            prop.remove(value)
        etree.SubElement(prop, "value").text = "false"
        changed = True
    return changed


def file_status(path):
    try:
        info = path.stat()
    except FileNotFoundError:
        return None, 0o600
    return (info.st_ino, info.st_ctime_ns), stat.S_IMODE(info.st_mode)


def main():
    config_file = Path(sys.argv[1])
    revision, mode = file_status(config_file)
    if revision is None:
        tree = etree.ElementTree(etree.Element(OOR + "items", nsmap={"oor": REGISTRY}))
    else:
        tree = etree.parse(config_file, etree.XMLParser(strip_cdata=False, huge_tree=True))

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
    with tempfile.TemporaryDirectory(dir=config_file.parent) as directory:
        tmp = Path(directory) / config_file.name
        tree.write(tmp, encoding="UTF-8", xml_declaration=True)
        tmp.chmod(mode)
        # 本地配置的 .lock 可在退出后残留。应用也可能在合并期间保存并退出。
        probe = subprocess.run(
            [sys.argv[2], "-u", str(os.getuid()), "-x", "soffice.bin"],
            stdout=subprocess.DEVNULL,
        )
        if probe.returncode == 0:
            print("Close LibreOffice and rerun activation to apply its settings.", file=sys.stderr)
            return
        if probe.returncode != 1:
            probe.check_returncode()
        if file_status(config_file) != (revision, mode):
            sys.exit(f"{config_file} changed during activation. Rerun activation.")
        os.replace(tmp, config_file)


if __name__ == "__main__":
    main()
