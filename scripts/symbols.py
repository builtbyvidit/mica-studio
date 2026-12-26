"""Pack original Phosphor SVGs from the published npm tarball, without running npm scripts."""
import json, re, struct, sys, tarfile, zlib
from pathlib import Path
out = Path(__file__).resolve().parents[1]/"crates/draw/art"
with tarfile.open(sys.argv[1]) as tar:
    def read(path):
        return tar.extractfile("package/"+path).read()
    meta=read("dist/index.mjs").decode()
    groups=dict(re.findall(r'i\.(\w+) = "([^"]+)"', meta[:650]))
    shapes={}
    for name,cat in re.findall(r'\n    name: "([a-z0-9-]+)",\s*pascal_name: "[^"]*",\s*categories: \[e\.(\w+)',meta):
        if 'logo' in name or cat=='BRAND' or re.search(r'-(slash|plus|minus|x|check|simple|dashed|light|bold|fill|thin|duotone)$',name):
            continue
        if cat=='ARROWS' and name.startswith(('arrow-','arrows-','caret-')): continue
        if re.match(r'^(number|numpad|text-align|dice|cell-signal|battery|wifi|smiley|clock-countdown)-',name):continue
        svg=read("assets/fill/"+name+"-fill.svg")
        shapes.setdefault(svg,(name.replace('-',' ').capitalize(),groups[cat].title()))
    print(len(shapes))
    if len(shapes)>=751:
        (out/'Phosphor.LICENSE').write_bytes(read('LICENSE'))
        (out/'symbols.json').write_text(json.dumps(list(shapes.values()),separators=(',',':')),encoding='utf8')
        blobs=[zlib.compress(b,9) for b in shapes]
        offset=[4*(len(blobs)+1)]
        for b in blobs: offset.append(offset[-1]+len(b))
        (out/'symbols.bin').write_bytes(struct.pack('<'+'I'*len(offset),*offset)+b''.join(blobs))

