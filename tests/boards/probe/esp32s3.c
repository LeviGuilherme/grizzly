/* The serial echo of the ESP32-S3 in C, in the shape the compiler emits. */
#include <stdint.h>
#include <stdbool.h>
/* uart-driver as the compiler would emit it: registers through volatile, a trap over the UART */
#define R(a) (*(volatile uint32_t *)(a))
#define FIFO 0x60000000u
extern uint32_t _bss_start,_bss_end;
static void put(uint8_t b){ while (((R(FIFO+0x1c)>>16)&0x3ff) >= 128) {} R(FIFO)=b; }
static void text(const char*s){ while(*s) put((uint8_t)*s++); }
__attribute__((noreturn,cold,noinline)) static void trap(const char*k,const char*f,int l){
  char d[8]; int n=0; text("trap: "); text(k); text(" at "); text(f); put(':'); do{d[n++]=(char)('0'+l%10); l/=10;}while(l); while(n) put((uint8_t)d[--n]); put('\n'); for(;;){} }
static uint32_t idx(uint32_t i,uint32_t n,int l){ if(i>=n) trap("bounds","main.grz",l); return i; }
__attribute__((noinline)) uint32_t deep(uint32_t n){ return n==0?0:1+deep(n-1); }
static uint8_t line[32];
void grz_main(void){
  R(0x600C0018) |= 1u<<2;
  R(FIFO+0x78) = (R(FIFO+0x78)&~(3u<<20))|(3u<<20);
  text("Grizzly ready\n");
  if (deep(40)==40) text("register windows ok\n");
  uint32_t n=0;
  for(;;){ if (R(FIFO+0x1c)&0x3ff){ uint8_t b=(uint8_t)R(FIFO); if(b=='!') idx(n+99,32,22); line[idx(n,32,23)]=b; n=(n+1)%32; put(b);} }
}
void start(void){
  for(uint32_t*p=&_bss_start;p<&_bss_end;p++)*p=0;
  R(0x600080B0)=0x50D83AA1; R(0x60008098)=0; R(0x600080B0)=0;             /* RTC watchdog */
  R(0x600080B8)=0x8F1D312A; R(0x600080B4)|=1u<<31; R(0x600080B8)=0;        /* super watchdog */
  R(0x6001F064)=0x50D83AA1; R(0x6001F048)=0; R(0x6001F064)=0;             /* timer group 0 watchdog */
  grz_main(); for(;;){}
}
