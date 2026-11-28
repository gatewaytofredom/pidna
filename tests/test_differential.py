from __future__ import annotations

import idna
import pidna
from hypothesis import given, settings
from hypothesis import strategies as st


def _exc_type_name(exc: BaseException) -> str:
    return type(exc).__name__


@given(
    s=st.text(min_size=0, max_size=80),
    strict=st.booleans(),
    uts46=st.booleans(),
    std3_rules=st.booleans(),
)
@settings(max_examples=400, deadline=None)
def test_differential_encode(s: str, strict: bool, uts46: bool, std3_rules: bool) -> None:
    try:
        expected = idna.encode(s, strict=strict, uts46=uts46, std3_rules=std3_rules)
        expected_err = None
    except idna.IDNAError as e:
        expected = None
        expected_err = _exc_type_name(e)

    try:
        actual = pidna.encode(s, strict=strict, uts46=uts46, std3_rules=std3_rules)
        actual_err = None
    except pidna.IDNAError as e:
        actual = None
        actual_err = _exc_type_name(e)

    assert actual_err == expected_err, f"s={s!r} strict={strict} uts46={uts46} std3={std3_rules}"
    assert actual == expected


@given(
    s=st.text(min_size=0, max_size=80),
    strict=st.booleans(),
    uts46=st.booleans(),
    std3_rules=st.booleans(),
    display=st.booleans(),
)
@settings(max_examples=400, deadline=None)
def test_differential_decode(s: str, strict: bool, uts46: bool, std3_rules: bool, display: bool) -> None:
    try:
        expected = idna.decode(s, strict=strict, uts46=uts46, std3_rules=std3_rules, display=display)
        expected_err = None
    except idna.IDNAError as e:
        expected = None
        expected_err = _exc_type_name(e)

    try:
        actual = pidna.decode(s, strict=strict, uts46=uts46, std3_rules=std3_rules, display=display)
        actual_err = None
    except pidna.IDNAError as e:
        actual = None
        actual_err = _exc_type_name(e)

    assert actual_err == expected_err, f"s={s!r} strict={strict} uts46={uts46} std3={std3_rules} display={display}"
    assert actual == expected


@given(
    domain=st.text(
        alphabet=st.characters(
            blacklist_categories=("Cs",),
            min_codepoint=0,
            max_codepoint=0x10FFFF,
        ),
        min_size=0,
        max_size=60,
    ),
    std3_rules=st.booleans(),
)
@settings(max_examples=400, deadline=None)
def test_differential_uts46_remap(domain: str, std3_rules: bool) -> None:
    try:
        expected = idna.uts46_remap(domain, std3_rules=std3_rules)
        expected_err = None
    except idna.IDNAError as e:
        expected = None
        expected_err = _exc_type_name(e)

    try:
        actual = pidna.uts46_remap(domain, std3_rules=std3_rules)
        actual_err = None
    except pidna.IDNAError as e:
        actual = None
        actual_err = _exc_type_name(e)

    assert actual_err == expected_err, f"domain={domain!r} std3={std3_rules}"
    assert actual == expected


@given(label=st.text(min_size=1, max_size=64))
@settings(max_examples=300, deadline=None)
def test_differential_alabel_ulabel(label: str) -> None:
    try:
        expected_a = idna.alabel(label)
        expected_a_err = None
    except idna.IDNAError as e:
        expected_a = None
        expected_a_err = _exc_type_name(e)

    try:
        actual_a = pidna.alabel(label)
        actual_a_err = None
    except pidna.IDNAError as e:
        actual_a = None
        actual_a_err = _exc_type_name(e)

    assert actual_a_err == expected_a_err, f"alabel({label!r})"
    assert actual_a == expected_a

    if actual_a is not None:
        assert pidna.ulabel(actual_a) == idna.ulabel(actual_a)


@given(
    s=st.from_regex(r"[a-z0-9\-\.]{1,50}", fullmatch=True),
    uts46=st.booleans(),
)
@settings(max_examples=300, deadline=None)
def test_differential_ascii_ldh_domains(s: str, uts46: bool) -> None:
    try:
        expected = idna.encode(s, uts46=uts46)
        expected_err = None
    except idna.IDNAError as e:
        expected = None
        expected_err = _exc_type_name(e)

    try:
        actual = pidna.encode(s, uts46=uts46)
        actual_err = None
    except pidna.IDNAError as e:
        actual = None
        actual_err = _exc_type_name(e)

    assert actual_err == expected_err, f"s={s!r} uts46={uts46}"
    assert actual == expected
