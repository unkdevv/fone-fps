"""Gera o ícone do Fone FPS: fone com a concha esquerda azul e a direita vermelha.

Saídas: assets/icon.ico (exe, vários tamanhos), assets/icon.png (README) e
assets/icon-128.rgba (ícone da janela, em pixels crus para o app não precisar de decodificador).
"""
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).parent
S = 1024  # desenha grande e reduz, para as bordas ficarem lisas

BG = (22, 24, 30, 255)
ORANGE = (255, 140, 40, 255)
BLUE = (70, 150, 255, 255)
RED = (255, 80, 90, 255)

img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
d.rounded_rectangle((0, 0, S - 1, S - 1), radius=230, fill=BG)

# arco do fone
d.arc((200, 170, S - 200, S - 260), start=180, end=360, fill=ORANGE, width=78)
# hastes até as conchas
d.rectangle((200, 430, 278, 560), fill=ORANGE)
d.rectangle((S - 278, 430, S - 200, 560), fill=ORANGE)
# conchas
d.rounded_rectangle((150, 520, 380, 860), radius=90, fill=BLUE)
d.rounded_rectangle((S - 380, 520, S - 150, 860), radius=90, fill=RED)

img.save(HERE / "icon.png")
sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
img.save(HERE / "icon.ico", sizes=[(s, s) for s in sizes])
small = img.resize((128, 128), Image.LANCZOS)
(HERE / "icon-128.rgba").write_bytes(small.tobytes())
print("ok")
