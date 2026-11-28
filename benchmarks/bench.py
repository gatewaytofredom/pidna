from __future__ import annotations

import statistics
import time

import pidna

try:
    import idna
except ImportError:
    idna = None  # type: ignore[assignment]

ASCII_SMALL = "api.github.com"
ASCII_MEDIUM = "us-east-1.elb.amazonaws.com"
ASCII_LONG = ".".join(["sub-domain-label-01"] * 8) + ".example.com"
UNICODE_SMALL = "münchen.de"
UNICODE_MIXED = "例え.jp"
PUNYCODE_MIXED = "xn--mnchen-3ya.de"


def bench_fn(fn: object, iterations: int) -> float:
    assert callable(fn)
    # Warmup
    for _ in range(min(500, iterations // 10)):
        fn()
    times: list[float] = []
    for _ in range(5):
        t0 = time.perf_counter()
        for _ in range(iterations):
            fn()
        t1 = time.perf_counter()
        times.append(t1 - t0)
    return statistics.median(times)


def main() -> None:
    cases: list[tuple[str, int, object, object]] = [
        (
            "encode_ascii_small",
            50_000,
            lambda: pidna.encode(ASCII_SMALL),
            (lambda: idna.encode(ASCII_SMALL)) if idna else None,
        ),
        (
            "encode_ascii_uts46",
            50_000,
            lambda: pidna.encode("API.GitHub.COM", uts46=True),
            (lambda: idna.encode("API.GitHub.COM", uts46=True)) if idna else None,
        ),
        (
            "encode_ascii_long",
            20_000,
            lambda: pidna.encode(ASCII_LONG),
            (lambda: idna.encode(ASCII_LONG)) if idna else None,
        ),
        (
            "encode_unicode_uts46",
            20_000,
            lambda: pidna.encode(UNICODE_SMALL, uts46=True),
            (lambda: idna.encode(UNICODE_SMALL, uts46=True)) if idna else None,
        ),
        (
            "encode_cjk",
            20_000,
            lambda: pidna.encode(UNICODE_MIXED),
            (lambda: idna.encode(UNICODE_MIXED)) if idna else None,
        ),
        (
            "decode_ascii_small",
            50_000,
            lambda: pidna.decode(ASCII_SMALL),
            (lambda: idna.decode(ASCII_SMALL)) if idna else None,
        ),
        (
            "decode_punycode",
            20_000,
            lambda: pidna.decode(PUNYCODE_MIXED),
            (lambda: idna.decode(PUNYCODE_MIXED)) if idna else None,
        ),
    ]

    print(f"{'Benchmark':24s} {'pidna (ms)':>12s} {'idna (ms)':>12s} {'Speedup':>10s}")
    print("-" * 62)
    for name, iters, p_fn, i_fn in cases:
        p_ms = bench_fn(p_fn, iters) * 1000.0
        if i_fn is not None:
            i_ms = bench_fn(i_fn, iters) * 1000.0
            speedup = f"{i_ms / p_ms:.2f}x"
            i_str = f"{i_ms:.3f}"
        else:
            i_str = "N/A"
            speedup = "N/A"
        print(f"{name:24s} {p_ms:12.3f} {i_str:>12s} {speedup:>10s}")


if __name__ == "__main__":
    main()
