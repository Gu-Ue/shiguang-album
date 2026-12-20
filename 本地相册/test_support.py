"""Only synthetic tests import this. No HEIF or RAW files are used."""
import importlib.util
import sys
from types import ModuleType

if 'pillow_heif' not in sys.modules and importlib.util.find_spec('pillow_heif') is None:
    heif = ModuleType('pillow_heif')
    heif.register_heif_opener = lambda: None
    sys.modules['pillow_heif'] = heif
