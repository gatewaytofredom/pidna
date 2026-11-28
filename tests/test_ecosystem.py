from __future__ import annotations

import idna
import pidna
import pytest

ECOSYSTEM_DOMAINS = [
    "api.github.com",
    "localhost",
    "example.com.",
    "münchen.de",
    "bücher.example",
    "straße.de",
    "пример.рф",
    "例え.jp",
    "مثال.إختبار",
    "שלום.ישראל",
    "sub\u3002domain\uff0eexample\uff61com",
    "API.GitHub.COM",
    "my-service-01.us-west-2.amazonaws.com",
    "127.0.0.1",
]


@pytest.mark.parametrize("domain", ECOSYSTEM_DOMAINS)
@pytest.mark.parametrize("uts46", [False, True])
def test_ecosystem_roundtrip(domain: str, uts46: bool) -> None:
    expected = idna.encode(domain, uts46=uts46)
    actual = pidna.encode(domain, uts46=uts46)
    assert actual == expected
    assert pidna.decode(actual) == idna.decode(expected)


def test_ecosystem_email_validator_bidi_repr() -> None:
    for bad in ["1", "2", "3"]:
        with pytest.raises(idna.IDNABidiError) as exp:
            idna.check_bidi(bad, check_ltr=True)
        with pytest.raises(pidna.IDNABidiError) as act:
            pidna.check_bidi(bad, check_ltr=True)
        assert str(act.value) == str(exp.value)


def test_ecosystem_urllib3_surrogate_raises_idna_error() -> None:
    for s in ["\ud800", "\udc00"]:
        with pytest.raises(pidna.IDNAError):
            pidna.encode(s, strict=True, std3_rules=True)
