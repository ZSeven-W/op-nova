"""Check the shipping editor catalogs offline, including indexed format slots."""
from collections import Counter
from pathlib import Path
import json
import re

root = Path(__file__).resolve().parents[1]
# Rust call sites carry the Simplified Chinese and English defaults. The
# remaining locales are compiled into the editor with include_str!.
pattern = re.compile(r'\btr(?:_format!)?\(\s*("(?:[^"\\]|\\.)*")\s*,\s*("(?:[^"\\]|\\.)*")')
slots = re.compile(r"\{[0-9]+\}")
def unique(items):
    result = dict(items)
    assert len(result) == len(items), "Duplicate translation key"
    return result

keys = set()
for path in sorted((root / "src").glob("*.rs")):
    if path.name in ("checks.rs", "play_tests.rs"):
        continue
    text = path.read_text(encoding="utf-8").split("#[cfg(test)]\nmod tests")[0]
    for left, right in pattern.findall(text):
        zh, en = json.loads(left), json.loads(right)
        assert zh.strip() and en.strip(), (path, en)
        assert sorted(slots.findall(en)) == sorted(slots.findall(zh)), (path, zh, en)
        keys.add(en)

plan = json.loads((root / "examples/orbital-defense/plan.en.json").read_text(encoding="utf-8"))
keys.update([plan["source"].strip(), plan["plan"]["title"], plan["plan"]["pitch"]])
for item in plan["plan"]["tasks"]:
    keys.update([item["name"], item["brief"]])

locales = {"zh-TW","ja","ko","fr","es","de","pt","ru","hi","tr","th","vi","id","it","nl","pl"}
catalogs = {p.stem: p for p in (root / "locales").glob("*.json")}
assert set(catalogs) == locales
for code, path in catalogs.items():
    strings = json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique)
    assert keys == set(strings), (code, "missing", keys-strings.keys(), "unused", strings.keys()-keys)
    for en, value in strings.items():
        assert isinstance(value, str) and value.strip(), (code, en)
        assert Counter(slots.findall(en)) == Counter(slots.findall(value)), (code, en, value)
        assert not set("{}").intersection(slots.sub("", value)), (code, en)
        assert not any(c in value for c in ["\x00", "\ufffd", "<unk>"]), (code, en)
        assert "<" not in value and "\0" not in value, (code, en)
    print(f"{code}: {len(keys)} entries")
print(f"18 languages including source defaults, {len(keys)} text keys each")
