/* The products, divisions, shifts and floating point of 32 and 64 bits on the
   AVR, against the results of numbers.py. */
#include <stdint.h>
#include <stddef.h>
#include "data.h"
#define R8(a) (*(volatile uint8_t*)(a))
static void put(uint8_t b){ while(!(R8(0xC0)&0x20)){} R8(0xC6)=b; }
static void hex(uint32_t x){ for(int8_t i=28;i>=0;i-=4) put("0123456789abcdef"[(x>>i)&15]); put(' '); }
void *memset(void*d,int v,size_t n){ uint8_t*p=d; while(n--)*p++=(uint8_t)v; return d; }
void *memcpy(void*d,const void*s,size_t n){ uint8_t*p=d;const uint8_t*q=s; while(n--)*p++=*q++; return d; }
static uint32_t h=0x811c9dc5ul;
static void mix(uint64_t x,uint8_t n){ while(n--){ h=(h^(uint8_t)x)*0x01000193ul; x>>=8; } }
#define RUN(V,U,S,b) for(uint8_t i=0;i<sizeof V/sizeof*V;i++)for(uint8_t j=0;j<sizeof V/sizeof*V;j++){ volatile U vx=V[i],vy=V[j]; U x=vx,y=vy; \
 mix((U)(x*y),b/8); if(y){ mix(x/y,b/8);mix(x%y,b/8); S p=(S)x,q=(S)y; if(!(x==((U)1<<(b-1))&&q==-1)){mix((U)(p/q),b/8);mix((U)(p%q),b/8);} } mix((U)(x<<(uint8_t)(y%b)),b/8); mix(x>>(uint8_t)(y%b),b/8);}
void grz_main(void){ R8(0xC4)=0;R8(0xC1)=8;R8(0xC2)=6;
 RUN(A,uint32_t,int32_t,32) hex(h);hex(X[0]);
 RUN(B,uint64_t,int64_t,64) hex(h);hex(X[1]);
 for(uint8_t i=0;i<8;i++)for(uint8_t j=0;j<8;j++){ volatile double vx=F[i],vy=F[j]; double x=vx,y=vy; union{double d;uint64_t u;}t; t.d=x+y;mix(t.u,8);t.d=x-y;mix(t.u,8);t.d=x*y;mix(t.u,8); if(y!=0){t.d=x/y;mix(t.u,8);} mix(x<y,1); mix((uint64_t)(int64_t)x,8);} hex(h);hex(X[2]); put('\n'); for(;;){} }
