import json
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image
from psd_tools import PSDImage
from psd_tools.api.layers import PixelLayer


def verify(executable):
    with tempfile.TemporaryDirectory(prefix="attemplate-psd-smoke-") as directory:
        root = Path(directory)
        source = root / "controlled.psd"
        psd = PSDImage.new("RGB", (101, 55), color=(255, 255, 255))
        layer = PixelLayer.frompil(
            Image.new("RGB", (101, 55), (255, 0, 0)),
            psd,
            layer_name="Controlled image",
        )
        psd.append(layer)
        psd.save(source)
        result = subprocess.run(
            [str(executable), "--psd", str(source), "--output-dir", str(root / "outputs")],
            check=False,
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=60,
        )
        if result.returncode:
            raise RuntimeError(f"PSD bridge failed: {result.stderr.strip()}")
        project = json.loads(result.stdout)
        assert (project["canvasWidth"], project["canvasHeight"]) == (101, 55)
        assert len(project["layers"]) == 1
        assert project["layers"][0]["type"] == "image"
        assert project["assets"] and Path(project["previewPath"]).is_file()
        print("Packaged PSD bridge imported the controlled RGB/8 image layer")


if __name__ == "__main__":
    verify(Path(sys.argv[1]).resolve())
