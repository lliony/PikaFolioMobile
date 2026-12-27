#!/usr/bin/env python3
"""项目标准硬门禁校验器（DES-009 / PLAN-009）。

把 ai-project-standards/references/standard.md 中可机械校验的条款抽成
独立校验器，随 Skill 拷入目标项目或以 --root 跨项目运行。只读、纯标准库。

校验项（均为条款的机械化子集，未采用对应结构的目录自动跳过）：
- frontmatter：治理目录 md 文件须有 frontmatter 与必填字段（§3.4）
- index：治理目录须有 index.md 且列出的文件真实存在（§3.8）
- docs-hygiene：无 TBD/TODO/待补充 占位词、无空章节（§3.5）

用法：
- 无参数：校验当前目录。
- --root PATH：校验指定目录（测试夹具 / 跨项目）。
- --only frontmatter,index：只跑部分校验项；默认 all。

退出码：0 通过；1 校验失败；2 用法/环境错误。
"""
import argparse
import re
import sys
from pathlib import Path
from urllib.parse import unquote

# docs/design 只为兼容 §3.4「已有项目的 design/des/ 可保留」；标准新结构是 design/ui。
GOVERNED_DOC_DIRS = ("docs/design", "docs/exec-plans", "docs/specs", "docs/adr")
INDEX_DIR = Path("docs")
CHECK_NAMES = ("frontmatter", "index", "docs-hygiene")
REQUIRED_FRONTMATTER_FIELDS = ("id", "status")
# 兼容 §3.4 的需求/设计关系与本仓库的设计/计划关系；这里只检查字段存在。
REFERENCE_FIELDS = ("pair_id", "related_design", "related_plan", "related_spec", "req", "design")
# 只解析文档导航需要的 Markdown 子集。代码、注释按起始位置互斥匹配。
EXAMPLE_RE = re.compile(
    r"^ {0,3}(?P<fence>`{3,}|~{3,})[^\n]*\n.*?(?:^ {0,3}(?P=fence)[`~]*[ \t]*$|\Z)"
    r"|(?<![\\`])(?P<ticks>`+)(?!`)(?P<code>(?:(?!\n[ \t]*\n).)*?)(?<!`)(?P=ticks)(?!`)"
    r"|(?P<comment>(?<!\\)<!--.*?-->)", re.M | re.S)
DESTINATION = r'(?P<url><[^<>\n]+>|(?:[^\s<>()]|\([^()\s]*\))+)'
TITLE = r"""(?:[ \t]+(?:"[^"\n]*"|'[^'\n]*'|\([^()\n]*\)))?"""
DEFINITION_RE = re.compile(
    r"^ {0,3}\[(?P<id>[^\[\]\n]+)\]:[ \t]*(?:\n[ \t]*)?" + DESTINATION + TITLE + r"[ \t]*$", re.M)
LIST_MARKER_RE = re.compile(r"(?:[-+*]|\d{1,9}[.)]) {1,4}")
LINK_RE = re.compile(
    r"(?<![!\\])\[(?P<label>(?:[^\[\]\n]|\[[^\[\]\n]*\])*)\]"
    r"(?:\([ \t]*" + DESTINATION + TITLE + r"[ \t]*\)|\[(?P<id>[^\[\]\n]*)\])?")
HEADING_RE = re.compile(r"^ {0,3}(#{1,6})\s+(.+?)\s*$")
PLACEHOLDER_WORDS = ("TBD", "TODO", "待补充")


def placeholder_pattern(word: str):
    """ASCII 占位词要求两侧不是 ASCII 词字符，中文按子串匹配。

    \\b 把中文也算词字符，所以 `待补充` 紧邻汉字时匹配不到；只用 \\b 又会放
    过 `or word in plain` 带来的 `TODOLIST`/`TBDX` 子串误报，故按字面边界分派。
    """
    if word.isascii():
        return re.compile(rf"(?<![A-Za-z0-9_]){re.escape(word)}(?![A-Za-z0-9_])")
    return None


PLACEHOLDER_PATTERNS = {word: placeholder_pattern(word) for word in PLACEHOLDER_WORDS}


def parse_frontmatter(text: str) -> dict:
    if not text.startswith("---"):
        return {}
    lines = text.split("\n")
    fields = {}
    for line in lines[1:]:
        if line.strip() == "---":
            break
        if ":" in line:
            key, _, value = line.partition(":")
            fields[key.strip()] = value.strip().strip('"')
    return fields


def check_frontmatter(root: Path) -> list:
    problems = []
    gov_dirs = [d for d in GOVERNED_DOC_DIRS if (root / d).is_dir()]
    if not gov_dirs:
        return problems  # 未采用该结构则跳过（模板项裁剪原则）
    for d in gov_dirs:
        for path in sorted((root / d).rglob("*.md")):
            text = path.read_text(encoding="utf-8")
            fm = parse_frontmatter(text)
            if not fm:
                problems.append(f"[§3.4] {path}: 缺少 frontmatter")
                continue
            for field in REQUIRED_FRONTMATTER_FIELDS:
                if not fm.get(field):
                    problems.append(f"[§3.4] {path}: frontmatter 缺字段 {field}")
            if d in ("docs/design", "docs/exec-plans") and not any(
                fm.get(k) for k in REFERENCE_FIELDS
            ):
                problems.append(f"[§3.4] {path}: 缺少配对/双向引用字段")
    return problems


def prose(text, *, keep_code=False):
    def replace(match):
        if match["comment"]:
            return ""
        if keep_code:
            return match[0]
        return "\n" if match["fence"] else " "
    return EXAMPLE_RE.sub(replace, text)


def navigation_lines(text):
    """缩进代码相对列表正文计算，保留嵌套列表中的可见链接。"""
    levels = [0]
    for line in text.expandtabs(4).splitlines():
        content = line.lstrip(" ")
        if not content:
            yield ""
            continue
        indent = len(line) - len(content)
        while indent < levels[-1]:
            levels.pop()
        if indent >= levels[-1] + 4:
            yield ""
            continue
        marker = LIST_MARKER_RE.match(content)
        if marker:
            levels.append(indent + marker.end())
        yield line[levels[-1]:]


def markdown_links(text):
    """返回被实际引用的本地 Markdown 目标和锚点。配对与索引校验共用。"""
    definitions = {}

    def key(label):
        return " ".join(label.split()).casefold()

    def define(match):
        definitions.setdefault(key(match["id"]), match["url"])
        return ""

    body = "\n".join(navigation_lines(prose(text)))
    body = DEFINITION_RE.sub(define, body)
    for match in LINK_RE.finditer(body):
        url = match["url"] or definitions.get(key(match["id"] or match["label"]))
        if not url:
            continue
        target, _, fragment = url.strip("<>").partition("#")
        if re.match(r"^[a-zA-Z][\w+.-]*:|^//", target):
            continue
        if target.lower().endswith(".md") or (not target and fragment):
            yield unquote(target), unquote(fragment)


def anchors(path):
    text = path.read_text(encoding="utf-8")
    names = set()
    for line in EXAMPLE_RE.sub(lambda m: m["code"] or "", text).splitlines():
        heading = HEADING_RE.match(line)
        if heading:
            title = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", heading[2])
            slug = re.sub(r"[^\w -]", "", title.lower()).strip().replace(" ", "-")
            name, n = slug, 0
            while name in names:
                n += 1
                name = f"{slug}-{n}"
            names.add(name)
        names.update(re.findall(r"""<(?:a|h[1-6])\s+(?:name|id)=["']([^"']+)["']""", line))
    return names


def check_index(root: Path) -> list:
    problems = []
    if not any((root / d).is_dir() for d in GOVERNED_DOC_DIRS):
        return problems
    index_path = root / INDEX_DIR / "index.md"
    if not index_path.is_file():
        # docs/README.md 也是合法索引形态
        index_path = root / "docs" / "README.md"
        if not index_path.is_file():
            return [f"[§3.8] docs/index.md（或 docs/README.md）不存在"]
    text = index_path.read_text(encoding="utf-8")
    base = index_path.parent.resolve()
    headings = {}
    for target, fragment in markdown_links(text):
        target_path = (base / target).resolve() if target else index_path.resolve()
        if not target_path.is_relative_to(root.resolve()) or not target_path.is_file():
            problems.append(f"[§3.8] {index_path}: 链接目标不存在 {target}")
        elif fragment:
            if target_path not in headings:
                headings[target_path] = anchors(target_path)
            if fragment not in headings[target_path]:
                problems.append(f"[§3.8] {index_path}: 锚点不存在 {target}#{fragment}")
    return problems


def empty_sections(text: str) -> list:
    """检查 ATX 标题的子树正文；父标题允许直接包含有内容的子章节。"""
    text = re.sub(r"\A---[^\S\n]*\n.*?\n---[^\S\n]*(?:\n|$)", "", text, count=1, flags=re.DOTALL)
    text = prose(text, keep_code=True)
    stack, empty = [], []
    fence = None
    for line in text.splitlines():
        marker = re.match(r"^ {0,3}(`{3,}|~{3,})(.*)$", line)
        if fence:
            if marker and marker[1][0] == fence[0] and len(marker[1]) >= len(fence) and not marker[2].strip():
                fence = None
            elif line.strip():
                for section in stack:
                    section[2] = True
            continue
        if marker:
            fence = marker[1]
            continue
        heading = HEADING_RE.match(line)
        if heading:
            level = len(heading[1])
            while stack and stack[-1][0] >= level:
                _, title, has_body = stack.pop()
                if not has_body:
                    empty.append(title)
            stack.append([level, heading[2], False])
        elif line.strip():
            for section in stack:
                section[2] = True
    empty.extend(title for _, title, has_body in stack if not has_body)
    return empty


def check_docs_hygiene(root: Path) -> list:
    problems = []
    gov_dirs = [d for d in GOVERNED_DOC_DIRS if (root / d).is_dir()]
    if not gov_dirs:
        return problems
    for d in gov_dirs:
        for path in sorted((root / d).rglob("*.md")):
            text = path.read_text(encoding="utf-8")
            # 排除行内代码与代码块：规则文档常引用占位词本身，不算真实占位
            plain = prose(text)
            for word in PLACEHOLDER_WORDS:
                pattern = PLACEHOLDER_PATTERNS[word]
                hit = pattern.search(plain) if pattern else word in plain
                if hit:
                    problems.append(f"[§3.5] {path}: 存在占位词 {word}")
                    break
            for title in empty_sections(text):
                problems.append(f"[§3.5] {path}: 存在空章节（{title}）")
    return problems


CHECKS = {
    "frontmatter": check_frontmatter,
    "index": check_index,
    "docs-hygiene": check_docs_hygiene,
}


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, default=Path("."), help="校验目标目录")
    parser.add_argument(
        "--only", default=None, help=f"逗号分隔的校验项子集，可选 {CHECK_NAMES}"
    )
    args = parser.parse_args(argv)

    root = args.root.resolve()
    if not root.is_dir():
        print(f"❌ --root 不是目录: {root}", file=sys.stderr)
        return 2
    if args.only:
        names = [n.strip() for n in args.only.split(",")]
        unknown = [n for n in names if n not in CHECKS]
        if unknown:
            print(f"❌ 未知校验项: {unknown}，可选 {CHECK_NAMES}", file=sys.stderr)
            return 2
    else:
        names = list(CHECKS)

    problems = []
    for name in names:
        problems.extend(CHECKS[name](root))
    if problems:
        for p in problems:
            print(f"❌ {p}")
        print(f"共 {len(problems)} 个问题")
        return 1
    print("✅ 项目标准校验通过")
    return 0


if __name__ == "__main__":
    sys.exit(main())
