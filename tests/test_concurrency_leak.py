from __future__ import annotations

import concurrent.futures
import tracemalloc

import pidna


def _worker(tid: int) -> None:
    domains = [
        "api.github.com",
        "münchen.de",
        "例え.jp",
        "xn--mnchen-3ya.de",
        "sub-domain.example.org",
        f"worker-{tid}.example.com",
    ]
    for _ in range(250):
        for d in domains:
            enc = pidna.encode(d, uts46=True)
            dec = pidna.decode(enc)
            assert isinstance(dec, str)


def test_concurrency_8_threads() -> None:
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        futures = [pool.submit(_worker, i) for i in range(8)]
        for fut in futures:
            fut.result()


def test_tracemalloc_no_leak_20k() -> None:
    # Warmup
    for _ in range(200):
        pidna.encode("api.github.com", uts46=True)
        pidna.encode("münchen.de", uts46=True)
        pidna.decode(b"xn--mnchen-3ya.de")

    tracemalloc.start()
    snap1 = tracemalloc.take_snapshot()
    for _ in range(20_000):
        pidna.encode("api.github.com", uts46=True)
        pidna.encode("münchen.de", uts46=True)
        pidna.decode(b"xn--mnchen-3ya.de")
    snap2 = tracemalloc.take_snapshot()
    tracemalloc.stop()

    diffs = snap2.compare_to(snap1, "lineno")
    total_growth = sum(d.size_diff for d in diffs if d.size_diff > 0)
    assert total_growth < 256 * 1024, f"Unexpected memory growth: {total_growth} bytes"
