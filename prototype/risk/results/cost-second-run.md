# Cost of the always-on checks

- Machine: Intel(R) Xeon(R) Processor @ 2.30GHz, 4 logical processors
- System: Linux 6.18.44-fc-v1607
- C compiler: Ubuntu clang version 18.1.3 (1ubuntu1), flags `-std=c11 -g -O2` for both versions
- Grizzly compiler: commit 7510d6d (`grizzly build` with `GRIZZLY_CFLAGS=-O2`)
- Runs: 30 per version, the three versions alternating; time is the median with the interquartile range, in milliseconds, including process start

| Program | Work | Grizzly ms | Cold trap ms | C ms | Ratio | Cold trap ratio | Grizzly .text | C .text | Size ratio |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| hailstone | Chapter 3: steps of every start below 1,000,000 | 271.2 (263.1–274.6) | 203.3 (198.5–207.9) | 136.0 (135.0–138.0) | 1.99 | 1.50 | 1083 | 392 | 2.76 |
| probe | Chapter 5: 2,000,000 command lines | 117.1 (115.5–120.5) | 116.2 (113.9–118.5) | 80.5 (79.1–82.4) | 1.45 | 1.44 | 1404 | 710 | 1.98 |
| ring_buffer | Chapter 7: 100,000,000 rounds | 346.3 (342.6–350.0) | 148.8 (147.5–149.6) | 142.4 (140.9–155.5) | 2.43 | 1.04 | 1599 | 562 | 2.85 |
| loop_proven | index proven in range | 200.3 (197.3–201.4) | 199.9 (198.3–201.1) | 200.6 (198.9–201.4) | 1.00 | 1.00 | 1103 | 556 | 1.98 |
| loop_runtime | index read at run time | 415.2 (408.9–423.0) | 414.3 (407.9–422.9) | 396.8 (391.5–408.2) | 1.05 | 1.04 | 1206 | 524 | 2.30 |

Checks left in the generated C, by kind (call sites in the program's own code, runtime excluded):

| Program | bounds | overflow | div | convert | shift | unchecked accesses |
| --- | --- | --- | --- | --- | --- | --- |
| hailstone | 0 | 3 | 2 | 0 | 0 | 0 |
| probe | 4 | 3 | 0 | 0 | 0 | 0 |
| ring_buffer | 2 | 6 | 2 | 0 | 0 | 0 |
| loop_proven | 0 | 0 | 0 | 0 | 0 | 2 |
| loop_runtime | 1 | 1 | 1 | 0 | 0 | 3 |
