/* The serial echo of the Arduino Uno in C, in the shape the compiler emits. */
#include <stdint.h>
#include <stddef.h>
#define R8(a) (*(volatile uint8_t*)(a))
#define UCSR0A R8(0xC0)
#define UCSR0B R8(0xC1)
#define UCSR0C R8(0xC2)
#define UBRR0L R8(0xC4)
#define UBRR0H R8(0xC5)
#define UDR0 R8(0xC6)
volatile uint16_t grz_trapped __attribute__((section(".noinit")));
__attribute__((noreturn,cold,noinline)) static void trap(uint16_t s){ __asm__ volatile("cli"); grz_trapped=s; for(;;){ __asm__ volatile("sleep"); } }
static inline uint16_t ix(uint16_t i,uint16_t n,uint16_t s){ if(i>=n) trap(s); return i; }
static inline uint8_t add(uint8_t a,uint8_t b,uint16_t s){ uint8_t r; if(__builtin_add_overflow(a,b,&r)) trap(s); return r; }
static uint8_t rd(void){ while(!(UCSR0A&0x80)){} return UDR0; }
static void wr(uint8_t b){ while(!(UCSR0A&0x20)){} UDR0=b; }
void *memset(void*d,int v,size_t n){ uint8_t*p=d; while(n--)*p++=(uint8_t)v; return d; }
void grz_main(void){ uint8_t line[64]={0}; uint8_t n=0;
 UBRR0H=0;UBRR0L=103;UCSR0B=0x18;UCSR0C=6;
 for(;;){ uint8_t b=rd(); if(b=='!') ix(n+99,64,7);
  if(b=='\n'||n==64){ ix(n,65,1); for(uint8_t i=0;i<n;i++) wr(line[i]); wr('\n'); n=0; continue; }
  line[ix(n,64,2)]=b; n=add(n,1,3);} }
