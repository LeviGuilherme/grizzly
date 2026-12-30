/* `grz_decimal.h` against the C library of the computer: the text of many
 * numbers, and the numbers of many texts, among them the middle of two. */
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "grz_decimal.h"
static uint64_t r(void){static uint64_t x=88172645463325252ull;x^=x<<13;x^=x>>7;x^=x<<17;return x;}
static int bad;
static void text(double v){char a[64],b[64];int n=grz_decimal_text(a,v);a[n]=0;snprintf(b,64,"%g",v);if(strcmp(a,b)&&v==v){if(bad++<10)printf("text %s %s %a\n",a,b,v);}}
static void parse(const char*s){double x,y=strtod(s,0);bool ok=grz_decimal_parse((const uint8_t*)s,strlen(s),53,-1074,971,&x);bool f=(y-y)==(y-y);
 if(ok!=f||(ok&&memcmp(&x,&y,8))){if(bad++<20)printf("f64 %.60s %d %a %a\n",s,ok,x,y);}
 float z=strtof(s,0);ok=grz_decimal_parse((const uint8_t*)s,strlen(s),24,-149,104,&x);float w=(float)x;f=(z-z)==(z-z);
 if(ok!=f||(ok&&memcmp(&w,&z,4))){if(bad++<20)printf("f32 %.60s %d %a %a\n",s,ok,w,z);}}
int main(){char b[2000];
 double sp[]={0,-0.0,1,10,100000,999999,999999.5,1000000,0.0001,0.00001,0.5,1.5,2.5,123456.5,123457.5,1e308,5e-324,1.7976931348623157e308,2.2250738585072014e-308,1e22,1e23,1.0/0,-1.0/0,9.999995,0.99999950000001};
 for(unsigned i=0;i<sizeof sp/8;i++){text(sp[i]);text(-sp[i]);}
 for(int i=0;i<20000;i++){uint64_t u=r();double v;memcpy(&v,&u,8);text(v);text((double)(int64_t)(r()%4000000)/2);text((double)(int64_t)(r()%100000000)/1000);
  if(v-v!=v-v)continue;
  snprintf(b,2000,"%.*e",(int)(r()%22),v);parse(b);
  if(i%4==0){snprintf(b,2000,"%.*f",(int)(r()%9),(double)(r()%100000000)/977);parse(b);}
  if(i%8==0){ /* exact halfway of f32 and f64 */
   float g;uint32_t k=(uint32_t)r()&0x7fffffff;memcpy(&g,&k,4);if(g-g==g-g){uint32_t k2=k+1;float h;memcpy(&h,&k2,4);if(h-h==h-h){double mid=((double)g+(double)h)/2;snprintf(b,2000,"%.200e",mid);parse(b);strcpy(b,"");snprintf(b,2000,"%.200f1",mid);parse(b);}}
   int dg=1100;snprintf(b,2000,"%.*e",(int)(r()%800),v);parse(b);(void)dg;}
 }
 char*ss[]={"0","-0","0.0","000.000e5","1e400","1e-400","1e99999999999","0.000e99999","1e309","1.7976931348623158e308","1.7976931348623159e308","2.4703282292062327e-324","2.4703282292062328e-324","4.9e-324","3.4028235677973366e38","3.4028235677973365e38","7.0064923216240854e-46","7.0064923216240853e-46","1e23","9007199254740993","9007199254740992.99999","9007199254740993.00000000000000000000000000000000001","00000000000000000000000001","0.000000000000000000000000000000000000000000001e45"};
 for(unsigned i=0;i<sizeof ss/sizeof*ss;i++)parse(ss[i]);
 /* halfway of the least subnormals, whole */
 snprintf(b,2000,"%.1074f",4.9406564584124654e-324);printf("%zu\n",strlen(b));parse(b);
 printf("bad %d\n",bad);return bad!=0;}
