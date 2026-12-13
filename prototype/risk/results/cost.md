# Cost of the always-on checks

- Machine: Intel(R) Xeon(R) Processor @ 2.30GHz, 4 logical processors
- System: Linux 6.18.44-fc-v1607
- C compiler: Ubuntu clang version 18.1.3 (1ubuntu1), flags `-std=c11 -g -O2` for both versions
- Grizzly compiler: commit 7510d6d (`grizzly build` with `GRIZZLY_CFLAGS=-O2`)
- Runs: 30 per version, the three versions alternating; time is the median with the interquartile range, in milliseconds, including process start

| Program | Work | Grizzly ms | Cold trap ms | C ms | Ratio | Cold trap ratio | Grizzly .text | C .text | Size ratio |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| hailstone | Chapter 3: steps of every start below 1,000,000 | 271.2 (269.7–272.5) | 204.6 (202.9–206.2) | 136.0 (135.1–137.1) | 1.99 | 1.50 | 1083 | 392 | 2.76 |
| probe | Chapter 5: 2,000,000 command lines | 124.7 (122.5–126.1) | 122.7 (121.3–124.3) | 87.1 (85.1–88.6) | 1.43 | 1.41 | 1404 | 710 | 1.98 |
| ring_buffer | Chapter 7: 100,000,000 rounds | 343.2 (337.7–349.6) | 148.9 (145.6–150.9) | 141.8 (140.9–143.3) | 2.42 | 1.05 | 1599 | 562 | 2.85 |
| loop_proven | index proven in range | 199.2 (197.0–201.0) | 198.7 (195.3–201.4) | 199.4 (197.8–201.0) | 1.00 | 1.00 | 1103 | 556 | 1.98 |
| loop_runtime | index read at run time | 420.5 (413.2–422.1) | 419.3 (414.8–422.6) | 402.1 (398.9–404.4) | 1.05 | 1.04 | 1206 | 524 | 2.30 |

Checks left in the generated C, by kind (call sites in the program's own code, runtime excluded):

| Program | bounds | overflow | div | convert | shift | unchecked accesses |
| --- | --- | --- | --- | --- | --- | --- |
| hailstone | 0 | 3 | 2 | 0 | 0 | 0 |
| probe | 4 | 3 | 0 | 0 | 0 | 0 |
| ring_buffer | 2 | 6 | 2 | 0 | 0 | 0 |
| loop_proven | 0 | 0 | 0 | 0 | 0 | 2 |
| loop_runtime | 1 | 1 | 1 | 0 | 0 | 3 |
