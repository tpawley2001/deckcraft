"""Build the variable-font test fixture: DeckCraft Var (contributor-original, CC0-1.0).

Usage: python make_variable_font.py variable-wght.ttf  (needs fontTools)

One file, typographic family "DeckCraft Var" (name IDs 1/2 "DeckCraft Var"/"Regular"), a `wght`
axis 100..900 (default 400) and named instances Thin (100), Regular (400), Medium (500),
SemiBold (600) and ExtraBold (800). Glyphs: .notdef and a square for "A" (no variations).
"""
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def square():
    pen = TTGlyphPen(None)
    pen.moveTo((100, 0))
    pen.lineTo((100, 700))
    pen.lineTo((600, 700))
    pen.lineTo((600, 0))
    pen.closePath()
    return pen.glyph()


fb = FontBuilder(1000, isTTF=True)
fb.setupGlyphOrder([".notdef", "A"])
fb.setupCharacterMap({ord("A"): "A"})
fb.setupGlyf({".notdef": TTGlyphPen(None).glyph(), "A": square()})
fb.setupHorizontalMetrics({".notdef": (500, 0), "A": (700, 100)})
fb.setupHorizontalHeader(ascent=800, descent=-200)
fb.setupNameTable({"familyName": "DeckCraft Var", "styleName": "Regular"})
fb.setupOS2(usWeightClass=400, sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
fb.setupPost()
fb.setupFvar(
    [("wght", 100, 400, 900, "Weight")],
    [
        {"stylename": "Thin", "location": {"wght": 100}},
        {"stylename": "Regular", "location": {"wght": 400}},
        {"stylename": "Medium", "location": {"wght": 500}},
        {"stylename": "SemiBold", "location": {"wght": 600}},
        {"stylename": "ExtraBold", "location": {"wght": 800}},
    ],
)
fb.setupGvar({})
fb.save(sys.argv[1])
