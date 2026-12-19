import json
import sys

try:
    import argostranslate.translate
except Exception as exc:
    print(json.dumps({"ready": False, "error": str(exc)}, ensure_ascii=False), flush=True)
    raise SystemExit(1)

print(json.dumps({"ready": True}), flush=True)

for raw in sys.stdin:
    try:
        request = json.loads(raw)
        source = request["source"]
        target = request["target"]
        text = request["text"]
        translated = argostranslate.translate.translate(text, source, target)
        print(json.dumps({"ok": True, "text": translated}, ensure_ascii=False), flush=True)
    except Exception as exc:
        print(json.dumps({"ok": False, "error": str(exc)}, ensure_ascii=False), flush=True)
