"""Render the Windows installer images from the logos in assets/brand.

Writes, next to this file:
  grizzly.ico              icon of setup.exe and of the uninstaller (16 to 256 px)
  wizard-<w>x<h>.bmp       large image on the welcome and finish pages
  wizard-small-<w>x<h>.bmp small image at the top of the other pages

Needs Python 3 with cairosvg and Pillow:
  pip install cairosvg pillow
  python3 installer/windows/assets/render.py
"""

import io
import pathlib
import re

import cairosvg
from PIL import Image

HERE = pathlib.Path(__file__).resolve().parent
BRAND = HERE.parents[2] / "assets" / "brand"

ICON_SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
# Sizes Inno Setup picks from for 100%, 125%, 150%, 175% and 200% scaling.
WIZARD_SIZES = [(164, 314), (192, 386), (246, 459), (273, 556), (328, 604)]
SMALL_SIZES = [(55, 55), (64, 68), (83, 80), (92, 97), (110, 106), (119, 123), (138, 140)]
# Part of the 1024 x 1024 logo that holds the emblem and the name.
LOGO_LEFT, LOGO_WIDTH, LOGO_MIDDLE = 150, 724, 512


def png(svg: str, width: int, height: int) -> Image.Image:
    data = cairosvg.svg2png(bytestring=svg.encode(), output_width=width, output_height=height)
    return Image.open(io.BytesIO(data)).convert("RGBA")


def on_white(image: Image.Image) -> Image.Image:
    background = Image.new("RGBA", image.size, "white")
    return Image.alpha_composite(background, image).convert("RGB")


def tall_logo(logo: str, width: int, height: int) -> Image.Image:
    """The logo on its own background, cut to the shape of the wizard image."""
    view_height = LOGO_WIDTH * height / width
    top = LOGO_MIDDLE - view_height / 2
    # Stretch the background square so it covers the whole tall view.
    logo = logo.replace(
        '<rect width="1024" height="1024"',
        f'<rect x="0" y="{top:.1f}" width="1024" height="{view_height:.1f}"',
    )
    logo = re.sub(
        r'viewBox="[^"]*" width="[^"]*" height="[^"]*"',
        f'viewBox="{LOGO_LEFT} {top:.1f} {LOGO_WIDTH} {view_height:.1f}" '
        f'width="{width}" height="{height}"',
        logo,
        count=1,
    )
    return png(logo, width, height).convert("RGB")


def main() -> None:
    icon = (BRAND / "grizzly-icon.svg").read_text(encoding="utf-8")
    logo = (BRAND / "grizzly-logo-aurora.svg").read_text(encoding="utf-8")

    images = [png(icon, size, size) for size in ICON_SIZES]
    images[-1].save(
        HERE / "grizzly.ico",
        sizes=[(size, size) for size in ICON_SIZES],
        append_images=images[:-1],
    )

    for width, height in WIZARD_SIZES:
        tall_logo(logo, width, height).save(HERE / f"wizard-{width}x{height}.bmp")

    for width, height in SMALL_SIZES:
        side = min(width, height)
        canvas = Image.new("RGBA", (width, height), "white")
        mark = png(icon, side, side)
        canvas.alpha_composite(mark, ((width - side) // 2, (height - side) // 2))
        on_white(canvas).save(HERE / f"wizard-small-{width}x{height}.bmp")


if __name__ == "__main__":
    main()
