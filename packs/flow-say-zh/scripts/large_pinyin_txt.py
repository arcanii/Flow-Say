# pypinyin-dict's large_pinyin_0..10 phrases, read as data with ast (never
# imported), merged in the order large_pinyin.py updates them, written as
# "phrase: first-reading first-reading ..." lines, sorted.
import ast, sys, pathlib
folder = pathlib.Path(sys.argv[1])
merged = {}
for n in range(11):
    tree = ast.parse((folder / f"large_pinyin_{n}.py").read_text(encoding="utf-8"))
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(getattr(t, "id", None) == "phrases_dict" for t in node.targets) and isinstance(node.value, ast.Dict):
            merged.update(ast.literal_eval(node.value))
out = []
for phrase in sorted(merged):
    readings = merged[phrase]
    assert len(readings) == len(phrase), phrase
    firsts = [r[0] for r in readings]
    assert all(f and " " not in f and ":" not in f for f in firsts), phrase
    assert ":" not in phrase and "\n" not in phrase
    out.append(f"{phrase}: {' '.join(firsts)}\n")
pathlib.Path(sys.argv[2]).write_text("".join(out), encoding="utf-8")
print(len(merged), "phrases")
