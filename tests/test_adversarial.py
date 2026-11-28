from __future__ import annotations

import codecs
import warnings

import idna
import pidna
import pidna.codec  # noqa: F401
import pidna.compat
import pytest


def test_exception_hierarchy() -> None:
    assert issubclass(pidna.IDNAError, UnicodeError)
    assert issubclass(pidna.IDNABidiError, pidna.IDNAError)
    assert issubclass(pidna.InvalidCodepoint, pidna.IDNAError)
    assert issubclass(pidna.InvalidCodepointContext, pidna.IDNAError)


def test_input_types_bytes_bytearray() -> None:
    assert pidna.encode(b"example.com") == b"example.com"
    assert pidna.encode(bytearray(b"example.com")) == b"example.com"
    assert pidna.decode(b"xn--mnchen-3ya.de") == "münchen.de"
    assert pidna.decode(bytearray(b"xn--mnchen-3ya.de")) == "münchen.de"

    with pytest.raises(pidna.IDNAError):
        pidna.encode(b"\xff\xfe")
    with pytest.raises(pidna.IDNAError):
        pidna.decode(b"\xff\xfe")
    with pytest.raises(pidna.IDNAError):
        pidna.check_label(b"\xff\xfe")


def test_dos_length_limits() -> None:
    too_long = "a" * 1025
    with pytest.raises(pidna.IDNAError) as exc:
        pidna.encode(too_long)
    assert exc.value.code == "input_too_long"

    with pytest.raises(pidna.IDNAError) as exc2:
        pidna.decode(too_long)
    assert exc2.value.code == "input_too_long"

    assert pidna.valid_label_length("a" * 63) is True
    assert pidna.valid_label_length("a" * 64) is False
    assert pidna.valid_string_length("a" * 253, False) is True
    assert pidna.valid_string_length("a" * 254, False) is False
    assert pidna.valid_string_length("a" * 254, True) is True


def test_control_bytes_and_lone_surrogates() -> None:
    for bad in ["\x00", "a\x00b.com", "a\x1fb.com"]:
        with pytest.raises(pidna.IDNAError):
            pidna.encode(bad)
        with pytest.raises(pidna.IDNAError):
            pidna.encode(bad, uts46=True, std3_rules=True)

    with pytest.raises(pidna.InvalidCodepoint):
        pidna.encode("\ud800")


def test_non_canonical_alabel_and_display() -> None:
    with pytest.raises(pidna.IDNAError) as exc:
        pidna.ulabel(b"xn---bbk")
    assert exc.value.code == "non_canonical_alabel"

    assert pidna.decode("xn---bbk.example", display=True) == "xn---bbk.example"
    with pytest.raises(pidna.IDNAError):
        pidna.decode("xn---bbk.example", display=False)


def test_transitional_deprecation_warning() -> None:
    with warnings.catch_warnings(record=True) as w:
        warnings.simplefilter("always")
        res = pidna.encode("straße.de", uts46=True, transitional=True)
        assert res == idna.encode("straße.de", uts46=True)
        assert any(issubclass(x.category, DeprecationWarning) for x in w)


def test_codec_and_compat() -> None:
    enc = codecs.encode("münchen.de", "idna2008")
    assert enc == b"xn--mnchen-3ya.de"
    dec = codecs.decode(enc, "idna2008")
    assert dec == "münchen.de"

    assert pidna.compat.ToASCII("münchen.de") == b"xn--mnchen-3ya.de"
    assert pidna.compat.ToUnicode(b"xn--mnchen-3ya.de") == "münchen.de"
    with pytest.raises(NotImplementedError):
        pidna.compat.nameprep("test")


def test_error_attributes() -> None:
    with pytest.raises(pidna.InvalidCodepoint) as exc:
        pidna.encode("foo!bar.com", uts46=True, std3_rules=True)
    assert exc.value.code == "uts46_std3"
    assert exc.value.codepoint == ord("!")
    assert exc.value.position == 4
    assert exc.value.text == "foo!bar.com"
