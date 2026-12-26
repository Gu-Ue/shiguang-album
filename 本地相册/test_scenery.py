"""Synthetic checks. The model is optional and never needed during these tests."""
import unittest

from PIL import Image, ImageChops
from scenery import crisp, landscape


class SceneTests(unittest.TestCase):
    def test_separable_range_matches_rank_filters_including_edges(self):
        from PIL import ImageFilter
        import numpy as np
        from scenery import _contrast

        for size in ((1, 1), (2, 9), (53, 41), (448, 448)):
            y = Image.effect_noise(size, 90)
            expected = ImageChops.subtract(y.filter(ImageFilter.MaxFilter(5)),
                                           y.filter(ImageFilter.MinFilter(5)))
            np.testing.assert_array_equal(_contrast(y), np.asarray(expected))

    def test_no_detail_in_flat_sky(self):
        rgb = Image.new("RGB", (51, 29), "#6bb1de")
        guessed = Image.effect_noise((102, 58), 100).convert("RGB")
        for strength in ("balanced", "strong"):
            self.assertIsNone(ImageChops.difference(landscape(rgb, guessed, strength),
                                                     rgb.resize(guessed.size)).getbbox())

    def test_bounds_and_colour(self):
        rgb = Image.merge("RGB", [Image.effect_noise((89, 61), 76) for _ in range(3)])
        original = rgb.tobytes()
        guess = Image.effect_noise((178, 122), 90).convert("RGB")
        base = rgb.resize(guess.size, Image.Resampling.BICUBIC)
        for strength, cap in [("balanced", 19), ("strong", 42)]:
            result = landscape(rgb, guess, strength)
            self.assertEqual(result.size, base.size)
            largest = 0
            for x, y in zip(base.getdata(), result.getdata()):
                diff = [a - b for a, b in zip(x, y)]
                self.assertEqual(len(set(diff)), 1)
                largest = max(largest, abs(diff[0]))
            self.assertTrue(0 < largest <= cap)
        self.assertEqual(rgb.tobytes(), original)

    def test_invalid_alignment_and_mode(self):
        rgb = Image.new("RGB", (18, 23))
        with self.assertRaises(ValueError):
            landscape(rgb, rgb)
        with self.assertRaises(ValueError):
            landscape(rgb, crisp(rgb), "invalid")
        with self.assertRaises(ValueError):
            landscape(rgb, crisp(rgb).convert("L"))

    def test_fallback_and_identity(self):
        im = Image.effect_noise((75, 47), 24).convert("RGB")
        base = im.resize((150, 94), Image.Resampling.BICUBIC)
        self.assertEqual(crisp(im).size, base.size)
        self.assertEqual(landscape(im, base).tobytes(), base.tobytes())


if __name__ == "__main__":
    unittest.main()
