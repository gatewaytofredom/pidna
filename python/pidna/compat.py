from __future__ import annotations

from pidna.core import decode, encode


def ToASCII(label: str) -> bytes:
    return encode(label)


def ToUnicode(label: bytes | bytearray) -> str:
    return decode(label)


def nameprep(s: object) -> None:
    raise NotImplementedError("IDNA 2008 does not utilise nameprep protocol")
