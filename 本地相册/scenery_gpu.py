"""Windows adapter detection. Used only in the disposable enhancement worker."""
import ctypes as ct
import os
from pathlib import Path
import uuid


RUNTIME_DIR = Path(__file__).resolve().parent / "增强依赖"


def _discrete(ptr):
    # Exclude integrated adapters even if firmware reserves a large UMA segment.
    device = ct.c_void_p()
    create = ct.WinDLL("d3d12.dll", winmode=0x800).D3D12CreateDevice
    create.argtypes = [ct.c_void_p, ct.c_uint, ct.c_void_p, ct.POINTER(ct.c_void_p)]
    create.restype = ct.c_long
    iid = uuid.UUID("189819f1-1db6-4b57-be54-1821339b85f7").bytes_le  # ID3D12Device
    if create(ptr, 0xb000, iid, ct.byref(device)) < 0:
        return False
    try:
        arch = (ct.c_uint * 4)()  # NodeIndex, TileBasedRenderer, UMA, CacheCoherentUMA
        check = _method(device, 13, ct.c_uint, ct.c_void_p, ct.c_uint)
        return check(device, 1, ct.byref(arch), ct.sizeof(arch)) >= 0 and not arch[2]
    finally:
        _method(device, 2)(device)


class _Desc(ct.Structure):
    _fields_ = [
        ("name", ct.c_wchar * 128),
        ("vendor", ct.c_uint), ("device", ct.c_uint),
        ("subsystem", ct.c_uint), ("revision", ct.c_uint),
        ("dedicated", ct.c_size_t), ("system", ct.c_size_t), ("shared", ct.c_size_t),
        ("luid", ct.c_uint * 2), ("flags", ct.c_uint),
    ]


def _method(ptr, slot, *args):
    table = ct.cast(ptr, ct.POINTER(ct.POINTER(ct.c_void_p))).contents
    return ct.WINFUNCTYPE(ct.c_long, ct.c_void_p, *args)(table[slot])


def adapters():
    # The DML device id is the DXGI enumeration index, not the CUDA ordinal.
    if os.name != "nt":
        return []
    dxgi = ct.WinDLL("dxgi.dll", winmode=0x800)
    factory = ct.c_void_p()
    iid = uuid.UUID("770aae78-f26f-4dba-a829-253c83d1b387").bytes_le  # IDXGIFactory1
    create = dxgi.CreateDXGIFactory1
    create.argtypes = [ct.c_void_p, ct.POINTER(ct.c_void_p)]
    create.restype = ct.c_long
    if create(iid, ct.byref(factory)) < 0:
        return []
    result = []
    try:
        enum = _method(factory, 12, ct.c_uint, ct.POINTER(ct.c_void_p))  # EnumAdapters1
        for index in range(64):
            ptr = ct.c_void_p()
            if enum(factory, index, ct.byref(ptr)) < 0:
                break
            try:
                desc = _Desc()
                if _method(ptr, 10, ct.POINTER(_Desc))(ptr, ct.byref(desc)) >= 0:
                    if not desc.flags & 3 and desc.dedicated >= 1024**3 and _discrete(ptr):
                        result.append((index, desc.name, desc.dedicated, desc.flags))
            finally:
                _method(ptr, 2)(ptr)
    finally:
        _method(factory, 2)(factory)
    return result


def select_device(rows):
    candidates = [(memory, -index) for index, _, memory, flags in rows
                  if not flags & 3 and memory >= 1024**3]
    return -max(candidates)[1] if candidates else None
