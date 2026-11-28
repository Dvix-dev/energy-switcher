"""Genera el icono de Energy Switcher: baldosa oscura con rayo esmeralda.

Produce assets/icon.ico (icono del ejecutable y de la bandeja) y
assets/icon_256.rgba (pixeles RGBA crudos para la ventana).
"""

from PIL import Image, ImageDraw, ImageFilter

S = 1024
ACCENT_LIGHT = (0xE8, 0xFF, 0xF5)
ACCENT_DARK = (0x11, 0x9E, 0x66)
ACCENT = (0x2A, 0xE0, 0x9A)
TILE_TOP = (0x0D, 0x17, 0x14)
TILE_BOTTOM = (0x04, 0x06, 0x0A)

# Rayo ancho (silueta tipo "zap") para que se lea a 16 px.
BOLT = [(237, 591), (600, 210), (521, 447), (787, 440), (413, 814), (492, 577)]


def vertical_gradient(size, top, bottom):
    image = Image.new("RGB", (size, size))
    draw = ImageDraw.Draw(image)
    for y in range(size):
        t = y / (size - 1)
        color = tuple(int(top[i] + (bottom[i] - top[i]) * t) for i in range(3))
        draw.line([(0, y), (size, y)], fill=color)
    return image


def rounded_mask(size, radius):
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, size - 1, size - 1], radius=radius, fill=255)
    return mask


def build():
    tile_mask = rounded_mask(S, 232)

    # Fondo de la baldosa + resplandor esmeralda
    base = vertical_gradient(S, TILE_TOP, TILE_BOTTOM).convert("RGBA")

    glow_mask = Image.new("L", (S, S), 0)
    glow_draw = ImageDraw.Draw(glow_mask)
    cx, cy, radius = 512, 470, 400
    for step in range(radius, 0, -2):
        alpha = int(52 * (1 - step / radius) ** 1.5)
        glow_draw.ellipse([cx - step, cy - step, cx + step, cy + step], fill=alpha)
    glow = Image.new("RGBA", (S, S), ACCENT + (0,))
    glow.putalpha(glow_mask)
    base = Image.alpha_composite(base, glow)

    # Brillo superior suave
    highlight = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(highlight).ellipse([-180, -560, S + 180, 250], fill=(140, 220, 190, 26))
    base = Image.alpha_composite(base, highlight)

    # Rayo
    bolt_mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(bolt_mask).polygon(BOLT, fill=255)

    bolt_shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    bolt_shadow.paste(Image.new("RGBA", (S, S), (0, 0, 0, 120)), (0, 0), bolt_mask)
    bolt_shadow = bolt_shadow.filter(ImageFilter.GaussianBlur(18))
    base = Image.alpha_composite(base, bolt_shadow)

    bolt_glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    bolt_glow.paste(Image.new("RGBA", (S, S), ACCENT + (120,)), (0, 0), bolt_mask)
    bolt_glow = bolt_glow.filter(ImageFilter.GaussianBlur(22))
    base = Image.alpha_composite(base, bolt_glow)

    bolt_gradient = vertical_gradient(S, ACCENT_LIGHT, ACCENT_DARK).convert("RGBA")
    bolt = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    bolt.paste(bolt_gradient, (0, 0), bolt_mask)
    base = Image.alpha_composite(base, bolt)

    # Borde interior y recorte redondeado
    border = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(border).rounded_rectangle(
        [5, 5, S - 6, S - 6], radius=228, outline=(0x53, 0x8F, 0x79, 135), width=8
    )
    base = Image.alpha_composite(base, border)

    icon = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    icon.paste(base, (0, 0), tile_mask)
    return icon


def main():
    icon = build()
    icon.resize((256, 256), Image.LANCZOS).save("assets/icon.png")
    icon.resize((256, 256), Image.LANCZOS).tobytes()  # sanity

    with open("assets/icon_256.rgba", "wb") as handle:
        handle.write(icon.resize((256, 256), Image.LANCZOS).tobytes())

    sizes = [16, 24, 32, 40, 48, 64, 96, 128]
    icon.save(
        "assets/icon.ico",
        format="ICO",
        sizes=[(size, size) for size in sizes],
    )
    print("icono generado:", "assets/icon.ico", "assets/icon.png", "assets/icon_256.rgba")


if __name__ == "__main__":
    main()
