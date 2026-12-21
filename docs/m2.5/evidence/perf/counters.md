# Browser counters

Times in ms, median / nearest-rank p95. Byte counts are per viewport unless specified.

| Adapter | Mode | n | Apply → last submit | Worker total | Encode | Transfer | Decode | Max CPU upload | Worker scene bytes | Geometry + instance bytes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| webgl | m2 | 20 | 45.60 / 47.40 | 2.75 / 4.00 | 0.10 / 0.20 | 26.05 / 28.80 | 0.35 / 0.50 | 0.20 / 0.40 | 48,999.00 / 48,999.00 | 48,816.00 / 48,816.00 |
| webgl | retained | 20 | 45.20 / 47.50 | 1.95 / 2.90 | 0.10 / 0.20 | 27.50 / 30.80 | 0.40 / 0.50 | 0.10 / 0.20 | 49,215.00 / 49,215.00 | 288.00 / 288.00 |
| webgl | uncached | 20 | 45.50 / 46.60 | 2.25 / 2.90 | 0.10 / 0.20 | 26.85 / 28.80 | 0.30 / 0.50 | 0.20 / 0.30 | 49,215.00 / 49,215.00 | 48,960.00 / 48,960.00 |
| webgpu | m2 | 20 | 82.25 / 90.70 | 3.10 / 4.20 | 0.10 / 0.20 | 31.95 / 41.50 | 0.30 / 0.40 | 0.30 / 0.80 | 48,999.00 / 48,999.00 | 48,816.00 / 48,816.00 |
| webgpu | retained | 20 | 77.30 / 90.50 | 2.25 / 3.10 | 0.10 / 0.20 | 33.55 / 38.60 | 0.30 / 0.50 | 0.10 / 0.20 | 49,215.00 / 49,215.00 | 288.00 / 288.00 |
| webgpu | uncached | 20 | 83.40 / 93.00 | 2.55 / 2.90 | 0.10 / 0.20 | 35.95 / 40.60 | 0.30 / 0.40 | 0.30 / 0.70 | 49,215.00 / 49,215.00 | 48,960.00 / 48,960.00 |
| swiftshader | m2 | 20 | 71.10 / 98.70 | 4.65 / 10.80 | 0.10 / 0.20 | 33.80 / 51.50 | 0.40 / 0.60 | 0.40 / 1.10 | 48,999.00 / 48,999.00 | 48,816.00 / 48,816.00 |
| swiftshader | retained | 20 | 74.70 / 97.20 | 4.40 / 7.50 | 0.10 / 0.20 | 36.20 / 60.30 | 0.40 / 2.30 | 0.20 / 0.30 | 49,215.00 / 49,215.00 | 288.00 / 288.00 |
| swiftshader | uncached | 20 | 67.80 / 89.70 | 5.15 / 8.40 | 0.10 / 0.20 | 33.75 / 42.90 | 0.40 / 0.70 | 0.40 / 1.30 | 49,215.00 / 49,215.00 | 48,960.00 / 48,960.00 |

Placement differences per matched pose. Positive means retention was faster.

| Adapter | Control | Pairs | Faster | Apply → submit | Worker | Transfer | Max CPU upload |
| --- | --- | --- | --- | --- | --- | --- | --- |
| webgl | m2 | 20 | 10 | 0.00 / 1.50 | 0.85 / 2.00 | -1.25 / 3.40 | 0.10 / 0.30 |
| webgl | uncached | 20 | 10 | 0.00 / 1.30 | 0.25 / 0.90 | -0.85 / 1.60 | 0.10 / 0.20 |
| webgpu | m2 | 20 | 12 | 2.50 / 44.40 | 0.80 / 2.00 | -1.05 / 17.80 | 0.20 / 0.60 |
| webgpu | uncached | 20 | 13 | 6.35 / 40.00 | -0.10 / 0.80 | 2.50 / 16.40 | 0.20 / 0.50 |
| swiftshader | m2 | 20 | 9 | -5.05 / 38.80 | 1.40 / 5.10 | -1.50 / 23.20 | 0.20 / 0.90 |
| swiftshader | uncached | 20 | 4 | -7.80 / 38.80 | 0.20 / 5.50 | -3.45 / 10.60 | 0.20 / 1.20 |

Contemporaneous memory samples in MiB, first / peak / last. WASM is capacity; heap is a Chromium estimate.

| Build | Phase | n | UI | Worker | Combined WASM | JS heap | Worker mesh capacity | GPU geometry | Of which inactive | Inactive packet capacity |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| m2 | Rack | 122 | 8.312 / 11.625 / 11.625 | 48.000 / 88.312 / 88.312 | 56.312 / 99.938 / 99.938 | 9.723 / 23.129 / 8.799 | 1.915 / 15.272 / 15.272 | — | — | — |
| m2 | Mixed | 160 | 11.625 / 11.625 / 11.625 | 88.312 / 88.312 / 88.312 | 99.938 / 99.938 / 99.938 | 11.209 / 11.439 / 7.153 | 15.272 / 15.272 / 15.272 | — | — | — |
| m2.5 | Rack | 122 | 8.000 / 20.125 / 20.125 | 47.625 / 86.688 / 86.688 | 55.625 / 106.812 / 106.812 | 11.326 / 13.236 / 5.860 | 1.915 / 15.272 / 15.272 | 1.279 / 9.031 / 9.013 | 0.155 / 7.907 / 7.890 | 0.155 / 8.074 / 8.057 |
| m2.5 | Mixed | 160 | 20.125 / 20.125 / 20.125 | 86.688 / 86.688 / 86.688 | 106.812 / 106.812 / 106.812 | 8.323 / 8.946 / 6.410 | 15.272 / 15.272 / 15.272 | 7.985 / 7.985 / 1.531 | 7.907 / 7.907 / 1.322 | 8.074 / 8.074 / 1.320 |

M2.5 single-view rack, median / p95. Scene bytes include serialization metadata.

| Path | n | Scene bytes | Encode | Transfer | Geometry bytes | Instance bytes | Uniform bytes | Hits | Misses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Shared | 40 | 1,203,474.00 / 1,203,474.00 | 1.00 / 1.30 | 0.30 / 0.40 | 1,178,048.00 / 1,178,048.00 | 144.00 / 144.00 | 96.00 / 96.00 | 0.00 / 0.00 | 2.00 / 2.00 |
| One bay | 40 | 1,203,474.00 / 1,203,474.00 | 1.00 / 1.30 | 0.30 / 0.40 | 579,904.00 / 579,904.00 | 144.00 / 144.00 | 96.00 / 96.00 | 1.00 / 1.00 | 1.00 / 1.00 |
| Return | 40 | 1,203,474.00 / 1,203,474.00 | 0.90 / 1.10 | 0.20 / 0.50 | 0.00 / 0.00 | 144.00 / 144.00 | 96.00 / 96.00 | 2.00 / 2.00 | 0.00 / 0.00 |

Cumulative single-view counters after the last edit:

```json
{
  "geometry": {
    "bytes": 81216016,
    "uploads": 1150,
    "allocations": 1150
  },
  "instances": {
    "bytes": 33552,
    "uploads": 466,
    "allocations": 22
  },
  "uniforms": {
    "bytes": 52608,
    "uploads": 548,
    "allocations": 1
  },
  "hits": 236,
  "misses": 230,
  "evictions": 212
}
```

Traffic over the 283 edits, excluding the initial warm navigation and uniforms.

| Build | Scene bytes | Geometry + instance bytes |
| --- | --- | --- |
| m2 | 165539350 | 162474340 |
| m2.5 | 165564460 | 81168152 |

Each paired difference is M2 minus M2.5 in ms. Dispatch includes any debounce.

| Path | Pairs | Faster | End to end | Dispatch | Job | Packet | Decode | After receipt |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| cold | 20 | 20 | 86.75 / 135.10 | 80.30 / 118.70 | -0.85 / 21.80 | 0.80 / 3.90 | -1.10 / 1.10 | 3.90 / 15.50 |
| warm | 20 | 20 | 61.10 / 92.70 | 59.70 / 77.10 | -0.50 / 10.60 | 1.10 / 3.90 | 0.00 / 0.10 | -0.90 / 9.80 |
| one bay | 40 | 35 | 44.50 / 95.20 | 0.10 / 0.60 | 42.60 / 97.70 | 41.10 / 42.30 | -0.50 / -0.10 | -0.10 / 6.90 |
| shared clearance | 40 | 33 | 51.75 / 175.80 | 0.10 / 1.00 | 52.85 / 170.70 | 42.40 / 48.60 | -0.50 / 0.10 | -0.45 / 6.40 |
| return to A | 40 | 40 | 39.55 / 49.00 | 0.10 / 0.40 | 39.85 / 44.10 | 40.20 / 42.20 | -0.50 / 0.10 | 0.00 / 6.50 |
| mixed | 160 | 100 | 0.30 / 16.90 | 0.10 / 0.40 | 0.60 / 14.70 | 0.80 / 5.60 | 0.00 / 0.10 | -0.50 / 5.30 |

Cold no-store gzip-9 responses (bytes); times from navigation except streaming instantiate.

| Build | Route | n | Raw | Compressed | UI WASM gzip | Streaming | Form mounted | Ready |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| m2 | studio | 20 | 44265449 | 11611847 | 4480158 | 107.95 / 125.50 | 249.50 / 293.40 | 752.45 / 909.30 |
| m2 | forms | 20 | 13480499 | 3201332 | 3139700 | 77.25 / 87.40 | 216.30 / 234.40 | 216.30 / 234.40 |
| m2.5 | studio | 20 | 30818597 | 9275356 | 2799712 | 55.50 / 63.80 | 184.40 / 245.80 | 676.40 / 768.30 |
| m2.5 | forms | 20 | 6051908 | 1984821 | 1923177 | 39.75 / 49.60 | 158.55 / 190.90 | 158.55 / 190.90 |

Cold route differences per matched round, M2 minus M2.5 in ms.

| Route | Pairs | Ready sooner | Streaming | Form mounted | Ready |
| --- | --- | --- | --- | --- | --- |
| studio | 20 | 19 | 54.15 / 73.50 | 68.20 / 114.30 | 84.45 / 263.70 |
| forms | 20 | 20 | 36.25 / 51.10 | 46.10 / 67.70 | 46.10 / 67.70 |
