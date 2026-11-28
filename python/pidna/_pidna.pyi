from collections.abc import Sequence

def _register_errors(
    idna_error: type[UnicodeError],
    bidi_error: type[UnicodeError],
    invalid_cp: type[UnicodeError],
    invalid_ctx: type[UnicodeError],
) -> None: ...
def valid_label_length(label: bytes | bytearray | str) -> bool: ...
def valid_string_length(domain: bytes | bytearray | str, trailing_dot: bool) -> bool: ...
def check_bidi(label: str, check_ltr: bool = False) -> bool: ...
def check_initial_combiner(label: str) -> bool: ...
def check_hyphen_ok(label: str) -> bool: ...
def check_nfc(label: str) -> None: ...
def valid_contextj(label: str, pos: int) -> bool: ...
def valid_contexto(label: str, pos: int, exception: bool = False) -> bool: ...
def check_label(label: str | bytes | bytearray) -> None: ...
def alabel(label: str) -> bytes: ...
def ulabel(label: str | bytes | bytearray) -> str: ...
def uts46_remap(domain: str, std3_rules: bool = True, transitional: bool = False) -> str: ...
def encode(
    s: str | bytes | bytearray,
    strict: bool = False,
    uts46: bool = False,
    std3_rules: bool = False,
    transitional: bool = False,
) -> bytes: ...
def decode(
    s: str | bytes | bytearray,
    strict: bool = False,
    uts46: bool = False,
    std3_rules: bool = False,
    display: bool = False,
) -> str: ...
def intranges_contain(int_: int, ranges: Sequence[int]) -> bool: ...

__all__ = [
    "_register_errors",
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
