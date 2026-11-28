from collections.abc import Sequence

__version__: str
unicode_version: str

class IDNAError(UnicodeError):
    code: str | None
    text: str | None
    codepoint: int | None
    position: int | None
    def __init__(
        self,
        *args: object,
        code: str | None = None,
        text: str | None = None,
        codepoint: int | None = None,
        position: int | None = None,
    ) -> None: ...

class IDNABidiError(IDNAError): ...
class InvalidCodepoint(IDNAError): ...
class InvalidCodepointContext(IDNAError): ...

def alabel(label: str) -> bytes: ...
def check_bidi(label: str, check_ltr: bool = False) -> bool: ...
def check_hyphen_ok(label: str) -> bool: ...
def check_initial_combiner(label: str) -> bool: ...
def check_label(label: str | bytes | bytearray) -> None: ...
def check_nfc(label: str) -> None: ...
def decode(
    s: str | bytes | bytearray,
    strict: bool = False,
    uts46: bool = False,
    std3_rules: bool = False,
    display: bool = False,
) -> str: ...
def encode(
    s: str | bytes | bytearray,
    strict: bool = False,
    uts46: bool = False,
    std3_rules: bool = False,
    transitional: bool = False,
) -> bytes: ...
def intranges_contain(int_: int, ranges: Sequence[int]) -> bool: ...
def ulabel(label: str | bytes | bytearray) -> str: ...
def uts46_remap(domain: str, std3_rules: bool = True, transitional: bool = False) -> str: ...
def valid_contextj(label: str, pos: int) -> bool: ...
def valid_contexto(label: str, pos: int, exception: bool = False) -> bool: ...
def valid_label_length(label: bytes | bytearray | str) -> bool: ...
def valid_string_length(domain: bytes | bytearray | str, trailing_dot: bool) -> bool: ...

__all__ = [
    "__version__",
    "unicode_version",
    "IDNABidiError",
    "IDNAError",
    "InvalidCodepoint",
    "InvalidCodepointContext",
    "alabel",
    "check_bidi",
    "check_hyphen_ok",
    "check_initial_combiner",
    "check_label",
    "check_nfc",
    "decode",
    "encode",
    "intranges_contain",
    "ulabel",
    "uts46_remap",
    "valid_contextj",
    "valid_contexto",
    "valid_label_length",
    "valid_string_length",
]
