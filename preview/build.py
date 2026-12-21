import argparse
from base64 import b64encode
from pathlib import Path
import re

root = Path(__file__).resolve().parent
dist = root.parent / "dist"
parser = argparse.ArgumentParser()
parser.add_argument("--output", type=Path, default=root / "target/HexHarbor-Play.html")
output = parser.parse_args().output.resolve()
css = (dist / "style.css").read_text()
css += '\n[data-edition="local"] [data-room="open"], [data-edition="local"] [data-room="rekey"] { display: none; }\n'
icon = "data:image/svg+xml;base64," + b64encode((dist / "mark.svg").read_bytes()).decode()
html = (dist / "index.html").read_text()
html = html.replace('href="/mark.svg"', f'href="{icon}"').replace('src="/mark.svg"', f'src="{icon}"').replace('href="/" aria-label="Hex Harbor home"', 'href="" aria-label="Hex Harbor home"')
html = html.replace('<link rel="stylesheet" href="/style.css">', f"<style>\n{css}\n</style>")
html = html.replace('<option value="online">Friends room</option>', '')
html = html.replace('<label>Visibility<select id="setup-visibility"><option value="private">Invite only</option><option value="public">Public viewing</option></select></label>',
                    '<select id="setup-visibility" hidden aria-label="Visibility"><option value="private">Local only</option></select>')
html = html.replace('<p class="eyebrow">Friends and spectators</p>', '<p class="eyebrow">Local table</p>')
html = html.replace('<html lang="en">', '<html lang="en" data-edition="local">')
wasm = b64encode((root / "target/engine.wasm").read_bytes()).decode()

def inline(path):
    return re.sub(r"^import .*;\n|^export ", "", path.read_text(), flags=re.MULTILINE)

init = """
const browserStorage = (() => { try { return localStorage; } catch { return null; } })();
const wasmBytes = Uint8Array.from(atob(HARBOR_WASM), character => character.charCodeAt(0));
const roomDispatch = createHarborRooms(await createHarborEngine(wasmBytes), browserStorage);
"""
app = inline(dist / "app.js").replace("await fetch(path,", "await roomDispatch(path,")
app = app.replace("'hex-harbor-v1'", "'hex-harbor-portable-session-v1'")
app = app.replace("localStorage.", "browserStorage?.")
app = app.replace("location.replace('/');", "location.reload();")
app = app.replace("room.local ? 'Local voyage'", "room.local ? 'Local voyage · on this device'")
scripts = [inline(root / "wasm-runtime.mjs"), inline(root / "local-rooms.mjs"), f"const HARBOR_WASM = '{wasm}';", init,
           inline(dist / "contract.js"), inline(dist / "board.js"), inline(dist / "setup-draft.js"), app]
program = "\n\n".join(scripts).replace("</script", "<\\/script")
html = html.replace('<script type="module" src="/app.js"></script>', f'<script type="module">\n{program}\n</script>')
output.parent.mkdir(parents=True, exist_ok=True)
output.write_text(html)
(root / "target/preview-script.mjs").write_text(program)
print(output, len(html.encode()))
