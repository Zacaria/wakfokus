"""Regression tests for relative-chroma head shading and compositing."""
import unittest

import numpy as np
from PIL import Image

import build


def triple(rgb):
    normal = np.empty((1, len(rgb), 4), dtype=np.uint8)
    normal[0, :, :3] = rgb
    normal[..., 3] = 255
    skin_black = normal.copy()
    skin_black[..., :3] = 0
    return tuple(Image.fromarray(a) for a in (normal, normal.copy(), skin_black))


class RelativeChromaTest(unittest.TestCase):
    def test_blush_keeps_red_on_default_and_brown_skin(self):
        rest = triple([(160, 120, 100), (160, 120, 100)])
        reference = build.refs(rest)
        blush = triple([(160, 120, 100), (160, 65, 50)])
        rows = build.layers(blush, reference, lambda im: im)
        shading = np.array(rows[2])[0]
        self.assertAlmostEqual(int(shading[0, 0]), int(shading[0, 1]), delta=1)
        self.assertGreater(int(shading[1, 0]), int(shading[1, 1]))
        for colour in ('#e0b090', '#8d5524'):
            pixels = np.array(build.composite(rows, None, colour))[0, :, :3].astype(float)
            # Red is retained while green/blue are reduced relative to rest.
            self.assertGreater(pixels[1, 0] / max(1, pixels[1, 1]),
                               pixels[0, 0] / max(1, pixels[0, 1]))

    def test_strong_effect_is_preserved_in_base(self):
        rest = triple([(160, 120, 100), (160, 120, 100)])
        blush = triple([(160, 120, 100), (160, 65, 50)])
        original = Image.fromarray(np.array([[[160, 120, 100, 255], [210, 80, 75, 255]]], dtype=np.uint8))
        rows = build.layers(blush, build.refs(rest), lambda im: im, original)
        self.assertEqual(np.array(rows[0])[0, 0, 3], 0)
        self.assertEqual(np.array(rows[2])[0, 1, 3], 0)
        for colour in ('#e0b090', '#8d5524'):
            pixel = np.array(build.composite(rows, None, colour))[0, 1]
            np.testing.assert_array_equal(pixel, [210, 80, 75, 255])

    def test_default_colour_recovers_tinted_rest(self):
        rest = triple([(100, 120, 140), (150, 180, 210)])
        reference = build.refs(rest)
        tinted = Image.fromarray(np.array([[[80, 90, 100, 255], [120, 135, 150, 255]]], dtype=np.uint8))
        colour = build.colours(rest, tinted, reference)[1]
        result = np.array(build.composite(build.layers(rest, reference, lambda im: im), None, colour))
        np.testing.assert_allclose(result[0, :, :3], np.array(tinted)[0, :, :3], atol=2)


if __name__ == '__main__':
    unittest.main()
