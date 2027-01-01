import collections, os, socket, subprocess, sys, threading, time
here = os.path.dirname(os.path.abspath(__file__)); end = time.time() + 420
CMD = {"lm3s6965": ["qemu-system-arm", "-M", "lm3s6965evb", "-semihosting-config", "enable=on,target=native"],
       "virt": ["qemu-system-riscv64", "-M", "virt", "-m", "128M", "-bios", "none", "-semihosting-config", "enable=on,target=native"]}
count = collections.Counter(); lock = threading.Lock(); shown = collections.Counter()
def ask(port):
    out = b""
    try:
        s = socket.create_connection(("127.0.0.1", port), 3); s.settimeout(3)
        for _ in range(3):
            s.sendall(b"info status\ninfo registers\n"); time.sleep(1); out += s.recv(65536)
    except OSError as e: out += repr(e).encode()
    return out.decode("latin1")
def cpu(pid):
    r = subprocess.run(["powershell", "-NoProfile", "-c", f"$p=Get-Process -Id {pid}; $p.CPU; ($p.Threads | % {{ \"$($_.Id) $($_.ThreadState) $($_.WaitReason) $($_.TotalProcessorTime)\" }})"], capture_output=True, text=True)
    return r.stdout
def work(k):
    n = 0
    while time.time() < end:
        for chip in CMD:
            for kind in ("trap", "panic"):
                n += 1; port = 20000 + k * 1000 + n % 900; mon = n % 8 >= 4
                args = CMD[chip] + ["-display", "none", "-monitor", f"tcp:127.0.0.1:{port},server,nowait" if mon else "none",
                                    "-serial", "stdio", "-kernel", os.path.join(here, f"{chip}-{kind}.elf")]
                p = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
                key = f"{chip} {kind} monitor={mon}"
                try:
                    out, _ = p.communicate(timeout=20); ok = p.returncode == 101
                    with lock: count[key, "ok" if ok else f"rc {p.returncode}"] += 1
                except subprocess.TimeoutExpired:
                    with lock: count[key, "HANG"] += 1; shown[key] += 1; show = shown[key] <= 3
                    text = ""
                    if show: text = cpu(p.pid) + "\n--2s--\n"; time.sleep(2); text += cpu(p.pid) + (ask(port) if mon else "")
                    p.kill(); out, _ = p.communicate()
                    if show:
                        with lock: print("== HANG", key, "\noutput:", out, "\n", text, flush=True)
ts = [threading.Thread(target=work, args=(k,)) for k in range(1, 7)]
[t.start() for t in ts]; [t.join() for t in ts]
for k, v in sorted(count.items()): print(k, v)
