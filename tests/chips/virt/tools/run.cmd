@qemu-system-riscv64 -M virt -m 128M -bios none -display none -monitor none -serial stdio -semihosting-config enable=on,target=native -kernel %1
