import os, re, subprocess, sys, tempfile
from PIL import Image

AT = {
    "eclipse": ["time=40"],
    "molten": ["time=480"],
    "slick": ["time=72710"],
    "prism": ["time=140"],
    "pearl": ["time=30884"],
    "lacquer": ["time=260"],
    "verde": ["time=600"],
    "afterglow": ["time=40"],
    "rain": ["time=80", "hour=19"],
    "magnet": ["time=60"],
    "dusk": ["time=116"],
    "lagoon": ["time=100"],
    "amber": ["time=116"],
    "orchid": ["time=116"],
}
here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
folder = os.path.join(here, "crates", "compose", "src", "live")
exe = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.join(here, "target", "release", "smooth.exe")
keys = sys.argv[2:] or sorted(f[:-5] for f in os.listdir(folder) if f.endswith(".hlsl") and f not in ("common.hlsl", "main.hlsl"))
with tempfile.TemporaryDirectory() as temp:
    for key in keys:
        for look in ("dark", "light"):
            png = os.path.join(temp, "x.png")
            subprocess.run([exe, "--render", "live", os.path.join(folder, key + ".hlsl"), png, look, *AT.get(key, ["time=3"])], check=True, stdout=subprocess.DEVNULL)
            Image.open(png).convert("RGB").resize((416, 234), Image.LANCZOS).save(os.path.join(folder, f"{key}.{look}.jpg"), quality=84, optimize=True)
        print(key)
